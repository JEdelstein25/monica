use std::sync::Arc;

use async_trait::async_trait;
use laravel::http::Request;
use laravel::testing::prelude::*;
use monica_core::schedule::ScheduledEntries;
use monica_frontend::{CurrentUser, SharedUser};

struct SignedIn(SharedUser);

#[async_trait]
impl CurrentUser for SignedIn {
    async fn user(&self, _request: &Request) -> laravel::Result<Option<SharedUser>> {
        Ok(Some(self.0.clone()))
    }
}

/// The frontend section with a stub page at `/`, as `user` when there is one.
fn app_as(user: Option<SharedUser>) -> Application {
    Application::configure()
        .with_services(move |app| {
            monica_frontend::register(app, &mut ScheduledEntries::default());
            if let Some(user) = user {
                app.instance_as::<dyn CurrentUser>(Arc::new(SignedIn(user)));
            }
            app.routing().web(|route| {
                route.inertia("/", "Dashboard/Index");
            });
        })
        // The base path is rust/, where package.json and resources/js live.
        .for_testing(concat!(env!("CARGO_MANIFEST_DIR"), "/.."))
        .create()
}

fn user(locale: &str, timezone: Option<&str>) -> SharedUser {
    user_with_name_order(locale, timezone, "firstname_lastname")
}

fn user_with_name_order(locale: &str, timezone: Option<&str>, name_order: &str) -> SharedUser {
    SharedUser {
        id: 42,
        account_id: 7,
        name: "Layla Haddad".to_owned(),
        locale: locale.to_owned(),
        timezone: timezone.map(str::to_owned),
        profile_active_tab: "notes".to_owned(),
        name_order: name_order.to_owned(),
    }
}

fn arabic_user() -> Application {
    app_as(Some(user("ar_SA", Some("Asia/Riyadh"))))
}

fn english_user() -> Application {
    app_as(Some(user("en", None)))
}

fn guest() -> Application {
    app_as(None)
}

#[laravel::test(app = arabic_user)]
async fn the_root_page_shares_the_signed_in_users_props(app: Application) {
    let response = app.get("/").await;
    response.assert_ok();

    let html = response.text();
    assert!(html.contains(r#"<html lang="ar_SA" dir="rtl">"#), "{html}");

    response
        .assert_inertia()
        .component("Dashboard/Index")
        .scope("auth", |auth| {
            auth.equals("account_id", 7).scope("user", |user| {
                user.equals("id", 42)
                    .equals("name", "Layla Haddad")
                    .equals("timezone", "Asia/Riyadh")
                    .equals("profile_active_tab", "notes")
                    .equals("form_name_order", "firstname")
            })
        })
        .equals("locale", "ar_SA")
        .equals("htmldir", "rtl")
        .equals("env", "testing")
        .has("version")
        .equals("support_email_address", "support@monicahq.com")
        .equals("new_version", serde_json::Value::Null)
        .scope("flash", |flash| flash.has("success").has("status"))
        .has("errors");
}

#[laravel::test(app = english_user)]
async fn left_to_right_users_get_ltr_and_lang_overrides_the_users_locale(app: Application) {
    let response = app.get("/").await;
    assert!(response.text().contains(r#"<html lang="en" dir="ltr">"#));
    response
        .assert_inertia()
        .equals("auth.user.timezone", serde_json::Value::Null);

    let response = app.get("/?lang=he").await;
    assert!(response.text().contains(r#"<html lang="he" dir="rtl">"#));
    response.assert_inertia().equals("htmldir", "rtl");
}

#[laravel::test(app = guest)]
async fn guests_get_no_user(app: Application) {
    app.get("/")
        .await
        .assert_inertia()
        .equals("auth.user", serde_json::Value::Null)
        .equals("auth.account_id", serde_json::Value::Null)
        .equals("locale", "en")
        .equals("htmldir", "ltr");
}

#[laravel::test]
fn html_dir_matches_locale_helper() {
    for (locale, dir) in [
        ("ar", "rtl"),
        ("fa_IR", "rtl"),
        ("he-IL", "rtl"),
        ("UR", "rtl"),
        ("en", "ltr"),
        ("fr", "ltr"),
        ("arn", "ltr"),
    ] {
        assert_eq!(monica_frontend::html_dir(locale), dir, "{locale}");
    }
}

/// An Arabic user who writes the last name first, like `lastname_firstname` in Monica 4.x.
fn arabic_lastname_first_user() -> Application {
    app_as(Some(user_with_name_order(
        "ar",
        None,
        "nickname_lastname_firstname",
    )))
}

#[laravel::test(app = english_user)]
async fn the_stub_page_renders_for_an_english_user(app: Application) {
    let response = app.get("/shell/stub").await;
    assert!(response.text().contains(r#"<html lang="en" dir="ltr">"#));
    response
        .assert_inertia()
        .component("Shell/Stub")
        .equals("locale", "en")
        .equals("auth.user.form_name_order", "firstname");
}

#[laravel::test(app = arabic_lastname_first_user)]
async fn the_stub_page_is_right_to_left_for_an_arabic_user(app: Application) {
    let response = app.get("/shell/stub").await;
    assert!(response.text().contains(r#"<html lang="ar" dir="rtl">"#));
    response
        .assert_inertia()
        .component("Shell/Stub")
        .equals("htmldir", "rtl")
        .equals("auth.user.form_name_order", "lastname");
}

#[laravel::test(app = english_user)]
async fn a_success_flash_shows_on_the_page_after_the_redirect_only(app: Application) {
    let flashed = app.get("/shell/stub/flash").follow_redirects().await;
    flashed.assert_inertia().component("Shell/Stub").equals(
        "flash.success",
        "This message was flashed before the redirect.",
    );

    app.get("/shell/stub")
        .with_cookies_from(&flashed)
        .await
        .assert_inertia()
        .equals("flash.success", serde_json::Value::Null);
}
