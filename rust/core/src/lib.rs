//! Shared code for every Monica section, and the `core` section itself.
//!
//! - [`audit`]: writing audit rows (PHP's `LogAccountAudit`) and the lines the logs page shows
//!   (`AuditLogHelper`).
//! - [`binding`]: route binding for account data, PHP's `ModelBinding*` bases.
//! - [`crypt`]: `encrypt()`/`decrypt()` and `Crypt::encryptString()` values that PHP and Rust
//!   both read, under `APP_KEY`.
//! - [`db`]: the MySQL connection from Monica's `DB_*` variables, soft deletes, pruning, lazily
//!   written uuids, and the conventions for eager loads.
//! - [`hashing`]: PHP's `IdHasher`, the `h:…` ids in URLs and API responses.
//! - [`helpers`]: ports of PHP's `app/Helpers` (dates, timezones, collation, locale).
//! - [`mail`]: the SMTP mail transport.
//! - [`models`]: the ported `app/Models`, with their relations, scopes and accessors.
//! - [`scoping`]: the `account_id` filter for account-owned models.
//! - [`schedule`]: scheduled entries and the gate they pass through.

pub mod audit;
pub mod binding;
pub mod crypt;
pub mod db;
pub mod hashing;
pub mod helpers;
pub mod mail;
pub mod models;
pub mod schedule;
pub mod schema;
pub mod scoping;

use laravel::container::Registrar;
use laravel::foundation::ApplicationBuilder;

use crate::schedule::ScheduledEntries;

/// The signature of every section's `register` function, which `rust/app` calls at startup.
pub type Register = fn(&mut Registrar, &mut ScheduledEntries);

/// The signature of every section's `configure` function, which `rust/app` calls while it builds
/// the application, for config that only the builder accepts, such as `with_auth` and
/// `with_config`.
pub type Configure = fn(ApplicationBuilder) -> ApplicationBuilder;

/// Add the core section's routes, services, console commands, and scheduled entries.
pub fn register(_app: &mut Registrar, _schedule: &mut ScheduledEntries) {}

/// Set the core section's application-wide builder config, and return the builder: the MySQL
/// connection from `DB_*` ([`db::configure`]), then the `smtp` mailer ([`mail::configure`]).
pub fn configure(app: ApplicationBuilder) -> ApplicationBuilder {
    mail::configure(app.with_config(db::configure))
}
