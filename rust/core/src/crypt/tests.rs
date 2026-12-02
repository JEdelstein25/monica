//! `fixtures.json` holds payloads that Monica's PHP app (PHP 8.2, Laravel 9) encrypted:
//!
//! - `fixed_key`: under the public test key of 32 bytes of 0x07, so they run anywhere.
//! - `shared_app_key`: under the orb's shared dev `APP_KEY`, including a `google2fa_secret` set
//!   through the User model and an address book subscription password, read back from the
//!   database. The key comes from `APP_KEY`, or else from `.amp/env/shared.env`, and is never in
//!   the repository. Without that key (the `canary` doesn't decrypt) the test skips them.

use laravel::crypt::DecryptError;
use laravel::testing::prelude::*;
use serde_json::Value as Json;

use super::{Key, Value, decrypt, decrypt_string, encrypt, encrypt_string};

/// `base64:` and 32 bytes of 0x07.
const FIXED_KEY: &str = "base64:BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=";

fn fixtures() -> Json {
    serde_json::from_str(include_str!("fixtures.json")).expect("fixtures.json is JSON")
}

fn fixture(set: &str, name: &str) -> String {
    let fixtures = fixtures();
    let entry = &fixtures[set][name];
    entry
        .get("payload")
        .unwrap_or(entry)
        .as_str()
        .expect("a fixture payload is a string")
        .to_owned()
}

fn app_with_key(key: &str) -> Application {
    Application::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_env("APP_KEY", key)
        .create()
}

fn fixed_app() -> Application {
    app_with_key(FIXED_KEY)
}

fn shared_key() -> Option<String> {
    if let Some(key) = std::env::var("APP_KEY").ok().filter(|key| !key.is_empty()) {
        return Some(key);
    }
    let path = concat!(env!("CARGO_MANIFEST_DIR"), "/../../.amp/env/shared.env");
    let env = std::fs::read_to_string(path).ok()?;
    env.lines()
        .find_map(|line| line.strip_prefix("APP_KEY="))
        .map(|key| key.trim().trim_matches('"').to_owned())
}

fn shared_app() -> Application {
    // A fresh random key when there's no shared one; the test then skips.
    let key = shared_key().unwrap_or_else(|| {
        laravel::crypt::Encrypter::generate_key(laravel::crypt::Cipher::Aes256Cbc)
    });
    app_with_key(&key)
}

/// PHP's `['first', 'key' => 'value', 7 => true, 'nested' => [1, null, false], 'neg' => -12]`.
fn php_array() -> Value {
    Value::Array(vec![
        (Key::Int(0), "first".into()),
        (Key::String("key".into()), "value".into()),
        (Key::Int(7), true.into()),
        (
            Key::String("nested".into()),
            Value::Array(vec![
                (Key::Int(0), 1.into()),
                (Key::Int(1), Value::Null),
                (Key::Int(2), false.into()),
            ]),
        ),
        (Key::String("neg".into()), (-12).into()),
    ])
}

#[test]
fn serializes_like_php() {
    // PHP 8.2's serialize() of the same array.
    let php = r#"a:5:{i:0;s:5:"first";s:3:"key";s:5:"value";i:7;b:1;s:6:"nested";a:3:{i:0;i:1;i:1;N;i:2;b:0;}s:3:"neg";i:-12;}"#;
    assert_eq!(php_array().serialize(), php);
    assert_eq!(Value::unserialize(php), Ok(php_array()));
    // The length counts bytes, not characters.
    assert_eq!(Value::from("é\"").serialize(), "s:3:\"é\"\";");
    assert_eq!(Value::unserialize("s:3:\"é\"\";"), Ok("é\"".into()));
}

