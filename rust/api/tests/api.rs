//! tests/Api/ApiControllerTest.php and ApiAuthenticateTest.php, plus the shared response shapes.
//! Expected bodies are PHP's, captured from the legacy app with the host changed to localhost.

use std::sync::Arc;

use app::{SECTIONS, Section};
use async_trait::async_trait;
use laravel::container::Registrar;
use laravel::http::{Request, Response};
use laravel::pagination::Paginator;
use laravel::testing::prelude::*;
use monica_api::auth::{ApiAuthenticator, ApiUser};
use monica_api::controller::ApiController;
use monica_api::resource::Collection;
use monica_core::schedule::ScheduledEntries;
use serde::{Deserialize, Serialize};

/// Authenticates every request that sends `Authorization: Bearer test`.
struct TestTokens;

#[async_trait]
impl ApiAuthenticator for TestTokens {
    async fn user(&self, request: &Request) -> laravel::Result<Option<ApiUser>> {
        Ok(
            (request.header("authorization") == Some("Bearer test")).then(|| ApiUser {
                id: 1,
                account_id: 1,
                locale: "en".to_owned(),
            }),
        )
    }
}

#[derive(Serialize)]
struct Thing {
    id: u64,
}

#[laravel::query]
struct PageQuery {
    total: u64,
    per_page: u64,
    lang: Option<String>,
}

/// A page of `{id}` items out of `total`, as a resource collection would return it.
async fn things(request: Request) -> laravel::Result<Response> {
    let query: PageQuery = request.query().await?;
    let page = laravel::pagination::current_page();
    let first = (page - 1) * query.per_page + 1;
    let items = (first..=query.total.min(first + query.per_page - 1))
        .map(|id| Thing { id })
        .collect();
    let paginator = Paginator::new(items, query.total, query.per_page, page);
    let locale = query.lang.as_deref().unwrap_or("en");

    Ok(monica_api::json::response(
        200,
        &Collection::new(paginator, locale),
    ))
}

fn test_section_register(app: &mut Registrar, _: &mut ScheduledEntries) {
    app.instance_as::<dyn ApiAuthenticator>(Arc::new(TestTokens));
    app.routing().api(|route| {
        route.get("/things", things);
    });
}

fn create() -> Application {
    let mut sections = SECTIONS.to_vec();
    sections.push(Section {
        name: "test",
        crate_name: "no_config_sections",
        configure: |app| app,
        register: test_section_register,
    });
    app::configure_with(sections, monica_core::schedule::gate)
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .create()
}

#[test]
fn get_http_status_code_returns_the_status_code() {
    let controller = ApiController::new();
    assert_eq!(controller.responder.http_status_code(), 200);

    let responder = controller.responder.set_http_status_code(300);
    assert_eq!(responder.http_status_code(), 300);
}

#[test]
fn get_error_code_returns_the_error_code() {
    let controller = ApiController::new();
    assert_eq!(controller.responder.error_code(), None);

    let responder = controller.responder.set_error_code(30);
    assert_eq!(responder.error_code(), Some(30));
}

#[test]
fn get_with_parameter_returns_the_parameter() {
    let mut controller = ApiController::new();
    assert_eq!(controller.with_parameter(), None);

    controller.set_with_parameter("test");
    assert_eq!(controller.with_parameter(), Some("test"));
}

#[test]
fn get_limit_per_page_code_returns_the_limit_per_page() {
    let mut controller = ApiController::new();
    assert_eq!(controller.limit_per_page(), 0);

    controller.set_limit_per_page(30);
    assert_eq!(controller.limit_per_page(), 30);
}

#[test]
fn it_gets_the_sort_criteria() {
    let mut controller = ApiController::new();
    assert_eq!(controller.sort_criteria(), "created_at");

    controller.set_sort_criteria("created_at");
    assert_eq!(controller.sort_criteria(), "created_at");
}

#[test]
fn it_only_accepts_some_sorting_parameters() {
    let mut controller = ApiController::new();
    controller.set_sort_criteria("created_at");
    assert_eq!(controller.sort_criteria(), "created_at");

    controller.set_sort_criteria("anything");
    assert_eq!(controller.sort_criteria(), "");
}

#[test]
fn it_sets_the_order_by_parameters() {
    let mut controller = ApiController::new();
    controller.set_sort_criteria("created_at");
    assert_eq!(controller.sort_criteria(), "created_at");
    assert_eq!(controller.sort_direction(), "asc");

    controller.set_sort_criteria("-created_at");
    assert_eq!(controller.sort_criteria(), "created_at");
    assert_eq!(controller.sort_direction(), "desc");
}

