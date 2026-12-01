//! Port of `tests/Helpers/DavTester.php`: queues fake responses in order, answers the client's
//! requests with them through `client::fake()`, and asserts the requests were the expected ones
//! in that order. Later client tests use the helpers this module's tests don't.
#![allow(dead_code)]

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use laravel::Application;
use laravel::config::Env;
use laravel::http::client::{self, FakeResponse, HttpFake};
use monica_dav::client::{DavClient, SrvLookup, SrvRecord, SrvResolver};

/// An application for `#[laravel::test(app = ...)]`, which the HTTP fake needs.
pub fn app() -> Application {
    Application::configure()
        .replace_env(Env::default())
        .create()
}

struct Expected {
    uri: String,
    method: String,
    body: Option<String>,
    headers: Vec<(String, String)>,
}

pub struct DavTester {
    pub base_uri: String,
    expected: Vec<Expected>,
    responses: Vec<FakeResponse>,
    srv: Arc<FakeSrv>,
    http: Option<HttpFake>,
}

impl Default for DavTester {
    fn default() -> Self {
        Self::new()
    }
}

impl DavTester {
    pub fn new() -> Self {
        Self::with_base_uri("https://test")
    }

    pub fn with_base_uri(base_uri: &str) -> Self {
        Self {
            base_uri: base_uri.to_owned(),
            expected: Vec::new(),
            responses: Vec::new(),
            srv: Arc::new(FakeSrv::default()),
            http: None,
        }
    }

    /// A client on the base URI whose SRV lookups go to this tester's fake DNS.
    pub fn client(&self) -> DavClient {
        DavClient::new(&self.base_uri).with_srv_resolver(self.srv.clone())
    }

    /// Answer SRV lookups for `name` with `records`.
    pub fn srv(self, name: &str, records: Vec<SrvRecord>) -> Self {
        self.srv
            .records
            .lock()
            .expect("srv lock")
            .insert(name.to_owned(), records);
        self
    }

    /// The SRV names the client looked up, in order.
    pub fn srv_lookups(&self) -> Vec<String> {
        self.srv.lookups.lock().expect("srv lock").clone()
    }

    /// Expect a request, and answer it with `response`.
    pub fn add_response(
        mut self,
        uri: &str,
        response: FakeResponse,
        body: Option<&str>,
        method: &str,
    ) -> Self {
        self.expected.push(Expected {
            uri: uri.to_owned(),
            method: method.to_owned(),
            body: body.map(str::to_owned),
            headers: Vec::new(),
        });
        self.responses.push(response);
        self
    }

    /// Also expect the last request to send this header.
    pub fn with_header(mut self, name: &str, value: &str) -> Self {
        if let Some(expected) = self.expected.last_mut() {
            expected.headers.push((name.to_owned(), value.to_owned()));
        }
        self
    }

    /// Answer the application's requests with the queued responses, in order.
    pub fn fake(mut self) -> Self {
        let sequence = self
            .responses
            .drain(..)
            .fold(client::sequence(), |sequence, response| {
                sequence.push(response)
            });
        self.http = Some(client::fake().with("*", sequence).prevent_stray_requests());
        self
    }

    /// Assert the client sent exactly the expected requests, in order.
    pub fn assert(&self) {
        let sent = self
            .http
            .as_ref()
            .expect("call fake() before assert()")
            .sent();
        assert_eq!(
            sent.len(),
            self.expected.len(),
            "the number of requests does not match the number of responses"
        );

        for (request, expected) in sent.iter().zip(&self.expected) {
            let summary = format!("{} {}", request.method(), request.url());
            assert_eq!(
                request.method().as_str(),
                expected.method,
                "method for request {summary} differs"
            );
            assert_eq!(
                request.url(),
                normalize(&expected.uri),
                "uri for request {summary} differs"
            );
            if let Some(body) = &expected.body {
                assert_eq!(
                    String::from_utf8_lossy(request.body()),
                    *body,
                    "body for request {summary} differs"
                );
            }
            for (name, value) in &expected.headers {
                assert_eq!(
                    request.header(name),
                    Some(value.as_str()),
                    "header {name} for request {summary} differs"
                );
            }
        }
    }

