//! Bcrypt rounds, as PHP Monica's `config/hashing.php` sets them.

use laravel::config::hashing::Hashing;
use laravel::config::{self, Env};

/// PHP's `env('BCRYPT_ROUNDS', 10)`.
///
/// laravel-rust defaults to 12 rounds. With 12, the first Rust login would find PHP's cost-10
/// hash out of date and rehash the password, and PHP's `AuthenticateSession` would then sign
/// the user out of the PHP app. A `BCRYPT_ROUNDS` that is set wins, as in PHP.
pub(crate) const PHP_ROUNDS: u32 = 10;

#[config::section]
pub(crate) fn hashing(env: &Env) -> Hashing {
    let mut hashing = Hashing::from_env(env);
    if env.get::<String>("BCRYPT_ROUNDS").is_none() {
        hashing.rounds = PHP_ROUNDS;
    }
    hashing
}
