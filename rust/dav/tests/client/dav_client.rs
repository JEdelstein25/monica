use laravel::Application;
use laravel::http::client;
use monica_dav::client::{DavError, MultiStatus, Properties, ResourceResponse, SrvRecord, Value};

use crate::dav_tester::{DavTester, app, multistatus};

const PROPFIND_TEST: &str = "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<d:propfind xmlns:d=\"DAV:\"><d:prop><d:test/></d:prop></d:propfind>\n";

const ETAG_RESPONSE: &str = "<d:response><d:href>href</d:href><d:propstat><d:prop><d:getetag>\"00001-abcd1\"</d:getetag><d:test>value</d:test></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>";

const VALUE_RESPONSE: &str = "<d:response><d:href>href</d:href><d:propstat><d:prop><d:test>value</d:test></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>";

fn text_properties(pairs: &[(&str, &str)]) -> Properties {
    pairs
        .iter()
        .map(|(name, value)| ((*name).to_owned(), Some(Value::Text((*value).to_owned()))))
        .collect()
}

fn etag_result(sync_token: Option<&str>) -> MultiStatus {
    let properties = text_properties(&[
        ("{DAV:}getetag", "\"00001-abcd1\""),
        ("{DAV:}test", "value"),
    ]);
    MultiStatus {
        responses: [(
            "href".to_owned(),
            ResourceResponse {
                properties: [("200".to_owned(), properties)].into_iter().collect(),
                status: "200".to_owned(),
            },
        )]
        .into_iter()
        .collect(),
        sync_token: sync_token.map(str::to_owned),
    }
}

fn srv(priority: u16, weight: u16, port: u16, target: &str) -> SrvRecord {
    SrvRecord {
        priority,
        weight,
        port,
        target: target.to_owned(),
    }
}

#[laravel::test(app = app)]
async fn it_get_options(_app: Application) {
    let tester = DavTester::new()
        .add_response("https://test", client::response(), None, "OPTIONS")
        .add_response(
            "https://test",
            client::response().header("Dav", "test"),
            None,
            "OPTIONS",
        )
        .add_response(
            "https://test",
            client::response().header("Dav", " test "),
            None,
            "OPTIONS",
        )
        .fake();
    let client = tester.client();

    assert_eq!(client.options("").await.unwrap(), Vec::<String>::new());
    assert_eq!(client.options("").await.unwrap(), ["test"]);
    assert_eq!(client.options("").await.unwrap(), ["test"]);

    tester.assert();
}

#[laravel::test(app = app)]
async fn it_get_serviceurl(_app: Application) {
    let tester = DavTester::new().service_url().fake();
    let client = tester.client();

    let result = client.get_service_url().await.unwrap();

    tester.assert();
    assert_eq!(result.as_deref(), Some("https://test/dav/"));
}

#[laravel::test(app = app)]
async fn it_get_non_standard_serviceurl(_app: Application) {
    let tester = DavTester::new()
        .add_response(
            "https://test/.well-known/carddav",
            client::response(),
            None,
            "GET",
        )
        .add_response(
            "https://test/.well-known/carddav",
            client::response(),
            None,
            "GET",
        )
        .non_standard_service_url()
        .fake();
    let client = tester.client();

    let result = client.get_service_url().await.unwrap();

    tester.assert();
    assert_eq!(result.as_deref(), Some("https://test/dav/"));
}

#[laravel::test(app = app)]
async fn it_get_non_standard_serviceurl2(_app: Application) {
    let tester = DavTester::new()
        .add_response(
            "https://test/.well-known/carddav",
            client::response().status(404),
            None,
            "GET",
        )
        .add_response(
            "https://test/.well-known/carddav",
            client::response().status(404),
            None,
            "GET",
        )
        .non_standard_service_url()
        .fake();
    let client = tester.client();

    let result = client.get_service_url().await.unwrap();

    tester.assert();
    assert_eq!(result.as_deref(), Some("https://test/dav/"));
}

#[laravel::test(app = app)]
async fn it_fail_non_standard(_app: Application) {
    let tester = DavTester::new()
        .add_response(
            "https://test/.well-known/carddav",
            client::response().status(500),
            None,
            "GET",
        )
        .fake();
    let client = tester.client();

    let error = client.get_service_url().await.unwrap_err();

    assert!(
        matches!(&error, DavError::Http(client::Error::Status(response)) if response.status() == 500),
        "{error:?}"
    );
}

