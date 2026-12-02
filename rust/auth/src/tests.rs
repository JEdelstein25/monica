//! Passwords and 2FA secrets that the PHP app wrote (`fixtures.json`), read by the Rust app, on
//! the dev MySQL's `monica_test`. Each test creates its own account and deletes it, which
//! cascades to its users.
//!
//! The app reads only the variables set here, not the process's environment or a `.env`, so
//! `BCRYPT_ROUNDS` is unset, as in a deployment that never set it.

use laravel::auth::{Auth, Authenticatable, RememberToken};
use laravel::config::Env;
use laravel::config::hashing::Hashing;
use laravel::crypt::DecryptError;
use laravel::db::{self, col};
use laravel::hash::{self, Password, PasswordHash};
use laravel::http::StatusCode;
use laravel::model::{self, create, model};
use laravel::prelude::*;
use laravel::testing::prelude::*;
use monica_core::models::{Account, User};
use serde_json::Value as Json;

use crate::config::hashing::{PHP_ROUNDS, hashing};

/// `base64:` and 32 bytes of 0x07, the key `fixtures.json`'s `google2fa_secret` was encrypted with.
const FIXED_KEY: &str = "base64:BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";

fn fixture(name: &str) -> String {
    let fixtures: Json =
        serde_json::from_str(include_str!("fixtures.json")).expect("fixtures.json is JSON");
    fixtures[name]
        .as_str()
        .expect("a fixture is a string")
        .to_owned()
}

/// The fields of `users` that a login reads, as the session guard's user type, until
/// `monica_core::models::User` implements `Authenticatable`.
#[model(table = "users")]
#[derive(Authenticatable)]
struct LoginUser {
    id: i64,
    email: String,
    #[serde(skip)]
    password: PasswordHash,
    #[serde(skip)]
    remember_token: Option<RememberToken>,
}

#[laravel::input]
struct Login {
    email: String,
    // A String, not a `Password`: PHP accepted passwords over 72 bytes and hashed the first 72.
    password: String,
}

/// Checks the credentials as a login does, and answers whether they matched.
async fn validate(auth: Auth<LoginUser>, request: Request) -> laravel::Result<&'static str> {
    let form: Login = request.parse()?;
    let user = auth
        .validate(&form.email, &Password::from(form.password))
        .await?;
    Ok(if user.is_some() { "valid" } else { "invalid" })
}

fn app() -> Application {
    let var = |key: &str, default: &str| std::env::var(key).unwrap_or_else(|_| default.to_owned());
    let env = Env::from_iter([
        ("APP_ENV", "testing".to_owned()),
        ("APP_KEY", FIXED_KEY.to_owned()),
        ("SESSION_DRIVER", "memory".to_owned()),
        ("CACHE_STORE", "memory".to_owned()),
        ("QUEUE_CONNECTION", "sync".to_owned()),
        ("DB_TEST_HOST", var("DB_TEST_HOST", "127.0.0.1")),
        ("DB_TEST_PORT", var("DB_TEST_PORT", "3306")),
        ("DB_TEST_DATABASE", var("DB_TEST_DATABASE", "monica_test")),
        ("DB_TEST_USERNAME", var("DB_TEST_USERNAME", "monica")),
        ("DB_TEST_PASSWORD", var("DB_TEST_PASSWORD", "monica")),
    ]);
    Application::configure()
        .replace_env(env)
        .with_config(|config, env| {
            monica_core::db::configure_testing(config, env);
            config.discover("monica_auth", env);
        })
        .with_auth(|auth, _| {
            auth.session::<model::Users<LoginUser>>();
        })
        .with_routing(|routing, _| {
            routing.web(|route| {
                route.post("/validate", validate);
            });
        })
        .create()
}

async fn new_user(
    email: &str,
    password: &str,
    google2fa_secret: Option<&str>,
) -> laravel::Result<(Account, i64)> {
    let account = create!(Account {
        api_key: "monica-auth test"
    })
    .await?;
    // Emails are unique, so remove one an earlier failed run left behind.
    db::table("users")
        .filter(col("email").eq(email))
        .delete()
        .await?;
    let id = db::table("users")
        .insert_get_id(
            db::values! {
                account_id: account.id,
                first_name: "John",
                last_name: "Doe",
                email: email,
                password: password,
                google2fa_secret: google2fa_secret,
            },
            "id",
        )
        .await?;
    Ok((account, id))
}

