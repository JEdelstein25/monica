use std::collections::BTreeMap;

use laravel::Application;
use laravel::http::client;
use serde::Deserialize;

use super::*;

#[derive(Deserialize)]
struct Fixture {
    ip: Vec<IpCase>,
    infos: Vec<InfosCase>,
}

#[derive(Deserialize)]
struct IpCase {
    headers: BTreeMap<String, String>,
    remote_addr: Option<String>,
    ip: Option<String>,
}

#[derive(Deserialize)]
struct InfosCase {
    token: Option<String>,
    cf_ipcountry: Option<String>,
    ip: String,
    country: Option<String>,
    infos: Infos,
}

fn app() -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .create()
}

fn fixture() -> Fixture {
    serde_json::from_str(include_str!("../fixtures/request.json")).expect("fixtures/request.json")
}

#[test]
fn ip_matches_php() {
    for case in fixture().ip {
        let header = |name: &str| case.headers.get(name).map(String::as_str);
        assert_eq!(
            ip(header, case.remote_addr.as_deref()),
            case.ip,
            "{:?} {:?}",
            case.headers,
            case.remote_addr
        );
    }
}

/// The PHP-generated lookups, against the geo fake PHP asked. Runs only with
/// `GEOLOCATION_URL` set (`amp orb services ensure` starts the fake on 127.0.0.1:8089):
///
///     GEOLOCATION_URL=http://127.0.0.1:8089 cargo test -p monica-core helpers::request
#[laravel::test(app = app)]
async fn lookups_match_php_through_the_geo_fake() {
    let Ok(base_url) = std::env::var("GEOLOCATION_URL") else {
        return;
    };
    for case in fixture().infos {
        let geo = Geolocation {
            base_url: Some(base_url.clone()),
            ipdata_token: case.token.clone(),
            ..Geolocation::default()
        };
        let cf = case.cf_ipcountry.as_deref();
        assert_eq!(
            geo.country(&case.ip, cf).await,
            case.country,
            "country({:?}) cf {cf:?}",
            case.ip
        );
        assert_eq!(
            geo.infos(&case.ip, cf).await,
            case.infos,
            "infos({:?}) token {:?} cf {cf:?}",
            case.ip,
            case.token
        );
    }
}

fn faked() -> Geolocation {
    Geolocation {
        base_url: Some("http://geo.test".to_owned()),
        ipdata_token: Some("test".to_owned()),
        ..Geolocation::default()
    }
}

/// tests/Unit/Helpers/RequestHelperTest.php.
#[test]
fn php_unit_test_ip_cases() {
    let cf = |name: &str| (name == "cf-connecting-ip").then_some("1.2.3.4");
    assert_eq!(ip(cf, None).as_deref(), Some("1.2.3.4"));
    assert_eq!(ip(|_| None, Some("1.2.3.4")).as_deref(), Some("1.2.3.4"));
}

#[laravel::test(app = app)]
async fn php_unit_test_country_from_cloudflare() {
    let _http = client::fake().with("*", client::failed_connection());
    assert_eq!(
        faked().country("1.2.3.4", Some("XX")).await.as_deref(),
        Some("XX")
    );
}

#[laravel::test(app = app)]
async fn php_unit_test_country_from_ip() {
    let _http = client::fake().with(
        "geo.test/ipinfo/123.45.67.89",
        serde_json::json!({ "country": "TEST" }),
    );
    assert_eq!(
        faked().country("123.45.67.89", None).await.as_deref(),
        Some("TEST")
    );
}

#[laravel::test(app = app)]
async fn php_unit_test_infos_from_ipdata() {
    let body: Value = serde_json::from_str(include_str!(
        "../../../../../tests/Fixtures/Helpers/ipdata.json"
    ))
    .expect("tests/Fixtures/Helpers/ipdata.json");
    let _http = client::fake().with("geo.test/ipdata/*", body);
    let infos = faked().infos("test", None).await;
    assert_eq!(
        infos,
        Infos {
            country: Some("FR".to_owned()),
            currency: Some("EUR".to_owned()),
            timezone: Some("Europe/Paris".to_owned()),
        }
    );
}

#[laravel::test(app = app)]
async fn php_unit_test_infos_when_ipdata_fails() {
    let _http = client::fake()
        .with("geo.test/ipdata/*", 500)
        .with("*", client::failed_connection());
    let infos = faked().infos("test", Some("XX")).await;
    assert_eq!(
        infos,
        Infos {
            country: Some("XX".to_owned()),
            currency: None,
            timezone: None,
        }
    );
}
