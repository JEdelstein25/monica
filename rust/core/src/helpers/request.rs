//! PHP's `App\Helpers\RequestHelper`: the client's IP address, and the country, currency and
//! timezone of an IP.
//!
//! PHP reads the IP with vectorface/whip and looks countries up with stevebauman/location
//! (Monica's `CloudflareDriver`, then ipinfo.io, then geoPlugin; MaxMind has no database in a
//! Monica install), and `infos` with ipstack or ipdata first when they have a key. Here callers
//! pass the request's headers and address, and a [`Geolocation`] for the services. With
//! `GEOLOCATION_URL` set, every lookup goes to that one server, the #12 geo fake
//! (`scripts/fakes/geo`), which answers each service under its own path.

use std::net::IpAddr;

use laravel::http::client;
use serde::{Deserialize, Serialize};
use serde_json::Value;

/// Whip's headers, in the order it reads them: Incapsula, Cloudflare, then proxies.
const IP_HEADERS: [&str; 9] = [
    "incap-client-ip",
    "cf-connecting-ip",
    "client-ip",
    "x-forwarded-for",
    "x-forwarded",
    "x-cluster-client-ip",
    "forwarded-for",
    "forwarded",
    "x-real-ip",
];

/// PHP's `empty()` on a string.
fn php_empty(value: &str) -> bool {
    value.is_empty() || value == "0"
}

/// `RequestHelper::ip`: the first IP header Whip reads (its first comma-separated entry), else
/// the remote address; when that isn't a valid IP, the `Cf-Connecting-Ip` header as it is, else
/// the remote address as it is. `header` gives a request header by lower-case name.
pub fn ip<'a>(
    header: impl Fn(&str) -> Option<&'a str>,
    remote_addr: Option<&'a str>,
) -> Option<String> {
    let whip = IP_HEADERS
        .iter()
        .find_map(|name| header(name).filter(|value| !php_empty(value)))
        .map(|value| value.split(',').next().unwrap_or_default().trim())
        .or(remote_addr.filter(|addr| !php_empty(addr)));
    if let Some(ip) = whip.filter(|ip| ip.parse::<IpAddr>().is_ok()) {
        return Some(ip.to_owned());
    }
    header("cf-connecting-ip")
        .or(remote_addr)
        .map(str::to_owned)
}

/// Where and how to look IPs up: PHP's `location` config.
#[derive(Debug, Clone, Default)]
pub struct Geolocation {
    /// `GEOLOCATION_URL`: one server answering for every service, such as the geo fake.
    pub base_url: Option<String>,
    /// `IPSTACK_APIKEY`.
    pub ipstack_key: Option<String>,
    /// `IPDATA_TOKEN`.
    pub ipdata_token: Option<String>,
    /// `IPINFO_TOKEN`.
    pub ipinfo_token: Option<String>,
}

impl Geolocation {
    /// From `GEOLOCATION_URL`, `IPSTACK_APIKEY`, `IPDATA_TOKEN` and `IPINFO_TOKEN`; empty
    /// values count as unset.
    pub fn from_env() -> Self {
        let var = |name: &str| std::env::var(name).ok().filter(|v| !v.is_empty());
        Geolocation {
            base_url: var("GEOLOCATION_URL"),
            ipstack_key: var("IPSTACK_APIKEY"),
            ipdata_token: var("IPDATA_TOKEN"),
            ipinfo_token: var("IPINFO_TOKEN"),
        }
    }

    fn url(&self, fake_path: &str, real: &str) -> String {
        match &self.base_url {
            Some(base) => format!("{}/{fake_path}", base.trim_end_matches('/')),
            None => real.to_owned(),
        }
    }

