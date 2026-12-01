//! Creates Monica's database from the PHP app's 276 migrations, as dumped by
//! `rust/database/dump.sh`, and records them as run so `php artisan migrate` never runs them
//! again on a database the Rust app created.

use laravel::Result;
use laravel::db::AnyConnection;
use laravel::db::sqlx::AssertSqlSafe;
use laravel::str::Uuid;
use laravel::time::Timestamp;

/// Every table, index and foreign key the PHP migrations create (`mysqldump --no-data`).
pub const SCHEMA: &str = include_str!("../../database/schema.sql");

/// The rows the PHP data migrations insert, with `@now`, `@instance_uuid` and `@app_version` in
/// place of the values PHP takes from the clock and from `Str::uuid()`.
pub const SEED: &str = include_str!("../../database/seed.sql");

/// The `migrations` table's rows: every PHP migration, in batch 1.
pub const MIGRATIONS: &str = include_str!("../../database/migrations.sql");

/// The values the PHP migrations compute when they run instead of reading from source.
#[derive(Clone, Debug)]
pub struct Seed<'a> {
    /// The `created_at` and `updated_at` of every seeded row (PHP's `now()`, in UTC).
    pub now: Timestamp,
    /// `instances.uuid` (PHP's `Str::uuid()`).
    pub instance_uuid: Uuid,
    /// `instances.current_version` and `latest_version` (PHP's `config('monica.app_version')`).
    pub app_version: &'a str,
}

impl<'a> Seed<'a> {
    /// The current time and a new random UUID, as a PHP migration run would use.
    #[must_use]
    pub fn current(app_version: &'a str) -> Self {
        Self {
            now: Timestamp::now(),
            instance_uuid: laravel::str::uuid(),
            app_version,
        }
    }
}

/// Create the schema in the connection's database, insert the seed rows, and fill the
/// `migrations` table as `php artisan migrate` does. Returns `false` without changing anything
/// when the database already has a `migrations` table, which means PHP or an earlier load
/// created it.
///
/// # Errors
///
/// Returns an error when a statement fails, such as when a table already exists.
pub async fn load(connection: &AnyConnection, seed: &Seed<'_>) -> Result<bool> {
    if connection.schema().has_table("migrations").await? {
        return Ok(false);
    }
    let sql = format!(
        "SET time_zone = '+00:00', @now = '{}', @instance_uuid = '{}', @app_version = {};\n{SCHEMA}\n\
         SET FOREIGN_KEY_CHECKS = 0;\n{SEED}\n{MIGRATIONS}\nSET FOREIGN_KEY_CHECKS = 1;",
        seed.now.strftime("%Y-%m-%d %H:%M:%S"),
        seed.instance_uuid,
        quote(seed.app_version),
    );
    connection.query(AssertSqlSafe(sql)).unprepared().await?;
    Ok(true)
}

/// A MySQL string literal holding `value`.
fn quote(value: &str) -> String {
    format!("'{}'", value.replace('\\', "\\\\").replace('\'', "\\'"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use laravel::config::database::{ConnectionConfig, Database};
    use laravel::db::DatabaseManager;

    /// `migrations.sql` must list exactly the PHP migrations in `database/migrations`, in the
    /// order Laravel runs them, or PHP would see one as pending.
    #[test]
    fn migrations_match_the_php_migrations() {
        let directory = concat!(env!("CARGO_MANIFEST_DIR"), "/../../database/migrations");
        let mut files: Vec<String> = std::fs::read_dir(directory)
            .expect("database/migrations exists")
            .filter_map(|entry| {
                let name = entry.ok()?.file_name().into_string().ok()?;
                name.strip_suffix(".php").map(str::to_owned)
            })
            .collect();
        files.sort();
        let recorded: Vec<String> = MIGRATIONS
            .lines()
            .enumerate()
            .map(|(index, line)| {
                let prefix = format!("INSERT INTO `migrations` VALUES ({},'", index + 1);
                let rest = line.strip_prefix(&prefix).expect("ids run from 1 in order");
                let name = rest
                    .strip_suffix("',1);")
                    .expect("every migration is in batch 1");
                name.to_owned()
            })
            .collect();
        assert_eq!(recorded.len(), 276);
        assert_eq!(recorded, files);
    }

    #[test]
    fn quote_escapes_quotes_and_backslashes() {
        assert_eq!(quote(r"2.17.0'\x"), r"'2.17.0\'\\x'");
    }

    /// Loads into the empty database at `MONICA_SCHEMA_TEST_URL`, such as
    /// `mysql://monica:monica@127.0.0.1/scratch`, then checks a second load does nothing.
    /// Without the variable it returns at once. `rust/database/check.sh` sets it and compares
    /// the result with a PHP-migrated database.
    #[laravel::test]
    async fn loads_into_an_empty_database() -> Result<()> {
        let Ok(url) = std::env::var("MONICA_SCHEMA_TEST_URL") else {
            return Ok(());
        };
        let manager = DatabaseManager::new(&Database::default(), ".");
        let connection = manager.connect(ConnectionConfig::new(url))?;
        let seed = Seed {
            now: "2026-01-01T00:00:00Z".parse().expect("a valid timestamp"),
            instance_uuid: "00000000-0000-4000-8000-000000000056"
                .parse()
                .expect("a valid UUID"),
            app_version: "",
        };
        assert!(load(&connection, &seed).await?);
        assert!(!load(&connection, &seed).await?);
        let migrations: Option<i64> = connection
            .query("SELECT COUNT(*) FROM migrations WHERE batch = 1")
            .scalar()
            .await?;
        assert_eq!(migrations, Some(276));
        Ok(())
    }
}
