//! Tests against the `crons` table of the dev MySQL's `monica_test` (loaded from
//! `scripts/legacy/reference.sql`). Each test uses its own command names and deletes its rows.

use std::sync::atomic::{AtomicUsize, Ordering};

use laravel::db;
use laravel::testing::prelude::*;
use laravel::time::Timestamp;
use laravel::time::civil::DateTime;
use laravel::time::tz::TimeZone;

use super::{CronEvent, Frequency, gate};

fn builder() -> laravel::foundation::ApplicationBuilder {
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
    builder.with_config(crate::db::configure_testing)
}

fn app() -> Application {
    builder().create()
}

/// A UTC time written as MySQL prints it, such as `2019-05-01 07:00:00`.
fn at(time: &str) -> Timestamp {
    time.parse::<DateTime>()
        .and_then(|time| time.to_zoned_datetime(TimeZone::UTC))
        .unwrap_or_else(|error| panic!("{time}: {error}"))
        .timestamp()
}

async fn delete(command: &str) -> laravel::Result<()> {
    db::query!("DELETE FROM crons WHERE command = {command}")
        .delete()
        .await?;
    Ok(())
}

/// PHP's `factory(Cron::class)->create()`: a row whose `last_run` is now.
async fn create(command: &str, last_run: &str) -> laravel::Result<()> {
    delete(command).await?;
    db::query!("INSERT INTO crons (command, last_run) VALUES ({command}, {last_run})")
        .insert()
        .await?;
    Ok(())
}

async fn stored(command: &str) -> laravel::Result<String> {
    Ok(
        db::query!("SELECT CAST(last_run AS CHAR) FROM crons WHERE command = {command}")
            .scalar::<String>()
            .await?
            .expect("the crons row exists"),
    )
}

// tests/Commands/Scheduling/CronEventTest.php

#[laravel::test(app = app)]
async fn it_gets_the_right_command() -> laravel::Result<()> {
    create("probe:right_command", "2019-05-01 07:00:00").await?;
    let id = db::query!("SELECT id FROM crons WHERE command = 'probe:right_command'")
        .scalar::<i64>()
        .await?;

    let event = CronEvent::command("probe:right_command").await?;

    assert_eq!(Some(event.cron().id), id);
    delete("probe:right_command").await
}

#[laravel::test(app = app)]
async fn now_not_due(app: Application) -> laravel::Result<()> {
    app.travel_to(at("2019-05-01 07:00:00"));
    create("probe:now_not_due", "2019-05-01 07:00:00").await?;

    let mut event = CronEvent::command("probe:now_not_due").await?;

    assert!(!event.is_due(laravel::now().timestamp()).await?);
    delete("probe:now_not_due").await
}

#[laravel::test(app = app)]
async fn next_minute_is_due() -> laravel::Result<()> {
    create("probe:next_minute", "2019-05-01 07:00:00").await?;
    let mut event = CronEvent::command("probe:next_minute").await?;

    assert!(!event.is_due(at("2019-05-01 07:00:00")).await?);
    assert!(event.is_due(at("2019-05-01 07:01:00")).await?);
    assert_eq!(stored("probe:next_minute").await?, "2019-05-01 07:01:00");
    delete("probe:next_minute").await
}

#[laravel::test(app = app)]
async fn hourly_cron() -> laravel::Result<()> {
    create("probe:hourly", "2019-05-01 07:00:00").await?;
    let mut event = CronEvent::command("probe:hourly").await?.hourly();

    assert!(!event.is_due(at("2019-05-01 07:00:00")).await?);
    assert!(event.is_due(at("2019-05-01 08:22:00")).await?);
    assert_eq!(stored("probe:hourly").await?, "2019-05-01 08:22:00");
    assert!(!event.is_due(at("2019-05-01 08:59:00")).await?);
    assert!(event.is_due(at("2019-05-01 09:01:00")).await?);
    assert_eq!(stored("probe:hourly").await?, "2019-05-01 09:01:00");
    delete("probe:hourly").await
}