#[laravel::test(app = create)]
async fn root_api(app: Application) {
    let response = app
        .get("/api")
        .header("accept", "application/json")
        .header("authorization", "Bearer test")
        .await;

    response
        .assert_ok()
        .assert_header("content-type", "application/json");
    assert_eq!(
        response.text(),
        r#"{"success":{"message":"Welcome to Monica"},"links":{"activities_url":"http:\/\/localhost\/api\/activities","addresses_url":"http:\/\/localhost\/api\/addresses","calls_url":"http:\/\/localhost\/api\/calls","contacts_url":"http:\/\/localhost\/api\/contacts","conversations_url":"http:\/\/localhost\/api\/conversations","countries_url":"http:\/\/localhost\/api\/countries","currencies_url":"http:\/\/localhost\/api\/currencies","documents_url":"http:\/\/localhost\/api\/documents","journal_url":"http:\/\/localhost\/api\/journal","notes_url":"http:\/\/localhost\/api\/notes","relationships_url":"http:\/\/localhost\/api\/contacts\/:contactId\/relationships","reminders_url":"http:\/\/localhost\/api\/reminders","statistics_url":"http:\/\/localhost\/api\/statistics"}}"#,
    );
}

#[laravel::test(app = create)]
async fn guest_is_rejected(app: Application) {
    for path in ["/api", "/api/contacts"] {
        let response = app.get(path).header("accept", "application/json").await;
        response
            .assert_status(401)
            .assert_header("content-type", "application/json");
        assert_eq!(response.text(), r#"{"message":"Unauthenticated."}"#);

        // Bearer tokens the guard doesn't know are guests too.
        app.get(path)
            .header("accept", "application/json")
            .header("authorization", "Bearer other")
            .await
            .assert_status(401);
    }
}

#[laravel::test(app = create)]
async fn a_guest_that_does_not_expect_json_is_redirected_to_the_login_page(app: Application) {
    for path in ["/api", "/api/contacts"] {
        app.get(path)
            .await
            .assert_status(302)
            .assert_header("location", "http://localhost")
            .assert_header("content-type", "text/html; charset=utf-8")
            .assert_see("Redirecting to <a href=\"http://localhost\">http://localhost</a>.");
    }

    // An XHR that accepts anything expects JSON, as in Laravel 9.
    app.get("/api")
        .header("x-requested-with", "XMLHttpRequest")
        .await
        .assert_status(401);
}

#[laravel::test(app = create)]
async fn a_collection_has_laravels_links_and_meta(app: Application) {
    let response = app
        .get("/api/things?total=20&per_page=1&page=10")
        .header("accept", "application/json")
        .await;

    response.assert_ok();
    assert_eq!(
        response.text(),
        r#"{"data":[{"id":10}],"links":{"first":"http:\/\/localhost\/api\/things?page=1","last":"http:\/\/localhost\/api\/things?page=20","prev":"http:\/\/localhost\/api\/things?page=9","next":"http:\/\/localhost\/api\/things?page=11"},"meta":{"current_page":10,"from":10,"last_page":20,"links":[{"url":"http:\/\/localhost\/api\/things?page=9","label":"\u276e Previous","active":false},{"url":"http:\/\/localhost\/api\/things?page=1","label":"1","active":false},{"url":"http:\/\/localhost\/api\/things?page=2","label":"2","active":false},{"url":null,"label":"...","active":false},{"url":"http:\/\/localhost\/api\/things?page=7","label":"7","active":false},{"url":"http:\/\/localhost\/api\/things?page=8","label":"8","active":false},{"url":"http:\/\/localhost\/api\/things?page=9","label":"9","active":false},{"url":"http:\/\/localhost\/api\/things?page=10","label":"10","active":true},{"url":"http:\/\/localhost\/api\/things?page=11","label":"11","active":false},{"url":"http:\/\/localhost\/api\/things?page=12","label":"12","active":false},{"url":"http:\/\/localhost\/api\/things?page=13","label":"13","active":false},{"url":null,"label":"...","active":false},{"url":"http:\/\/localhost\/api\/things?page=19","label":"19","active":false},{"url":"http:\/\/localhost\/api\/things?page=20","label":"20","active":false},{"url":"http:\/\/localhost\/api\/things?page=11","label":"Next \u276f","active":false}],"path":"http:\/\/localhost\/api\/things","per_page":1,"to":10,"total":20}}"#,
    );
}

#[laravel::test(app = create)]
async fn an_empty_collection_has_null_bounds(app: Application) {
    let response = app.get("/api/things?total=0&per_page=1").await;

    assert_eq!(
        response.text(),
        r#"{"data":[],"links":{"first":"http:\/\/localhost\/api\/things?page=1","last":"http:\/\/localhost\/api\/things?page=1","prev":null,"next":null},"meta":{"current_page":1,"from":null,"last_page":1,"links":[{"url":null,"label":"\u276e Previous","active":false},{"url":"http:\/\/localhost\/api\/things?page=1","label":"1","active":true},{"url":null,"label":"Next \u276f","active":false}],"path":"http:\/\/localhost\/api\/things","per_page":1,"to":null,"total":0}}"#,
    );
}

#[derive(Deserialize)]
struct Label {
    label: String,
}

#[laravel::test(app = create)]
async fn collection_labels_are_translated(app: Application) {
    let response = app.get("/api/things?total=3&per_page=1&lang=fr").await;
    let links: Vec<Label> =
        serde_json::from_value(response.json()["meta"]["links"].clone()).expect("links");

    assert_eq!(links.first().map(|l| l.label.as_str()), Some("❮ Précédent"));
    assert_eq!(links.last().map(|l| l.label.as_str()), Some("Suivant ❯"));
}
