use std::sync::Arc;

use indexmap::IndexMap;
use laravel::http::Method;
use laravel::http::client::{self, PendingRequest, Response, reqwest};

use super::service_url::{self, HickorySrvResolver, SrvResolver};
use super::xml::{self, MultiStatus, Prop, Properties, Value};
use super::{DavError, NS_DAV};

const USER_AGENT: &str = concat!("Monica DavClient ", env!("CARGO_PKG_VERSION"), "/Guzzle");
const XML_CONTENT_TYPE: &str = "application/xml; charset=utf-8";

/// A WebDAV client with basic auth against one base URI, as PHP's `DavClient`.
#[derive(Clone)]
pub struct DavClient {
    base_uri: String,
    credentials: Option<(String, String)>,
    srv: Arc<dyn SrvResolver>,
}

impl DavClient {
    /// A client for `base_uri` that resolves SRV records with the system's DNS.
    pub fn new(base_uri: impl Into<String>) -> Self {
        Self {
            base_uri: base_uri.into(),
            credentials: None,
            srv: Arc::new(HickorySrvResolver),
        }
    }

    pub fn with_credentials(
        mut self,
        username: impl Into<String>,
        password: impl Into<String>,
    ) -> Self {
        self.credentials = Some((username.into(), password.into()));
        self
    }

    /// Resolve the SRV records of service discovery with `resolver`, such as a fake in tests.
    pub fn with_srv_resolver(mut self, resolver: Arc<dyn SrvResolver>) -> Self {
        self.srv = resolver;
        self
    }

    pub fn set_base_uri(&mut self, uri: impl Into<String>) -> &mut Self {
        self.base_uri = uri.into();
        self
    }

    pub fn base_uri(&self) -> &str {
        &self.base_uri
    }

    pub(crate) fn srv_resolver(&self) -> &dyn SrvResolver {
        self.srv.as_ref()
    }

    /// The base URI with its path replaced by `path`, or the base URI when `path` is empty, as
    /// Guzzle's `Uri::withPath` does: the query and fragment stay.
    pub fn path(&self, path: &str) -> String {
        if path.is_empty() {
            return self.base_uri.clone();
        }

        let authority_start = self.base_uri.find("://").map_or(0, |index| index + 3);
        let authority_end = self.base_uri[authority_start..]
            .find(['/', '?', '#'])
            .map_or(self.base_uri.len(), |index| authority_start + index);
        let rest = &self.base_uri[authority_end..];
        let suffix = rest.find(['?', '#']).map_or("", |index| &rest[index..]);
        let separator = if path.starts_with('/') { "" } else { "/" };

        format!(
            "{}{separator}{path}{suffix}",
            &self.base_uri[..authority_end]
        )
    }

    fn pending(&self, method: Method, url: &str) -> PendingRequest {
        let request = client::request(method, url).user_agent(USER_AGENT);
        match &self.credentials {
            Some((username, password)) => request.basic_auth(username, password),
            None => request,
        }
    }

    /// Find the CardDAV service URL as RFC 6764 describes: `/.well-known/carddav` (twice, as
    /// PHP does), the same URL with PROPFIND for servers such as Google's, then DNS SRV records
    /// for `_carddavs._tcp` and `_carddav._tcp`.
    pub async fn get_service_url(&self) -> Result<Option<String>, DavError> {
        if let Some(target) = self.standard_service_url(".well-known/carddav").await? {
            return Ok(Some(target));
        }
        if let Some(target) = self.standard_service_url("/.well-known/carddav").await? {
            return Ok(Some(target));
        }
        if let Some(target) = self
            .non_standard_service_url("/.well-known/carddav")
            .await?
        {
            return Ok(Some(target));
        }
        if let Some(target) = service_url::query(self, "_carddavs._tcp", true).await {
            return Ok(Some(target));
        }
        Ok(service_url::query(self, "_carddav._tcp", false).await)
    }

    async fn standard_service_url(&self, url: &str) -> Result<Option<String>, DavError> {
        let response = self
            .pending(Method::GET, &self.path(url))
            .configure_transport(without_redirects)
            .await?;

        let status = response.status();
        if status == 301 || status == 302 {
            return Ok(response
                .header("location")
                .filter(|location| !location.is_empty())
                .map(str::to_owned));
        }
        if response.server_error() {
            response.ensure_successful()?;
        }
        Ok(None)
    }