#[laravel::test(app = app)]
async fn it_get_serviceurl_from_srv_records(_app: Application) {
    let tester = DavTester::new()
        .srv(
            "_carddavs._tcp.test",
            vec![
                srv(10, 0, 443, "dav2.test"),
                srv(20, 100, 443, "backup.test"),
                srv(10, 5, 8443, "dav1.test"),
            ],
        )
        .add_response(
            "https://test/.well-known/carddav",
            client::response().status(404),
            None,
            "GET",
        )
        .add_response(
            "https://test/.well-known/carddav",
            client::response().status(404),
            None,
            "GET",
        )
        .add_response(
            "https://test/.well-known/carddav",
            client::response().status(404),
            None,
            "PROPFIND",
        )
        // The heaviest target of the lowest priority fails, so the next one is tried.
        .add_response(
            "https://dav1.test:8443",
            client::response().status(503),
            None,
            "GET",
        )
        .add_response("https://dav2.test", client::response(), None, "GET")
        .fake();
    let client = tester.client();

    let result = client.get_service_url().await.unwrap();

    tester.assert();
    assert_eq!(result.as_deref(), Some("https://dav2.test"));
    assert_eq!(tester.srv_lookups(), ["_carddavs._tcp.test"]);
}

#[laravel::test(app = app)]
async fn it_get_serviceurl_from_insecure_srv_records(_app: Application) {
    let tester = DavTester::new()
        .srv("_carddav._tcp.test", vec![srv(0, 0, 80, "dav.test")])
        .add_response(
            "https://test/.well-known/carddav",
            client::response().status(404),
            None,
            "GET",
        )
        .add_response(
            "https://test/.well-known/carddav",
            client::response().status(404),
            None,
            "GET",
        )
        .add_response(
            "https://test/.well-known/carddav",
            client::response().status(404),
            None,
            "PROPFIND",
        )
        .add_response("http://dav.test", client::response(), None, "GET")
        .fake();
    let client = tester.client();

    let result = client.get_service_url().await.unwrap();

    tester.assert();
    assert_eq!(result.as_deref(), Some("http://dav.test"));
    assert_eq!(
        tester.srv_lookups(),
        ["_carddavs._tcp.test", "_carddav._tcp.test"]
    );
}

#[test]
fn it_get_base_uri() {
    let client = DavTester::new().client();

    assert_eq!(client.path(""), "https://test");
    assert_eq!(client.path("xxx"), "https://test/xxx");
}

#[test]
fn it_set_base_uri() {
    let mut client = DavTester::new().client();

    client.set_base_uri("https://new");

    assert_eq!(client.path(""), "https://new");
    assert_eq!(client.path("/dav/"), "https://new/dav/");
}

#[laravel::test(app = app)]
async fn it_call_propfind(_app: Application) {
    let tester = DavTester::new()
        .add_response(
            "https://test",
            multistatus(VALUE_RESPONSE),
            Some(PROPFIND_TEST),
            "PROPFIND",
        )
        .with_header("Depth", "0")
        .fake();
    let client = tester.client();

    let result = client.prop_find(["{DAV:}test"], "").await.unwrap();

    tester.assert();
    assert_eq!(result, text_properties(&[("{DAV:}test", "value")]));
}

#[laravel::test(app = app)]
async fn it_get_property(_app: Application) {
    let tester = DavTester::new()
        .add_response(
            "https://test/test",
            multistatus(VALUE_RESPONSE),
            Some(PROPFIND_TEST),
            "PROPFIND",
        )
        .fake();
    let client = tester.client();

    let result = client
        .get_property("{DAV:}test", "https://test/test")
        .await
        .unwrap();

    tester.assert();
    assert_eq!(result, Some(Value::Text("value".to_owned())));
}

#[laravel::test(app = app)]
async fn it_get_supported_report(_app: Application) {
    let tester = DavTester::with_base_uri("https://test/dav")
        .add_response(
            "https://test/dav",
            multistatus("<d:response><d:href>/dav</d:href><d:propstat><d:prop><d:supported-report-set><d:supported-report><d:report><d:test1/></d:report></d:supported-report><d:supported-report><d:report><d:test2/></d:report></d:supported-report></d:supported-report-set></d:prop><d:status>HTTP/1.1 200 OK</d:status></d:propstat></d:response>"),
            Some("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<d:propfind xmlns:d=\"DAV:\"><d:prop><d:supported-report-set/></d:prop></d:propfind>\n"),
            "PROPFIND",
        )
        .fake();
    let client = tester.client();

    let result = client.get_supported_report_set().await.unwrap();

    tester.assert();
    assert_eq!(result, ["{DAV:}test1", "{DAV:}test2"]);
}

#[laravel::test(app = app)]
async fn it_sync_collection(_app: Application) {
    let tester = DavTester::new()
        .add_response(
            "https://test",
            multistatus(&format!("{ETAG_RESPONSE}<d:sync-token>\"00001-abcd1\"</d:sync-token>")),
            Some("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<d:sync-collection xmlns:d=\"DAV:\"><d:sync-token/><d:sync-level>1</d:sync-level><d:prop><d:test/></d:prop></d:sync-collection>\n"),
            "REPORT",
        )
        .with_header("Depth", "0")
        .fake();
    let client = tester.client();

    let result = client
        .sync_collection(["{DAV:}test"], "", "")
        .await
        .unwrap();

    tester.assert();
    assert_eq!(result, etag_result(Some("\"00001-abcd1\"")));
}

