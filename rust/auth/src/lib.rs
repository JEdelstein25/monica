//! The `auth` section of Monica. See `rust/AGENTS.md` for what goes here.
//!
//! Passwords use laravel-rust's bcrypt hasher (`laravel::hash`), which verifies PHP's `$2y$`
//! hashes and writes `$2y$`. [`config::hashing`] sets its rounds to PHP's 10, so the two apps
//! never rehash each other's hashes. `users.google2fa_secret` goes through
//! `monica_core::models::User`, which reads and writes PHP's `encrypt()` format under `APP_KEY`.

mod config;

use laravel::container::Registrar;
use laravel::foundation::ApplicationBuilder;
use monica_core::schedule::ScheduledEntries;

/// Add this section's routes, services, console commands, and scheduled entries.
///
/// `rust/app` calls this once at startup, in the order listed in `app::SECTIONS`.
pub fn register(_app: &mut Registrar, _schedule: &mut ScheduledEntries) {}

/// Set this section's application-wide builder config, such as the session guard (`with_auth`)
/// or a mailer (`with_config`), and return the builder.
///
/// `rust/app` calls this once while it builds the application, before any section's `register`,
/// in the order listed in `app::SECTIONS`.
pub fn configure(app: ApplicationBuilder) -> ApplicationBuilder {
    app
}

#[cfg(test)]
mod tests;
