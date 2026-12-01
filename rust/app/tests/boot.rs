use std::sync::Mutex;

use app::{RegisteredSections, SECTIONS};
use laravel::container::{Inject, Registrar};
use laravel::schedule::Task;
use laravel::testing::prelude::*;
use monica_core::schedule::ScheduledEntries;

fn create() -> Application {
    app::configure()
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .create()
}

#[laravel::test(app = create)]
async fn the_app_boots_with_every_section_registered(app: Application) {
    app.get("/up").await.assert_ok();

    let registered: Inject<RegisteredSections> = app.resolve().await;
    assert_eq!(
        registered.0,
        [
            "core",
            "frontend",
            "auth",
            "api",
            "contacts",
            "activity",
            "reminders",
            "dav",
            "settings"
        ]
    );
}

static GATED: Mutex<Vec<String>> = Mutex::new(Vec::new());

fn recording_gate(_task: &mut Task, entry: &str) {
    GATED.lock().expect("gate lock").push(entry.to_owned());
}

fn test_section_register(_app: &mut Registrar, schedule: &mut ScheduledEntries) {
    schedule.add("test-section:heartbeat", "17 3 * * *", || async { Ok(()) });
}

fn create_with_test_section() -> Application {
    let mut sections = SECTIONS.to_vec();
    sections.push(("test", test_section_register));
    app::configure_with(sections, recording_gate)
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .create()
}

#[laravel::test(app = create_with_test_section)]
async fn a_section_entry_is_scheduled_through_the_gate(app: Application) {
    app.command("schedule:list --json")
        .await
        .assert_successful()
        .assert_output_contains("test-section:heartbeat")
        .assert_output_contains("17 3 * * *");

    assert_eq!(
        *GATED.lock().expect("gate lock"),
        ["test-section:heartbeat"]
    );
}