    async fn non_standard_service_url(&self, url: &str) -> Result<Option<String>, DavError> {
        let response = self
            .pending(method("PROPFIND"), &self.path(url))
            .configure_transport(without_redirects)
            .await?;

        let status = response.status();
        if status == 301 || status == 302 {
            return Ok(Some(
                self.path(response.header("location").unwrap_or_default()),
            ));
        }
        Ok(None)
    }

    /// PROPFIND with depth 0: the properties the server returned with status 200 for the
    /// resource at `url` (the base URI when empty).
    pub async fn prop_find<P: Into<Prop>>(
        &self,
        properties: impl IntoIterator<Item = P>,
        url: &str,
    ) -> Result<Properties, DavError> {
        let result = self.prop_find_request(properties, "0", url).await?;
        Ok(result
            .responses
            .into_values()
            .next()
            .and_then(|mut response| response.properties.shift_remove("200"))
            .unwrap_or_default())
    }

    /// PROPFIND with depth 1: the properties with status 200 of the resource and its children,
    /// by href.
    pub async fn prop_find_children<P: Into<Prop>>(
        &self,
        properties: impl IntoIterator<Item = P>,
        url: &str,
    ) -> Result<IndexMap<String, Properties>, DavError> {
        let result = self.prop_find_request(properties, "1", url).await?;
        Ok(result
            .responses
            .into_iter()
            .map(|(href, mut response)| {
                (
                    href,
                    response.properties.shift_remove("200").unwrap_or_default(),
                )
            })
            .collect())
    }

    async fn prop_find_request<P: Into<Prop>>(
        &self,
        properties: impl IntoIterator<Item = P>,
        depth: &str,
        url: &str,
    ) -> Result<MultiStatus, DavError> {
        let properties = props(properties);
        let body = xml::dom_document("d:propfind", false, &xml::dom_prop(&properties, false));
        self.report(method("PROPFIND"), url, body, depth).await
    }

    /// REPORT `{DAV:}sync-collection` (RFC 6578) from `sync_token`, empty for a first sync.
    pub async fn sync_collection<P: Into<Prop>>(
        &self,
        properties: impl IntoIterator<Item = P>,
        sync_token: &str,
        url: &str,
    ) -> Result<MultiStatus, DavError> {
        let properties = props(properties);
        let children = format!(
            "{}{}{}",
            xml::dom_element("d:sync-token", sync_token),
            xml::dom_element("d:sync-level", "1"),
            xml::dom_prop(&properties, false)
        );
        let body = xml::dom_document("d:sync-collection", false, &children);
        self.report(method("REPORT"), url, body, "0").await
    }

    /// REPORT `card:addressbook-multiget` (RFC 6352 section 8.7) for the cards at `hrefs`.
    pub async fn addressbook_multiget<P: Into<Prop>, H: AsRef<str>>(
        &self,
        properties: impl IntoIterator<Item = P>,
        hrefs: impl IntoIterator<Item = H>,
        url: &str,
    ) -> Result<MultiStatus, DavError> {
        let properties = props(properties);
        let mut children = xml::dom_prop(&properties, true);
        for href in hrefs {
            children.push_str(&xml::dom_element("d:href", href.as_ref()));
        }
        let body = xml::dom_document("card:addressbook-multiget", true, &children);
        self.report(method("REPORT"), url, body, "1").await
    }

    /// REPORT `card:addressbook-query` (RFC 6352 section 8.6), without a filter.
    pub async fn addressbook_query<P: Into<Prop>>(
        &self,
        properties: impl IntoIterator<Item = P>,
        url: &str,
    ) -> Result<MultiStatus, DavError> {
        let properties = props(properties);
        let body = xml::dom_document(
            "card:addressbook-query",
            true,
            &xml::dom_prop(&properties, true),
        );
        self.report(method("REPORT"), url, body, "1").await
    }

    async fn report(
        &self,
        method: Method,
        url: &str,
        body: String,
        depth: &str,
    ) -> Result<MultiStatus, DavError> {
        let response = self
            .request(method, url, Some(body), &[("Depth", depth)])
            .await?;
        xml::parse_multistatus(&response.text())
    }