#[test]
fn rejects_what_it_cannot_read() {
    for input in [
        "",
        "s:4:\"abc\";",
        "s:2:\"abc\";",
        "s:-1:\"\";",
        "i:;",
        "i:1",
        "i:1;i:2;",
        "b:2;",
        "d:0.5;",
        "O:8:\"stdClass\":0:{}",
        "a:2:{i:0;N;}",
        "a:1:{N;N;}",
        "s:1:\"\u{e9}\";",
    ] {
        assert!(
            Value::unserialize(input).is_err(),
            "{input:?} should not unserialize"
        );
    }
}

#[laravel::test(app = fixed_app)]
async fn decrypts_php_encrypt_output() -> laravel::Result<()> {
    let cases: [(&str, Value); 9] = [
        ("string", "hunter2 — ünïcödé".into()),
        ("empty_string", "".into()),
        ("int", 42.into()),
        ("negative_int", (-9_007_199_254_740_993).into()),
        ("true", true.into()),
        ("false", false.into()),
        ("null", Value::Null),
        ("array", php_array()),
        ("empty_array", Value::Array(vec![])),
    ];
    for (name, expected) in cases {
        assert_eq!(decrypt(&fixture("fixed_key", name))?, expected, "{name}");
    }
    assert_eq!(
        decrypt_string(&fixture("fixed_key", "encrypt_string"))?,
        "plain ünï \"string\""
    );
    // encryptString output isn't serialized, so decrypt refuses it.
    assert!(decrypt(&fixture("fixed_key", "encrypt_string")).is_err());
    Ok(())
}

#[laravel::test(app = fixed_app)]
async fn round_trips() -> laravel::Result<()> {
    for value in [php_array(), "secret".into(), Value::Null, (-1).into()] {
        let payload = encrypt(value.clone())?;
        assert_eq!(decrypt(&payload)?, value);
    }
    assert_eq!(decrypt_string(&encrypt_string("plain")?)?, "plain");
    Ok(())
}

#[laravel::test(app = fixed_app)]
async fn rejects_a_tampered_mac() -> laravel::Result<()> {
    use base64::Engine;
    let engine = base64::engine::general_purpose::STANDARD;

    let payload = fixture("fixed_key", "string");
    let mut json: Json = serde_json::from_slice(&engine.decode(&payload)?)?;
    let mac = json["mac"].as_str().expect("the payload has a mac");
    let flipped = if mac.starts_with('0') { "1" } else { "0" };
    json["mac"] = format!("{flipped}{}", &mac[1..]).into();
    let tampered = engine.encode(json.to_string());

    let error = decrypt(&tampered).expect_err("a tampered MAC must not decrypt");
    assert_eq!(
        error.downcast_ref::<DecryptError>(),
        Some(&DecryptError::InvalidMac)
    );
    assert!(decrypt_string(&tampered).is_err());
    Ok(())
}

#[laravel::test(app = shared_app)]
async fn decrypts_values_the_php_app_wrote_under_the_shared_key() -> laravel::Result<()> {
    if decrypt_string(&fixture("shared_app_key", "canary"))
        .ok()
        .as_deref()
        != Some("monica")
    {
        eprintln!("skipped: APP_KEY isn't the shared dev key the fixtures were encrypted with");
        return Ok(());
    }
    let fixtures = fixtures();
    let shared = &fixtures["shared_app_key"];

    assert_eq!(
        decrypt(&fixture("shared_app_key", "string"))?,
        "hunter2 — ünïcödé".into()
    );
    assert_eq!(decrypt(&fixture("shared_app_key", "int"))?, 42.into());
    assert_eq!(decrypt(&fixture("shared_app_key", "array"))?, php_array());
    assert_eq!(
        decrypt_string(&fixture("shared_app_key", "encrypt_string"))?,
        "plain ünï \"string\""
    );
    for name in ["google2fa_secret", "addressbook_password"] {
        let plaintext = shared[name]["plaintext"]
            .as_str()
            .expect("the fixture has its plaintext");
        assert_eq!(
            decrypt(&fixture("shared_app_key", name))?.as_str(),
            Some(plaintext),
            "{name}"
        );
    }
    Ok(())
}
