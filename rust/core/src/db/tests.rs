//! Tests against the dev MySQL's `monica_test` database (`DB_TEST_*`, defaulting to the orb's
//! 127.0.0.1:3306 `monica`/`monica`). Each test creates its own table and drops it afterwards.

use std::sync::Mutex;

use laravel::db;
use laravel::model::{Column, ModelNotFound, create, model};
use laravel::testing::prelude::*;
use laravel::time::{Dates, Timestamp, ToSpan};

use crate::db::{HasUuid, Prunable, SoftDeletes, prune};
use crate::scoping::AccountScoped;

fn app() -> Application {
    app_with(&[])
}

fn app_with(envs: &[(&str, &str)]) -> Application {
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
        .with_envs(envs.iter().copied())
        .with_config(crate::db::configure_testing)
        .create()
}

#[laravel::test(app = app)]
async fn the_testing_connection_matches_php_s() -> laravel::Result<()> {
    let database = db::query!("SELECT DATABASE()").scalar::<String>().await?;
    assert_eq!(database.as_deref(), Some("monica_test"));

    let sql_mode = db::query!("SELECT @@SESSION.sql_mode")
        .scalar::<String>()
        .await?;
    assert_eq!(sql_mode.as_deref(), Some("NO_ENGINE_SUBSTITUTION"));

    Ok(())
}

#[test]
fn an_empty_table_prefix_is_accepted() {
    let _app = app_with(&[("DB_TEST_PREFIX", "")]);
}

#[test]
#[should_panic(expected = "DB_TEST_PREFIX is `monica_`")]
fn a_table_prefix_stops_the_application() {
    let _app = app_with(&[("DB_TEST_PREFIX", "monica_")]);
}

#[model(table = "core_test_scoped")]
struct Scoped {
    id: i64,
    account_id: i64,
    name: String,
}

impl AccountScoped for Scoped {
    const ACCOUNT_ID: Column<Self, i64> = Scoped::account_id;
}

#[laravel::test(app = app)]
async fn account_scoping_hides_other_accounts_rows() -> laravel::Result<()> {
    db::query!("DROP TABLE IF EXISTS core_test_scoped")
        .statement()
        .await?;
    db::query!(
        "CREATE TABLE core_test_scoped (id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY, account_id BIGINT NOT NULL, name VARCHAR(255) NOT NULL)"
    )
    .statement()
    .await?;

    let mine = create!(Scoped {
        account_id: 7,
        name: "mine"
    })
    .await?;
    let theirs = create!(Scoped {
        account_id: 8,
        name: "theirs"
    })
    .await?;

    let rows = Scoped::query().filter(Scoped::in_account(7)).get().await?;
    assert_eq!(
        rows.iter().map(|row| row.name.as_str()).collect::<Vec<_>>(),
        ["mine"]
    );
    assert!(mine.belongs_to_account(7));
    assert!(!theirs.belongs_to_account(7));

    let error = Scoped::query()
        .filter(Scoped::in_account(7))
        .find_or_fail(theirs.id)
        .await
        .expect_err("another account's row is not found");
    assert!(error.downcast_ref::<ModelNotFound>().is_some(), "{error}");

    db::query!("DROP TABLE core_test_scoped")
        .statement()
        .await?;
    Ok(())
}

#[model(table = "core_test_soft_deletes")]
struct Soft {
    id: i64,
    name: String,
    deleted_at: Option<Timestamp>,
    created_at: Option<Timestamp>,
    updated_at: Option<Timestamp>,
}

impl SoftDeletes for Soft {
    const DELETED_AT: Column<Self, Option<Timestamp>> = Soft::deleted_at;
}

#[laravel::test(app = app)]
async fn soft_deletes_hide_rows_until_restored(app: Application) -> laravel::Result<()> {
    db::query!("DROP TABLE IF EXISTS core_test_soft_deletes")
        .statement()
        .await?;
    db::query!(
        "CREATE TABLE core_test_soft_deletes (id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY, name VARCHAR(255) NOT NULL, deleted_at TIMESTAMP NULL, created_at TIMESTAMP NULL, updated_at TIMESTAMP NULL)"
    )
    .statement()
    .await?;
    app.freeze_second();
    let created = laravel::now().timestamp();

    let mut gone = create!(Soft { name: "gone" }).await?;
    create!(Soft { name: "kept" }).await?;

    app.travel(1.hour());
    gone.soft_delete().await?;
    assert!(gone.is_trashed());

    let row = Soft::find_or_fail(gone.id).await?;
    assert_eq!(row.deleted_at, Some(laravel::now().timestamp()));
    assert_eq!(row.updated_at, Some(laravel::now().timestamp()));
    assert_eq!(row.created_at, Some(created));

    let names = |rows: Vec<Soft>| rows.into_iter().map(|row| row.name).collect::<Vec<_>>();
    assert_eq!(
        names(Soft::query().filter(Soft::not_trashed()).get().await?),
        ["kept"]
    );
    assert_eq!(
        names(Soft::query().filter(Soft::only_trashed()).get().await?),
        ["gone"]
    );

    gone.restore().await?;
    assert!(!gone.is_trashed());
    assert_eq!(Soft::query().filter(Soft::not_trashed()).count().await?, 2);

    gone.delete().await?;
    assert_eq!(Soft::query().count().await?, 1);

    db::query!("DROP TABLE core_test_soft_deletes")
        .statement()
        .await?;
    Ok(())
}

