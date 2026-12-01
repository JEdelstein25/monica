//! Service discovery through DNS SRV records (RFC 6352 section 11, RFC 2782), as PHP's
//! `ServiceUrlQuery`.

use std::future::Future;
use std::pin::Pin;

use hickory_resolver::TokioResolver;
use hickory_resolver::proto::rr::RData;
use laravel::http::Method;

use super::DavClient;

/// One SRV record, with its target host name without the trailing dot.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SrvRecord {
    pub priority: u16,
    pub weight: u16,
    pub port: u16,
    pub target: String,
}

pub type SrvLookup<'a> = Pin<Box<dyn Future<Output = Vec<SrvRecord>> + Send + 'a>>;

/// Looks up SRV records, such as `_carddavs._tcp.example.com`. A failed lookup has no records.
pub trait SrvResolver: Send + Sync {
    fn lookup_srv<'a>(&'a self, name: &'a str) -> SrvLookup<'a>;
}

/// Resolves SRV records with the system's DNS configuration.
#[derive(Debug, Clone, Copy, Default)]
pub struct HickorySrvResolver;

impl SrvResolver for HickorySrvResolver {
    fn lookup_srv<'a>(&'a self, name: &'a str) -> SrvLookup<'a> {
        Box::pin(async move {
            let Ok(resolver) = TokioResolver::builder_tokio().and_then(|builder| builder.build())
            else {
                return Vec::new();
            };
            let Ok(lookup) = resolver.srv_lookup(name).await else {
                return Vec::new();
            };
            lookup
                .answers()
                .iter()
                .filter_map(|record| match &record.data {
                    RData::SRV(srv) => Some(SrvRecord {
                        priority: srv.priority,
                        weight: srv.weight,
                        port: srv.port,
                        target: srv.target.to_utf8().trim_end_matches('.').to_owned(),
                    }),
                    _ => None,
                })
                .collect()
        })
    }
}

/// The first target of the `name` service on the base URI's host that answers a GET without
/// an error. Only the lowest priority counts, and its targets go from the highest weight down.
pub(crate) async fn query(client: &DavClient, name: &str, https: bool) -> Option<String> {
    let host = url::Url::parse(client.base_uri())
        .ok()?
        .host_str()?
        .to_owned();
    let mut records = client
        .srv_resolver()
        .lookup_srv(&format!("{name}.{host}"))
        .await;

    let lowest = records.iter().map(|record| record.priority).min()?;
    // A target of "." means the service is not available there.
    records.retain(|record| record.priority == lowest && !record.target.is_empty());
    records.sort_by_key(|record| std::cmp::Reverse(record.weight));

    for record in records {
        let uri = uri(&record, https);
        // PHP meant to try the next target here, but caught the wrong exception class, so the
        // first failure ended the lookup.
        if client.request(Method::GET, &uri, None, &[]).await.is_ok() {
            return Some(uri);
        }
    }

    None
}

/// The target's URI, without the scheme's default port, as Guzzle's `Uri` writes it.
fn uri(record: &SrvRecord, https: bool) -> String {
    let (scheme, default_port) = if https { ("https", 443) } else { ("http", 80) };
    if record.port == default_port {
        format!("{scheme}://{}", record.target)
    } else {
        format!("{scheme}://{}:{}", record.target, record.port)
    }
}