#[laravel::test(app = app)]
async fn daily_cron() -> laravel::Result<()> {
    create("probe:daily", "2019-05-01 07:00:00").await?;
    let mut event = CronEvent::command("probe:daily").await?.daily();

    assert!(event.is_due(at("2019-05-02 08:10:00")).await?);
    assert_eq!(stored("probe:daily").await?, "2019-05-02 08:10:00");
    assert!(!event.is_due(at("2019-05-02 10:00:00")).await?);
    assert!(event.is_due(at("2019-05-03 00:00:00")).await?);
    assert_eq!(stored("probe:daily").await?, "2019-05-03 00:00:00");
    delete("probe:daily").await
}

// The table PHP's CronEvent gave on the #13 baseline with Carbon::setTestNow
// (.amp/in/orb-backup/cron_table.php): frequency, last_run (None for no row), now, then isDue
// and the stored last_run.
#[rustfmt::skip]
const PHP_TABLE: &[(&str, Option<&str>, &str, bool, &str)] = &[
    ("minute", Some("2019-05-01 07:00:00"), "2019-05-01 07:00:59", false, "2019-05-01 07:00:00"),
    ("minute", Some("2019-05-01 07:00:30"), "2019-05-01 07:01:00", true, "2019-05-01 07:01:00"),
    ("minute", Some("2019-05-01 07:00:00"), "2019-05-01 07:01:00.5", true, "2019-05-01 07:01:00"),
    ("hourly", Some("2019-05-01 07:00:00"), "2019-05-01 07:59:59", false, "2019-05-01 07:00:00"),
    ("hourly", Some("2019-05-01 07:59:59"), "2019-05-01 08:00:00", true, "2019-05-01 08:00:00"),
    ("hourly", Some("2019-05-01 08:22:00"), "2019-05-01 08:59:00", false, "2019-05-01 08:22:00"),
    ("hourly", Some("2019-05-01 08:22:00"), "2019-05-01 09:01:00", true, "2019-05-01 09:01:00"),
    ("hourly", Some("2019-05-31 23:30:00"), "2019-06-01 00:00:00", true, "2019-06-01 00:00:00"),
    ("daily", Some("2019-05-01 23:59:59"), "2019-05-02 00:00:00", true, "2019-05-02 00:00:00"),
    ("daily", Some("2019-05-02 08:10:00"), "2019-05-02 23:59:59", false, "2019-05-02 08:10:00"),
    ("daily", Some("2019-04-30 12:00:00"), "2019-05-01 00:00:00", true, "2019-05-01 00:00:00"),
    ("daily", Some("2019-12-31 10:00:00"), "2020-01-01 00:00:00", true, "2020-01-01 00:00:00"),
    ("daily", Some("2020-02-28 10:00:00"), "2020-02-29 00:00:00", true, "2020-02-29 00:00:00"),
    ("weekly", Some("2019-05-03 10:00:00"), "2019-05-06 23:59:59", false, "2019-05-03 10:00:00"),
    ("weekly", Some("2019-05-03 10:00:00"), "2019-05-07 00:00:00", true, "2019-05-07 00:00:00"),
    ("weekly", Some("2019-05-06 10:00:00"), "2019-05-07 00:00:00", true, "2019-05-07 00:00:00"),
    ("weekly", Some("2019-03-01 10:00:00"), "2019-03-06 23:59:59", false, "2019-03-01 10:00:00"),
    ("weekly", Some("2019-03-01 10:00:00"), "2019-03-07 00:00:00", true, "2019-03-07 00:00:00"),
    ("weekly", Some("2020-03-06 10:00:00"), "2020-03-06 23:59:59", false, "2020-03-06 10:00:00"),
    ("weekly", Some("2020-03-06 10:00:00"), "2020-03-07 00:00:00", true, "2020-03-07 00:00:00"),
    ("weekly", Some("2019-01-03 10:00:00"), "2019-01-07 00:00:00", true, "2019-01-07 00:00:00"),
    ("weekly", Some("2019-01-03 10:00:00"), "2019-01-06 23:59:59", false, "2019-01-03 10:00:00"),
    ("weekly", Some("2019-05-07 10:00:00"), "2019-05-13 23:59:59", false, "2019-05-07 10:00:00"),
    ("weekly", Some("2019-05-07 10:00:00"), "2019-05-14 00:00:00", true, "2019-05-14 00:00:00"),
    ("weekly", Some("2019-05-13 10:00:00"), "2019-05-14 00:00:00", true, "2019-05-14 00:00:00"),
    ("weekly", Some("2019-05-31 10:00:00"), "2019-06-03 23:59:59", false, "2019-05-31 10:00:00"),
    ("weekly", Some("2019-05-31 10:00:00"), "2019-06-04 00:00:00", true, "2019-06-04 00:00:00"),
    ("weekly", Some("2020-02-29 10:00:00"), "2020-03-06 00:00:00", true, "2020-03-06 00:00:00"),
    ("weekly", Some("2020-02-29 10:00:00"), "2020-03-05 23:59:59", false, "2020-02-29 10:00:00"),
    ("hourly", None, "2019-05-01 07:00:00", true, "2019-05-01 07:00:00"),
    ("weekly", Some("0000-00-00 00:00:00"), "2019-05-01 07:00:00", true, "2019-05-01 07:00:00"),
];