static PRUNING: Mutex<Vec<String>> = Mutex::new(Vec::new());

#[model(table = "core_test_prunable")]
struct Pruned {
    id: i64,
    name: String,
    deleted_at: Option<Timestamp>,
}

impl Prunable for Pruned {
    fn prunable() -> db::Builder<Self> {
        Pruned::query().filter(Pruned::deleted_at.le(laravel::now().minus(1.week()).timestamp()))
    }

    async fn pruning(&self) -> laravel::Result<()> {
        PRUNING
            .lock()
            .expect("pruning lock")
            .push(self.name.clone());
        Ok(())
    }
}

#[laravel::test(app = app)]
async fn prune_deletes_rows_trashed_over_a_week_ago(app: Application) -> laravel::Result<()> {
    db::query!("DROP TABLE IF EXISTS core_test_prunable")
        .statement()
        .await?;
    db::query!(
        "CREATE TABLE core_test_prunable (id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY, name VARCHAR(255) NOT NULL, deleted_at TIMESTAMP NULL)"
    )
    .statement()
    .await?;
    app.freeze_second();
    let now = laravel::now();

    create!(Pruned {
        name: "eight days",
        deleted_at: now.minus(8.days())
    })
    .await?;
    create!(Pruned {
        name: "exactly a week",
        deleted_at: now.minus(1.week())
    })
    .await?;
    create!(Pruned {
        name: "six days",
        deleted_at: now.minus(6.days())
    })
    .await?;
    create!(Pruned { name: "live" }).await?;

    assert_eq!(prune::<Pruned>().await?, 2);

    let mut pruned = PRUNING.lock().expect("pruning lock").clone();
    pruned.sort();
    assert_eq!(pruned, ["eight days", "exactly a week"]);
    let mut left: Vec<_> = Pruned::all()
        .await?
        .into_iter()
        .map(|row| row.name)
        .collect();
    left.sort();
    assert_eq!(left, ["live", "six days"]);

    db::query!("DROP TABLE core_test_prunable")
        .statement()
        .await?;
    Ok(())
}

#[model(table = "core_test_uuids")]
struct WithUuid {
    id: i64,
    uuid: Option<String>,
    updated_at: Option<Timestamp>,
}

impl HasUuid for WithUuid {
    const UUID: Column<Self, Option<String>> = WithUuid::uuid;
}

#[laravel::test(app = app)]
async fn an_empty_uuid_is_generated_and_saved_on_first_read(
    app: Application,
) -> laravel::Result<()> {
    db::query!("DROP TABLE IF EXISTS core_test_uuids")
        .statement()
        .await?;
    db::query!(
        "CREATE TABLE core_test_uuids (id BIGINT UNSIGNED AUTO_INCREMENT PRIMARY KEY, uuid CHAR(36) NULL, updated_at TIMESTAMP NULL)"
    )
    .statement()
    .await?;
    app.freeze_second();
    let created = laravel::now().timestamp();

    let mut null = create!(WithUuid {}).await?;
    let mut empty = create!(WithUuid { uuid: "" }).await?;
    let mut set = create!(WithUuid {
        uuid: "11111111-2222-4333-8444-555555555555"
    })
    .await?;
    app.travel(1.hour());

    let uuid = null.ensure_uuid().await?;
    assert_eq!(uuid.len(), 36);
    assert_eq!(uuid.chars().nth(14), Some('4'), "a version 4 uuid: {uuid}");
    assert_eq!(null.uuid.as_deref(), Some(uuid.as_str()));
    let row = WithUuid::find_or_fail(null.id).await?;
    assert_eq!(row.uuid.as_deref(), Some(uuid.as_str()));
    assert_eq!(
        row.updated_at,
        Some(created),
        "the uuid write keeps updated_at"
    );

    assert_eq!(
        null.ensure_uuid().await?,
        uuid,
        "the second read keeps the saved uuid"
    );

    let other = empty.ensure_uuid().await?;
    assert_eq!(other.len(), 36, "an empty uuid is replaced: {other:?}");
    assert_ne!(other, uuid);
    assert_eq!(WithUuid::find_or_fail(empty.id).await?.uuid, Some(other));

    assert_eq!(
        set.ensure_uuid().await?,
        "11111111-2222-4333-8444-555555555555"
    );

    db::query!("DROP TABLE core_test_uuids").statement().await?;
    Ok(())
}
