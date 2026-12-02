//! Requests through [`Bind`] against the dev MySQL's `monica_test` database, with a
//! [`CurrentAccount`] that reads the account from an `x-account-id` header.

use std::sync::Arc;

use async_trait::async_trait;
use laravel::axum::http::request::Parts;
use laravel::db;
use laravel::model::{Column, model};
use laravel::testing::prelude::*;

use super::testing::{act_as_account, act_as_guest};
use super::{Bind, CurrentAccount, RouteBinding};
use crate::hashing::IdHasher;
use crate::scoping::AccountScoped;

const SALT: &str = "binding test salt";

struct HeaderAccount;

#[async_trait]
impl CurrentAccount for HeaderAccount {
    async fn account_id(&self, request: &Parts) -> laravel::Result<Option<i64>> {
        Ok(request
            .headers
            .get("x-account-id")
            .and_then(|value| value.to_str().ok()?.parse().ok()))
    }
}

/// PHP's `ModelBinding`.
#[model(table = "core_test_bound")]
struct Plain {
    id: i64,
    account_id: i64,
    contact_id: i64,
}

impl AccountScoped for Plain {
    const ACCOUNT_ID: Column<Self, i64> = Plain::account_id;
}

impl RouteBinding for Plain {
    const PARAMETER: &str = "plain";
    const ID: Column<Self, i64> = Plain::id;
}

/// PHP's `ModelBindingHasherWithContact`.
#[model(table = "core_test_bound")]
struct Hashed {
    id: i64,
    account_id: i64,
    contact_id: i64,
}

impl AccountScoped for Hashed {
    const ACCOUNT_ID: Column<Self, i64> = Hashed::account_id;
}

impl RouteBinding for Hashed {
    const PARAMETER: &str = "hashed";
    const ID: Column<Self, i64> = Hashed::id;
    const HASHED: bool = true;
    const CONTACT_ID: Option<Column<Self, i64>> = Some(Hashed::contact_id);
}

/// PHP's `ModelBinding`, over its own table for the `act_as_account` test.
#[model(table = "core_test_acting")]
struct Acting {
    id: i64,
    account_id: i64,
}

impl AccountScoped for Acting {
    const ACCOUNT_ID: Column<Self, i64> = Acting::account_id;
}

impl RouteBinding for Acting {
    const PARAMETER: &str = "acting";
    const ID: Column<Self, i64> = Acting::id;
}

async fn acting(Bind(row): Bind<Acting>) -> String {
    row.id.to_string()
}

async fn plain(Bind(row): Bind<Plain>) -> String {
    row.id.to_string()
}

async fn hashed(Bind(row): Bind<Hashed>) -> String {
    format!("{} {}", row.id, row.hash_id())
}

fn app() -> Application {
    app_with(true)
}

/// The app, with [`HeaderAccount`] registered or with no `CurrentAccount` at all.
fn app_with(header_account: bool) -> Application {
    let mut builder = Application::configure().for_testing(env!("CARGO_MANIFEST_DIR"));
    for (key, default) in [
        ("DB_TEST_HOST", "127.0.0.1"),
        ("DB_TEST_PORT", "3306"),
        ("DB_TEST_DATABASE", "monica_test"),
        ("DB_TEST_USERNAME", "monica"),
        ("DB_TEST_PASSWORD", "monica"),
    ] {
        if std::env::var_os(key).is_none() {
            builder = builder.with_env(key, default);
        }
    }
    builder
        .with_envs([("HASH_SALT", SALT), ("HASH_LENGTH", "18")])
        .with_config(|config, env| {
            config.discover("monica_core", env);
            crate::db::configure_testing(config, env);
        })
        .with_services(move |app| {
            if header_account {
                app.instance_as::<dyn CurrentAccount>(Arc::new(HeaderAccount));
            }
            app.routing().web(|route| {
                route.get("/plain/{plain}", plain);
                route.get("/acting/{acting}", acting);
                route.get("/people/{contact}/hashed/{hashed}", hashed);
                route.get("/hashed/{hashed}", hashed);
            });
        })
        .create()
}