#[laravel::test(app = app)]
async fn it_sync_collection_with_synctoken(_app: Application) {
    let tester = DavTester::new()
        .add_response(
            "https://test",
            multistatus(&format!("{ETAG_RESPONSE}<d:sync-token>\"00001-abcd1\"</d:sync-token>")),
            Some("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<d:sync-collection xmlns:d=\"DAV:\"><d:sync-token>\"00000-abcd0\"</d:sync-token><d:sync-level>1</d:sync-level><d:prop><d:test/></d:prop></d:sync-collection>\n"),
            "REPORT",
        )
        .fake();
    let client = tester.client();

    let result = client
        .sync_collection(["{DAV:}test"], "\"00000-abcd0\"", "")
        .await
        .unwrap();

    tester.assert();
    assert_eq!(result, etag_result(Some("\"00001-abcd1\"")));
}

#[laravel::test(app = app)]
async fn it_run_addressbook_multiget_report(_app: Application) {
    let tester = DavTester::new()
        .add_response(
            "https://test",
            multistatus(ETAG_RESPONSE),
            Some("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<card:addressbook-multiget xmlns:card=\"urn:ietf:params:xml:ns:carddav\" xmlns:d=\"DAV:\"><d:prop><d:test/></d:prop><d:href>https://test/contacts/1</d:href></card:addressbook-multiget>\n"),
            "REPORT",
        )
        .with_header("Depth", "1")
        .fake();
    let client = tester.client();

    let result = client
        .addressbook_multiget(["{DAV:}test"], ["https://test/contacts/1"], "")
        .await
        .unwrap();

    assert_eq!(result, etag_result(None));
    tester.assert();
}

#[laravel::test(app = app)]
async fn it_run_addressbook_query_report(_app: Application) {
    let tester = DavTester::new()
        .add_response(
            "https://test",
            multistatus(ETAG_RESPONSE),
            Some("<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<card:addressbook-query xmlns:card=\"urn:ietf:params:xml:ns:carddav\" xmlns:d=\"DAV:\"><d:prop><d:test/></d:prop></card:addressbook-query>\n"),
            "REPORT",
        )
        .fake();
    let client = tester.client();

    let result = client.addressbook_query(["{DAV:}test"], "").await.unwrap();

    tester.assert();
    assert_eq!(result, etag_result(None));
}

#[laravel::test(app = app)]
async fn it_run_proppatch(_app: Application) {
    let tester = DavTester::new()
        .add_response(
            "https://test",
            multistatus(VALUE_RESPONSE).status(207),
            Some("<?xml version=\"1.0\"?>\n<d:propertyupdate xmlns:d=\"DAV:\" xmlns:s=\"http://sabredav.org/ns\">\n <d:set>\n  <d:prop>\n   <d:test>value</d:test>\n  </d:prop>\n </d:set>\n</d:propertyupdate>\n"),
            "PROPPATCH",
        )
        .fake();
    let client = tester.client();

    client
        .prop_patch(&[("{DAV:}test", Some("value"))], "")
        .await
        .unwrap();

    tester.assert();
}

#[laravel::test(app = app)]
async fn it_run_proppatch_error(_app: Application) {
    // PHP's fixture put both properties in one d:set and never asserted it; sabre/dav 4.6
    // writes one d:set per property, as this body does.
    let tester = DavTester::new()
        .add_response(
            "https://test",
            multistatus("<d:response><d:href>href</d:href><d:propstat><d:prop><d:test>x</d:test></d:prop><d:status>HTTP/1.1 405 OK</d:status></d:propstat><d:propstat><d:prop><d:excerpt>x</d:excerpt></d:prop><d:status>HTTP/1.1 500 OK</d:status></d:propstat></d:response>").status(207),
            Some("<?xml version=\"1.0\"?>\n<d:propertyupdate xmlns:d=\"DAV:\" xmlns:s=\"http://sabredav.org/ns\">\n <d:set>\n  <d:prop>\n   <d:test>value</d:test>\n  </d:prop>\n </d:set>\n <d:set>\n  <d:prop>\n   <d:excerpt>value</d:excerpt>\n  </d:prop>\n </d:set>\n</d:propertyupdate>\n"),
            "PROPPATCH",
        )
        .fake();
    let client = tester.client();

    let error = client
        .prop_patch(
            &[
                ("{DAV:}test", Some("value")),
                ("{DAV:}excerpt", Some("value")),
            ],
            "",
        )
        .await
        .unwrap_err();

    tester.assert();
    assert!(matches!(error, DavError::Client(_)), "{error:?}");
    assert_eq!(
        error.to_string(),
        "PROPPATCH failed. The following properties errored: {DAV:}test (405), {DAV:}excerpt (500)"
    );
}