#[laravel::test(app = app)]
async fn is_due_matches_php_s_cron_event() -> laravel::Result<()> {
    let command = "probe:php_table";
    for &(frequency, last_run, now, due, last_run_after) in PHP_TABLE {
        delete(command).await?;
        if let Some(last_run) = last_run {
            create(command, last_run).await?;
        }
        let frequency = match frequency {
            "minute" => Frequency::EveryMinute,
            "hourly" => Frequency::Hourly,
            "daily" => Frequency::Daily,
            _ => Frequency::Weekly,
        };

        let mut event = CronEvent::command(command).await?.frequency(frequency);

        let case = format!("{frequency:?} from {last_run:?} at {now}");
        assert_eq!(event.is_due(at(now)).await?, due, "{case}");
        assert_eq!(stored(command).await?, last_run_after, "{case}");
    }
    delete(command).await
}

#[test]
fn frequencies_follow_the_php_kernel() {
    for command in ["send:reminders", "send:stay_in_touch", "monica:davclients"] {
        assert_eq!(Frequency::of(command), Frequency::Hourly, "{command}");
    }
    for command in [
        "queue:prune-batches",
        "monica:calculatestatistics",
        "monica:ping",
        "monica:clean",
        "cloudflare:reload",
        "model:prune",
    ] {
        assert_eq!(Frequency::of(command), Frequency::Daily, "{command}");
    }
    assert_eq!(Frequency::of("monica:updategravatars"), Frequency::Weekly);
    assert_eq!(Frequency::of("send:reminder"), Frequency::EveryMinute);
}

#[laravel::test(app = app)]
async fn only_one_of_two_schedulers_runs_a_due_command() -> laravel::Result<()> {
    create("probe:race", "2019-05-01 07:00:00").await?;
    let mut first = CronEvent::command("probe:race").await?.hourly();
    let mut second = CronEvent::command("probe:race").await?.hourly();

    assert!(first.is_due(at("2019-05-01 08:00:00")).await?);
    assert!(!second.is_due(at("2019-05-01 08:00:01")).await?);
    assert_eq!(stored("probe:race").await?, "2019-05-01 08:00:00");
    delete("probe:race").await
}

static GATED_RUNS: AtomicUsize = AtomicUsize::new(0);

fn gated_app() -> Application {
    builder()
        .with_schedule(|schedule, _| {
            let task = schedule
                .call(|| async {
                    GATED_RUNS.fetch_add(1, Ordering::SeqCst);
                })
                .name("probe:gate")
                .cron("* * * * *");
            gate(task, "probe:gate");
        })
        .create()
}

#[laravel::test(app = gated_app)]
async fn the_gate_runs_an_entry_once_per_period(app: Application) -> laravel::Result<()> {
    delete("probe:gate").await?;

    app.travel_to(at("2019-05-01 07:00:10"));
    app.command("schedule:run").await.assert_successful();
    assert_eq!(GATED_RUNS.load(Ordering::SeqCst), 1);
    assert_eq!(stored("probe:gate").await?, "2019-05-01 07:00:10");

    app.travel_to(at("2019-05-01 07:00:50"));
    app.command("schedule:run").await.assert_successful();
    assert_eq!(GATED_RUNS.load(Ordering::SeqCst), 1);

    app.travel_to(at("2019-05-01 07:01:00"));
    app.command("schedule:run").await.assert_successful();
    assert_eq!(GATED_RUNS.load(Ordering::SeqCst), 2);
    assert_eq!(stored("probe:gate").await?, "2019-05-01 07:01:00");

    delete("probe:gate").await
}