#[laravel::test(app = app)]
async fn bindings_find_rows_of_the_user_s_account_only(app: Application) -> laravel::Result<()> {
    db::query!("DROP TABLE IF EXISTS core_test_bound")
        .statement()
        .await?;
    db::query!(
        "CREATE TABLE core_test_bound (id BIGINT UNSIGNED PRIMARY KEY, account_id BIGINT NOT NULL, contact_id BIGINT NOT NULL)"
    )
    .statement()
    .await?;
    // Row 5 is account 1's, of contact 3; row 6 is account 2's, of contact 4.
    db::query!("INSERT INTO core_test_bound VALUES (5, 1, 3), (6, 2, 4)")
        .statement()
        .await?;

    let hasher = IdHasher::new(SALT, 18);
    let (h3, h4, h5, h6) = (
        hasher.encode_id(3),
        hasher.encode_id(4),
        hasher.encode_id(5),
        hasher.encode_id(6),
    );
    let get = |uri: String, account: Option<&str>| {
        let request = app.get(&uri);
        match account {
            Some(account) => request.header("x-account-id", account),
            None => request,
        }
    };

    // ModelBinding: by id, in the user's account.
    get("/plain/5".into(), Some("1"))
        .await
        .assert_ok()
        .assert_see("5");
    get("/plain/6".into(), Some("1")).await.assert_not_found();
    get("/plain/5".into(), None).await.assert_not_found();
    get("/plain/5abc".into(), Some("1"))
        .await
        .assert_not_found();

    // ModelBindingHasherWithContact: by hash, in the account, of the {contact}.
    get(format!("/people/{h3}/hashed/{h5}"), Some("1"))
        .await
        .assert_ok()
        .assert_see(&format!("5 {h5}"));
    get(format!("/people/{h4}/hashed/{h5}"), Some("1"))
        .await
        .assert_not_found();
    get(format!("/people/{h4}/hashed/{h6}"), Some("1"))
        .await
        .assert_not_found();
    get(format!("/people/{h3}/hashed/{h5}"), None)
        .await
        .assert_not_found();
    // No {contact} parameter: PHP's null contact, a 404.
    get(format!("/hashed/{h5}"), Some("1"))
        .await
        .assert_not_found();
    // Not a hash: PHP's WrongIdException, a 500.
    get(format!("/people/{h3}/hashed/5"), Some("1"))
        .await
        .assert_status(500);
    // A hash of an id too large for a row: PHP decodes it and finds nothing, a 404.
    let too_large = format!(
        "h:{}",
        crate::hashing::Hashids::new(SALT, 18).encode(&[u128::from(u64::MAX) + 1])
    );
    get(format!("/people/{h3}/hashed/{too_large}"), Some("1"))
        .await
        .assert_not_found();
    let past_i64 = hasher.encode_id(u64::MAX);
    get(format!("/people/{h3}/hashed/{past_i64}"), Some("1"))
        .await
        .assert_not_found();

    db::query!("DROP TABLE core_test_bound").statement().await?;
    Ok(())
}

fn app_without_current_account() -> Application {
    app_with(false)
}

#[laravel::test(app = app_without_current_account)]
async fn act_as_account_stands_in_for_the_auth_section(app: Application) -> laravel::Result<()> {
    db::query!("DROP TABLE IF EXISTS core_test_acting")
        .statement()
        .await?;
    db::query!(
        "CREATE TABLE core_test_acting (id BIGINT UNSIGNED PRIMARY KEY, account_id BIGINT NOT NULL)"
    )
    .statement()
    .await?;
    // Row 7 is account A's (1), row 8 account B's (2).
    db::query!("INSERT INTO core_test_acting VALUES (7, 1), (8, 2)")
        .statement()
        .await?;

    // No CurrentAccount registered: the binding can't scope, a 500.
    app.get("/acting/7").await.assert_status(500);

    act_as_account(&app, 1);
    app.get("/acting/7").await.assert_ok().assert_see("7");
    app.get("/acting/8").await.assert_not_found();

    act_as_account(&app, 2);
    app.get("/acting/8").await.assert_ok().assert_see("8");

    act_as_guest(&app);
    app.get("/acting/8").await.assert_not_found();

    db::query!("DROP TABLE core_test_acting")
        .statement()
        .await?;
    Ok(())
}
