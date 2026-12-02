//! Values that Monica's PHP app wrote with `encrypt()` and `Crypt::encryptString()`, under
//! `APP_KEY`.
//!
//! The payload, cipher (AES-256-CBC), and MAC (HMAC-SHA256 over the base64 iv and value) are the
//! same in PHP Laravel and in [`laravel::crypt`], so this module encrypts with the application's
//! encrypter. Only the plaintext differs: PHP's `encrypt()` stores the value in PHP's
//! `serialize()` format, where `laravel::crypt::encrypt` writes JSON. [`encrypt`] and [`decrypt`]
//! read and write the PHP format, so both apps read what the other writes.
//!
//! - [`encrypt`] and [`decrypt`] match PHP's `encrypt()` and `decrypt()`, as on
//!   `users.google2fa_secret` and `addressbook_subscriptions.password`.
//! - [`encrypt_string`] and [`decrypt_string`] match `Crypt::encryptString()` and
//!   `Crypt::decryptString()`, which store the string as it is.
//!
//! Like `laravel::crypt`, these use the application's key, so they panic outside the application.

mod php;

pub use php::{Key, UnserializeError, Value};

/// Encrypts a value as PHP's `encrypt()` does: serialized, then encrypted with `APP_KEY`.
///
/// # Errors
///
/// Fails when the application has no valid key, or the operating system can't provide random
/// bytes.
pub fn encrypt(value: impl Into<Value>) -> laravel::Result<String> {
    laravel::crypt::encrypt_string(&value.into().serialize())
}

/// Decrypts a value that PHP's `encrypt()` or [`encrypt`] wrote.
///
/// # Errors
///
/// Fails when the payload can't be decrypted (it is invalid, its MAC doesn't match, or it was
/// encrypted with another key), or when its plaintext isn't a serialized string, int, bool, null
/// or array.
pub fn decrypt(payload: &str) -> laravel::Result<Value> {
    Ok(Value::unserialize(&laravel::crypt::decrypt_string(
        payload,
    )?)?)
}

/// Encrypts a string as `Crypt::encryptString()` does, without serializing it.
///
/// # Errors
///
/// Fails like [`encrypt`].
pub fn encrypt_string(value: &str) -> laravel::Result<String> {
    laravel::crypt::encrypt_string(value)
}

/// Decrypts a string that `Crypt::encryptString()` or [`encrypt_string`] wrote.
///
/// # Errors
///
/// Fails like [`decrypt`], and when the plaintext isn't UTF-8.
pub fn decrypt_string(payload: &str) -> laravel::Result<String> {
    laravel::crypt::decrypt_string(payload)
}

#[cfg(test)]
mod tests;