    /// `RequestHelper::country`: the `Cf-Ipcountry` header when it's set and not empty, else
    /// what ipinfo.io, then geoPlugin, know of `ip`.
    pub async fn country(&self, ip: &str, cf_ipcountry: Option<&str>) -> Option<String> {
        if let Some(country) = cf_ipcountry.filter(|c| !php_empty(c)) {
            return Some(country.to_owned());
        }
        let token = self
            .ipinfo_token
            .as_ref()
            .map(|t| format!("?token={t}"))
            .unwrap_or_default();
        let ipinfo = self.url(
            &format!("ipinfo/{ip}{token}"),
            &format!("http://ipinfo.io/{ip}{token}"),
        );
        if let Some(found) = position(
            &ipinfo,
            "country",
            &["region", "city", "postal", "timezone", "loc"],
        )
        .await
        {
            return found;
        }
        let geoplugin = self.url(
            &format!("geoplugin/json.gp?ip={ip}"),
            &format!("http://www.geoplugin.net/json.gp?ip={ip}"),
        );
        let others = [
            "geoplugin_countryName",
            "geoplugin_regionName",
            "geoplugin_regionCode",
            "geoplugin_city",
            "geoplugin_latitude",
            "geoplugin_longitude",
            "geoplugin_areaCode",
            "geoplugin_timezone",
        ];
        position(&geoplugin, "geoplugin_countryCode", &others)
            .await
            .flatten()
    }

    /// `RequestHelper::infos`: the country, currency and timezone of `ip` from ipstack, then
    /// ipdata, when they have a key; else the [`country`](Self::country) alone.
    pub async fn infos(&self, ip: &str, cf_ipcountry: Option<&str>) -> Infos {
        if let Some(key) = &self.ipstack_key {
            let url = self.url(
                &format!("ipstack/{ip}?access_key={key}"),
                &format!("http://api.ipstack.com/{ip}?access_key={key}&output=json"),
            );
            // PHP throws when ipstack answers with an error; here the lookup moves on.
            if let Some(body) = json(&url).await
                && let Some(country) = string(&body, &["country_code"]).filter(|c| !php_empty(c))
            {
                return Infos {
                    country: Some(country),
                    currency: string(&body, &["currency", "code"]),
                    timezone: string(&body, &["time_zone", "id"]),
                };
            }
        }
        if let Some(token) = &self.ipdata_token {
            let url = self.url(
                &format!("ipdata/{ip}?api-key={token}"),
                &format!("https://api.ipdata.co/{ip}?api-key={token}"),
            );
            if let Some(body) = json(&url).await {
                return Infos {
                    country: string(&body, &["country_code"]),
                    currency: string(&body, &["currency", "code"]),
                    timezone: string(&body, &["time_zone", "name"]),
                };
            }
        }
        Infos {
            country: self.country(ip, cf_ipcountry).await,
            currency: None,
            timezone: None,
        }
    }
}

/// What [`Geolocation::infos`] finds.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct Infos {
    pub country: Option<String>,
    pub currency: Option<String>,
    pub timezone: Option<String>,
}

/// The JSON body of a successful GET, or `None` when the request or the body fails.
async fn json(url: &str) -> Option<Value> {
    let response = client::get(url).await.ok()?;
    if !response.successful() {
        return None;
    }
    response.json::<Value>().ok()
}

/// A string (or number) at `path` in `value`, as PHP's `Arr::get` reads it.
fn string(value: &Value, path: &[&str]) -> Option<String> {
    let found = path.iter().try_fold(value, |value, key| value.get(key))?;
    match found {
        Value::String(s) => Some(s.clone()),
        Value::Number(n) => Some(n.to_string()),
        _ => None,
    }
}

/// A stevebauman/location driver's lookup: `Some(country)` when the service knows anything of
/// the IP (its position isn't empty), `None` when PHP would move on to the next driver.
async fn position(url: &str, country: &str, others: &[&str]) -> Option<Option<String>> {
    // The drivers read the body whatever the status, as `curl_exec` returns it.
    let body = client::get(url).await.ok()?.json::<Value>().ok()?;
    let filled = |key: &str| string(&body, &[key]).is_some_and(|v| !php_empty(&v));
    let code = string(&body, &[country]).filter(|c| !php_empty(c));
    (code.is_some() || others.iter().any(|key| filled(key))).then_some(code)
}

#[cfg(test)]
mod tests;
