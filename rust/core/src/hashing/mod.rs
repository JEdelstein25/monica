//! Hashed ids: PHP's `App\Services\Instance\IdHasher`, which turns a row id into the `h:…` string
//! that Monica's URLs and API responses carry, and back.
//!
//! [`IdHasher`] encodes with a port of `hashids/hashids` 4.1.0 ([`Hashids`]) and the same
//! `HASH_SALT` and `HASH_LENGTH` as PHP's `config/hashids.php`, so both apps produce and accept
//! the same strings. `fixtures/id_hasher.json` holds 1,000 ids that the PHP app encoded, which
//! the tests decode and re-encode.

mod hashids;
#[cfg(test)]
mod tests;

pub use self::hashids::Hashids;

use laravel::config::Section;
use laravel::errors::Status;

/// PHP's `config('hashids.connections.main')`, from the same variables and defaults.
#[derive(Clone, Debug, Section)]
pub struct HashidsConfig {
    /// The salt that shuffles the alphabet. Changing it changes every hashed id.
    #[env("HASH_SALT", default = "your-salt-string")]
    pub salt: String,

    /// The minimum length of a hash, without the prefix.
    #[env("HASH_LENGTH", default = 18)]
    pub length: usize,
}

/// Why [`IdHasher::decode_id`] found no id.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error, Status)]
pub enum DecodeIdError {
    /// PHP's `WrongIdException`: the string isn't a hashed id. PHP's handler doesn't report it
    /// and, since it isn't an HTTP exception, renders it as a `500`.
    #[error("`{0}` isn't a hashed id")]
    #[status(500)]
    WrongId(String),

    /// A valid hash of an id too large for any row (past `u64::MAX`, or `i64::MAX` for a
    /// lookup). PHP decodes it into a numeric string, and its `firstOrFail` then answers `404`.
    #[error("no row has the id `{0}`")]
    #[status(404)]
    NoSuchId(u128),
}

/// PHP's `IdHasher`: `h:` followed by the id's hashids encoding.
#[derive(Clone, Debug)]
pub struct IdHasher {
    hashids: Hashids,
}

impl IdHasher {
    /// PHP's `config('hashids.default_prefix')`.
    pub const PREFIX: &str = "h:";

    /// An `IdHasher` with this salt and minimum hash length.
    pub fn new(salt: &str, length: usize) -> Self {
        Self {
            hashids: Hashids::new(salt, length),
        }
    }

    /// The `IdHasher` for the application's [`HashidsConfig`], as `app(IdHasher::class)`.
    ///
    /// # Panics
    ///
    /// Panics outside an application, or when the config doesn't have the core section's
    /// [`HashidsConfig`], which the application discovers from `monica_core`.
    pub fn from_config() -> Self {
        let config = laravel::config();
        let hashids = config.section::<HashidsConfig>();
        Self::new(&hashids.salt, hashids.length)
    }

    /// PHP's `encodeId($id)`.
    pub fn encode_id(&self, id: u64) -> String {
        format!("{}{}", Self::PREFIX, self.hashids.encode(&[u128::from(id)]))
    }

    /// PHP's `decodeId($hash)`: the first number of the hash after the `h:` prefix.
    ///
    /// PHP's decoder trims whitespace around the hash after the prefix, so `"h: abc "` decodes
    /// like `"h:abc"`, and so does this one.
    ///
    /// # Errors
    ///
    /// [`DecodeIdError::WrongId`] when `hash` lacks the prefix or isn't a hash of this salt and
    /// length, and [`DecodeIdError::NoSuchId`] when it is a hash, of an id past `u64::MAX`.
    pub fn decode_id(&self, hash: &str) -> Result<u64, DecodeIdError> {
        let id = hash
            .strip_prefix(Self::PREFIX)
            .and_then(|rest| self.hashids.decode(rest).first().copied())
            .ok_or_else(|| DecodeIdError::WrongId(hash.to_owned()))?;
        u64::try_from(id).map_err(|_| DecodeIdError::NoSuchId(id))
    }
}