    /// One property of the resource at `url` (the base URI when empty).
    pub async fn get_property(&self, property: &str, url: &str) -> Result<Option<Value>, DavError> {
        let mut properties = self.prop_find([property], url).await?;
        Ok(properties.shift_remove(property).flatten())
    }

    /// The report names of the base URI's `{DAV:}supported-report-set` (RFC 3253 section 3.1.5).
    pub async fn get_supported_report_set(&self) -> Result<Vec<String>, DavError> {
        let name = format!("{{{NS_DAV}}}supported-report-set");
        let reports = self.get_property(&name, "").await?;

        Ok(reports
            .iter()
            .flat_map(Value::elements)
            .filter_map(|supported| first_child(supported, "{DAV:}supported-report"))
            .filter_map(|report| first_child(report, "{DAV:}report"))
            .map(|report| report.name.clone())
            .collect())
    }

    /// PROPPATCH the properties at `url`: `Some` sets a property and `None` removes it. A 207
    /// response that reports a status of 400 or more for any property fails.
    pub async fn prop_patch(
        &self,
        properties: &[(&str, Option<&str>)],
        url: &str,
    ) -> Result<(), DavError> {
        let body = xml::proppatch_body(properties);
        let response = self
            .request(method("PROPPATCH"), url, Some(body), &[])
            .await?;

        if response.status() == 207 {
            let result = xml::parse_multistatus(&response.text())?;
            let errors: Vec<String> = result
                .responses
                .values()
                .flat_map(|response| &response.properties)
                .filter(|(status, _)| status.parse::<u16>().is_ok_and(|status| status >= 400))
                .flat_map(|(status, properties)| {
                    properties
                        .keys()
                        .map(move |name| format!("{name} ({status})"))
                })
                .collect();
            if !errors.is_empty() {
                return Err(DavError::Client(format!(
                    "PROPPATCH failed. The following properties errored: {}",
                    errors.join(", ")
                )));
            }
        }

        Ok(())
    }

    /// OPTIONS: the features of the `DAV` header, or none when the server sent no such header.
    pub async fn options(&self, url: &str) -> Result<Vec<String>, DavError> {
        let response = self.request(Method::OPTIONS, url, None, &[]).await?;

        let dav: Vec<&str> = response
            .headers()
            .get_all("dav")
            .iter()
            .filter_map(|value| value.to_str().ok())
            .collect();
        let dav = dav.join(", ");
        if dav.is_empty() {
            return Ok(Vec::new());
        }
        Ok(dav
            .split(", ")
            .map(|feature| feature.trim().to_owned())
            .collect())
    }

    /// Send a request to `url`, or to the base URI's `url` path when it doesn't start with
    /// `http`. An XML body gets its content type, and a 4xx or 5xx status fails.
    pub async fn request(
        &self,
        method: Method,
        url: &str,
        body: Option<String>,
        headers: &[(&str, &str)],
    ) -> Result<Response, DavError> {
        let url = if url.starts_with("http") {
            url.to_owned()
        } else {
            self.path(url)
        };

        let mut request = self.pending(method, &url).headers(headers.iter().copied());
        if let Some(body) = body {
            request = request.body(body, XML_CONTENT_TYPE);
        }

        let response = request.await?;
        if response.failed() {
            return Err(response.ensure_successful().err().map_or_else(
                || DavError::Client("request failed".to_owned()),
                DavError::from,
            ));
        }
        Ok(response)
    }
}

fn props<P: Into<Prop>>(properties: impl IntoIterator<Item = P>) -> Vec<Prop> {
    properties.into_iter().map(Into::into).collect()
}

/// The first child of `element` when it is named `name`, as PHP's `DavClient::iterateOver`.
fn first_child<'a>(element: &'a xml::Element, name: &str) -> Option<&'a xml::Element> {
    if element.name != name {
        return None;
    }
    element.value.as_ref()?.elements().first()
}

fn method(name: &'static str) -> Method {
    Method::from_bytes(name.as_bytes()).unwrap_or(Method::GET)
}

fn without_redirects(transport: reqwest::ClientBuilder) -> reqwest::ClientBuilder {
    transport.redirect(reqwest::redirect::Policy::none())
}