    pub fn address_book_base_uri(self) -> Self {
        self.user_principal("https://test")
            .options_ok("https://test/dav/principals/user@test.com/")
            .user_principal("https://test/dav/principals/user@test.com/")
            .addressbook_home()
            .resource_type_address_book()
            .options_ok("https://test/dav/addressbooks/user@test.com/contacts/")
    }

    pub fn capabilities(self) -> Self {
        self.supported_report_set(&[
            "card:addressbook-multiget",
            "card:addressbook-query",
            "d:sync-collection",
        ])
        .supported_address_data(&[
            r#"card:address-data-type content-type="text/vcard" version="4.0""#,
        ])
    }

    pub fn service_url(self) -> Self {
        let location = format!("{}/dav/", self.base_uri);
        self.add_response(
            "https://test/.well-known/carddav",
            client::response().status(301).header("Location", &location),
            None,
            "GET",
        )
    }

    pub fn non_standard_service_url(self) -> Self {
        self.add_response(
            "https://test/.well-known/carddav",
            client::response().status(301).header("Location", "/dav/"),
            None,
            "PROPFIND",
        )
    }

    pub fn options_ok(self, url: &str) -> Self {
        self.add_response(
            url,
            client::response().header("Dav", "1, 3, addressbook"),
            None,
            "OPTIONS",
        )
    }

    pub fn options_fail(self) -> Self {
        self.add_response(
            "https://test/dav/",
            client::response().header("Dav", "bad"),
            None,
            "OPTIONS",
        )
    }

    pub fn user_principal(self, url: &str) -> Self {
        self.propfind(
            url,
            "<d:response><d:href>/dav/</d:href><d:propstat><d:prop><d:current-user-principal><d:href>/dav/principals/user@test.com/</d:href></d:current-user-principal></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
        )
    }

    pub fn user_principal_empty(self) -> Self {
        self.propfind(
            "https://test/dav/",
            "<d:response><d:href>/dav/</d:href><d:propstat><d:prop><d:current-user-principal/></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
        )
    }

    pub fn addressbook_home(self) -> Self {
        self.propfind(
            "https://test/dav/principals/user@test.com/",
            "<d:response><d:href>/dav/principals/user@test.com/</d:href><d:propstat><d:prop><card:addressbook-home-set><d:href>/dav/addressbooks/user@test.com/</d:href></card:addressbook-home-set></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
        )
    }

    pub fn addressbook_empty(self) -> Self {
        self.propfind(
            "https://test/dav/principals/user@test.com/",
            "<d:response><d:href>/dav/principals/user@test.com/</d:href><d:propstat><d:prop><card:addressbook-home-set/></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
        )
    }

    pub fn resource_type_address_book(self) -> Self {
        self.propfind(
            "https://test/dav/addressbooks/user@test.com/",
            "<d:response><d:href>/dav/addressbooks/user@test.com/contacts/</d:href><d:propstat><d:prop><d:resourcetype><card:addressbook/></d:resourcetype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
        )
    }

    pub fn resource_type_home_only(self) -> Self {
        self.propfind(
            "https://test/dav/addressbooks/user@test.com/",
            "<d:response><d:href>/dav/addressbooks/user@test.com/</d:href><d:propstat><d:prop><d:resourcetype/></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
        )
    }

    pub fn resource_type_empty(self) -> Self {
        self.propfind(
            "https://test/dav/addressbooks/user@test.com/contacts/",
            "<d:response><d:href>/dav/addressbooks/user@test.com/contacts/</d:href><d:propstat><d:prop><d:resourcetype/></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>",
        )
    }

    pub fn supported_report_set(self, reports: &[&str]) -> Self {
        let reports: String = reports
            .iter()
            .map(|report| {
                format!("<d:supported-report><d:report><{report}/></d:report></d:supported-report>")
            })
            .collect();
        self.propfind(
            "https://test/dav/addressbooks/user@test.com/contacts/",
            &format!("<d:response><d:href>/dav/addressbooks/user@test.com/contacts/</d:href><d:propstat><d:prop><d:supported-report-set>{reports}</d:supported-report-set></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"),
        )
    }