#[test]
fn bcrypt_rounds_default_to_php_s_10_and_an_explicit_value_wins() {
    assert_eq!(
        hashing(&Env::from_iter([("APP_ENV", "production")])).rounds,
        PHP_ROUNDS
    );
    assert_eq!(
        hashing(&Env::from_iter([("BCRYPT_ROUNDS", "12")])),
        Hashing { rounds: 12 }
    );
}

#[laravel::test(app = app)]
async fn verifies_php_hashes_and_writes_hashes_php_reads() -> laravel::Result<()> {
    assert!(
        hash::check(
            fixture("password"),
            &PasswordHash::from(fixture("password_hash"))
        )
        .await
    );
    assert!(!hash::check("wrong", &PasswordHash::from(fixture("password_hash"))).await);
    // PHP hashed only the first 72 bytes, so another tail matches too.
    let long_hash = PasswordHash::from(fixture("long_password_hash"));
    assert!(hash::check(fixture("long_password"), &long_hash).await);
    assert!(
        hash::check(
            format!("{}other", &fixture("long_password")[..72]),
            &long_hash
        )
        .await
    );
    assert!(!hash::check(&fixture("long_password")[..71], &long_hash).await);

    assert!(!hash::needs_rehash(fixture("password_hash")));
    let made = hash::make("from rust").await?;
    assert!(
        made.as_str().starts_with("$2y$10$"),
        "PHP's format and cost"
    );
    Ok(())
}

#[laravel::test(app = app)]
async fn a_login_keeps_the_php_hash(app: Application) -> laravel::Result<()> {
    let email = "monica-auth-rehash@example.com";
    let php_hash = fixture("password_hash");
    let (account, id) = new_user(email, &php_hash, None).await?;

    app.post("/validate")
        .form([("email", email), ("password", "wrong")])
        .await
        .assert_see("invalid");
    app.post("/validate")
        .form([("email", email), ("password", fixture("password").as_str())])
        .await
        .assert_see("valid")
        .assert_dont_see("invalid");

    let stored: String = db::table("users")
        .filter(col("id").eq(id))
        .value("password")
        .await?
        .expect("the user exists");
    assert_eq!(
        stored, php_hash,
        "a Rust login must not rehash PHP's cost-10 hash"
    );

    account.delete().await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn reads_and_writes_a_google2fa_secret_as_php_does() -> laravel::Result<()> {
    let email = "monica-auth-2fa@example.com";
    let (account, id) = new_user(
        email,
        &fixture("password_hash"),
        Some(&fixture("google2fa_secret")),
    )
    .await?;

    let mut user = User::find_or_fail(id).await?;
    assert_eq!(
        user.google2fa_secret_value()?.as_deref(),
        Some(fixture("google2fa_plaintext").as_str())
    );

    user.set_google2fa_secret(Some("KRSXG5CTMVRXEZLU")).await?;
    let user = User::find_or_fail(id).await?;
    let raw = user
        .google2fa_secret
        .as_deref()
        .expect("a secret is stored");
    assert!(!raw.contains("KRSXG5CTMVRXEZLU"), "the secret is encrypted");
    assert_eq!(
        user.google2fa_secret_value()?.as_deref(),
        Some("KRSXG5CTMVRXEZLU")
    );

    account.delete().await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn a_tampered_google2fa_secret_is_a_server_error_not_2fa_off() -> laravel::Result<()> {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;

    let mut payload: Json = serde_json::from_slice(&engine.decode(fixture("google2fa_secret"))?)?;
    let mac = payload["mac"].as_str().expect("the payload has a mac");
    let flipped = if mac.starts_with('0') { "1" } else { "0" };
    payload["mac"] = format!("{flipped}{}", &mac[1..]).into();
    let tampered = engine.encode(payload.to_string());

    let email = "monica-auth-2fa-tampered@example.com";
    let (account, id) = new_user(email, &fixture("password_hash"), Some(&tampered)).await?;

    let error = User::find_or_fail(id)
        .await?
        .google2fa_secret_value()
        .expect_err("a tampered secret must not read as a secret or as no secret");
    assert_eq!(
        error.downcast_ref::<DecryptError>(),
        Some(&DecryptError::InvalidMac)
    );
    // A 500 is reported to the log; it never reads as "2FA off".
    assert_eq!(error.status(), StatusCode::INTERNAL_SERVER_ERROR);

    account.delete().await?;
    Ok(())
}
