//! Monica's database plumbing on top of `laravel::model`.
//!
//! - [`configure`] and [`configure_testing`] build the MySQL connection from the same `DB_*` and
//!   `DB_TEST_*` variables as `config/database.php`. `DB_PREFIX` must be empty: see
//!   [`configure`].
//! - [`SoftDeletes`]: `deleted_at`, PHP's `SoftDeletes` (Contact only).
//! - [`Prunable`] and [`prune`]: PHP's `Prunable` and `model:prune`.
//! - [`HasUuid`]: PHP's `HasUuid`, which writes a uuid the first time an empty one is read.
//! - [`scoping`](crate::scoping): the `account_id` filter.
//!
//! # Eager loads (PHP's `$with`)
//!
//! `#[model]` has no default eager loads, so a model whose PHP class sets `$with` defines a
//! builder scope named `with_defaults` that adds them, and every query that PHP would eager-load
//! chains it:
//!
//! ```ignore
//! impl Contact {
//!     /// PHP's `$with`: account, avatarPhoto, gender.
//!     pub fn with_defaults(query: Builder<Self>) -> Builder<Self> {
//!         query.with(Contact::account).with(Contact::avatar_photo).with(Contact::gender)
//!     }
//! }
//!
//! Contact::query().scope(Contact::with_defaults).filter(Contact::in_account(account_id));
//! ```
//!
//! # Global scopes
//!
//! `#[model]` has no global scopes either, so neither the account filter nor the `deleted_at`
//! filter applies by itself. Every query on a soft-deleting model adds
//! [`SoftDeletes::not_trashed`], and every query on account data adds
//! [`AccountScoped::in_account`](crate::scoping::AccountScoped::in_account).

mod prune;
mod soft_deletes;
#[cfg(test)]
mod tests;
mod uuid;

pub use self::prune::{Prunable, prune};
pub use self::soft_deletes::SoftDeletes;
pub use self::uuid::HasUuid;

use laravel::config::database::{ConnectionConfig, Database};
use laravel::config::{Config, Env};
use laravel::db::sqlx::mysql::MySqlConnectOptions;

/// Use the `mysql` connection from `DB_HOST`, `DB_PORT`, `DB_DATABASE`, `DB_USERNAME`,
/// `DB_PASSWORD` and `DB_UNIX_SOCKET` as the default connection, as `config/database.php` does.
///
/// Call it from the application's `with_config`:
///
/// ```ignore
/// Application::configure().with_config(monica_core::db::configure)
/// ```
///
/// # Panics
///
/// Panics, so the application refuses to start, when `DB_PREFIX` is set to anything but an empty
/// string: `#[model(table = "..")]` is a compile-time string, so a prefix can't be added at run
/// time, and running without it would read and write the wrong tables.
pub fn configure(config: &mut Config, env: &Env) {
    set_connection(config, env, "mysql", "DB");
}

/// Use the `testing` connection from `DB_TEST_HOST`, `DB_TEST_PORT`, `DB_TEST_DATABASE`,
/// `DB_TEST_USERNAME`, `DB_TEST_PASSWORD` and `DB_TEST_UNIX_SOCKET` as the default connection,
/// as `phpunit.xml` does with `DB_CONNECTION=testing`. `DB_TEST_PREFIX` must be empty.
///
/// # Panics
///
/// Panics when `DB_TEST_PREFIX` is set, as [`configure`] does for `DB_PREFIX`.
pub fn configure_testing(config: &mut Config, env: &Env) {
    set_connection(config, env, "testing", "DB_TEST");
}

fn set_connection(config: &mut Config, env: &Env, name: &str, var: &str) {
    let prefix: String = env.get(&format!("{var}_PREFIX")).unwrap_or_default();
    assert!(
        prefix.is_empty(),
        "{var}_PREFIX is `{prefix}`, but Monica on Laravel Rust doesn't support a table prefix: \
         rename the tables or unset {var}_PREFIX"
    );

    let mut options = MySqlConnectOptions::new()
        .host(
            &env.get::<String>(&format!("{var}_HOST"))
                .unwrap_or_else(|| "127.0.0.1".into()),
        )
        .port(env.get(&format!("{var}_PORT")).unwrap_or(3306))
        .database(
            &env.get::<String>(&format!("{var}_DATABASE"))
                .unwrap_or_else(|| "forge".into()),
        )
        .username(
            &env.get::<String>(&format!("{var}_USERNAME"))
                .unwrap_or_else(|| "forge".into()),
        )
        .password(
            &env.get::<String>(&format!("{var}_PASSWORD"))
                .unwrap_or_default(),
        )
        .charset("utf8mb4")
        .collation("utf8mb4_unicode_ci");
    if let Some(socket) = env
        .get::<String>(&format!("{var}_UNIX_SOCKET"))
        .filter(|socket| !socket.is_empty())
    {
        options = options.socket(socket);
    }

    // PHP connects with `'strict' => false`, which sets this session `sql_mode`, so values that
    // MySQL's strict mode would reject (such as an over-long string) behave the same in both apps.
    // Monica's `timestamp` columns keep whole seconds, as PHP writes them; truncating to seconds
    // keeps MySQL from rounding a time forward.
    let connection = ConnectionConfig::mysql(options)
        .initialize("SET SESSION sql_mode='NO_ENGINE_SUBSTITUTION'")
        .time_precision(0);

    let mut database = Database {
        default: name.to_owned(),
        ..Database::default()
    };
    database.add_connection(name, connection);
    config.set(database);
}