    pub fn supported_address_data(self, list: &[&str]) -> Self {
        let list: String = list.iter().map(|item| format!("<{item}/>")).collect();
        self.propfind(
            "https://test/dav/addressbooks/user@test.com/contacts/",
            &format!("<d:response><d:href>/dav/addressbooks/user@test.com/contacts/</d:href><d:propstat><d:prop><card:supported-address-data>{list}</card:supported-address-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"),
        )
    }

    pub fn display_name(self, name: &str) -> Self {
        self.propfind(
            "https://test/dav/addressbooks/user@test.com/contacts/",
            &format!("<d:response><d:href>/dav/addressbooks/user@test.com/contacts/</d:href><d:propstat><d:prop><d:displayname>{name}</d:displayname></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"),
        )
    }

    pub fn get_synctoken(self, synctoken: &str) -> Self {
        self.propfind(
            "https://test/dav/addressbooks/user@test.com/contacts/",
            &format!("<d:response><d:href>/dav/addressbooks/user@test.com/contacts/</d:href><d:propstat><d:prop><d:sync-token>{synctoken}</d:sync-token></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"),
        )
    }

    pub fn get_sync_collection(self, synctoken: &str, etag: &str) -> Self {
        self.add_response(
            "https://test/dav/addressbooks/user@test.com/contacts/",
            multistatus(&format!("<d:response><d:href>https://test/dav/addressbooks/user@test.com/contacts/uuid</d:href><d:propstat><d:prop><d:getetag>{etag}</d:getetag><d:getcontenttype>text/vcard</d:getcontenttype></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response><d:sync-token>{synctoken}</d:sync-token>")),
            None,
            "REPORT",
        )
    }

    pub fn address_multi_get(self, etag: &str, card: &str, url: &str) -> Self {
        let body = format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<card:addressbook-multiget xmlns:card=\"urn:ietf:params:xml:ns:carddav\" xmlns:d=\"DAV:\"><d:prop><d:getetag/><card:address-data content-type=\"text/vcard\" version=\"4.0\"/></d:prop><d:href>{url}</d:href></card:addressbook-multiget>\n"
        );
        self.add_response(
            "https://test/dav/addressbooks/user@test.com/contacts/",
            multistatus(&format!("<d:response><d:href>https://test/dav/addressbooks/user@test.com/contacts/uuid</d:href><d:propstat><d:prop><d:getetag>{etag}</d:getetag><card:address-data>{card}</card:address-data></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>")),
            Some(&body),
            "REPORT",
        )
    }

    fn propfind(self, url: &str, responses: &str) -> Self {
        self.add_response(url, multistatus(responses), None, "PROPFIND")
    }
}

pub fn multistatus_header() -> &'static str {
    r#"<d:multistatus xmlns:d="DAV:" xmlns:card="urn:ietf:params:xml:ns:carddav">"#
}

/// A 200 response with a multistatus body around `responses`.
pub fn multistatus(responses: &str) -> FakeResponse {
    client::response().body(format!(
        "{}{responses}</d:multistatus>",
        multistatus_header()
    ))
}

/// The URL as the client records it: `https://test` is sent as `https://test/`.
fn normalize(uri: &str) -> String {
    url::Url::parse(uri).map_or_else(|_| uri.to_owned(), |url| url.to_string())
}

#[derive(Default)]
struct FakeSrv {
    records: Mutex<HashMap<String, Vec<SrvRecord>>>,
    lookups: Mutex<Vec<String>>,
}

impl SrvResolver for FakeSrv {
    fn lookup_srv<'a>(&'a self, name: &'a str) -> SrvLookup<'a> {
        self.lookups.lock().expect("srv lock").push(name.to_owned());
        let records = self
            .records
            .lock()
            .expect("srv lock")
            .get(name)
            .cloned()
            .unwrap_or_default();
        Box::pin(async move { records })
    }
}
