use std::sync::Mutex;

use app::{RegisteredSections, SECTIONS, Section};
use laravel::auth::{Auth, Authenticatable, UserProvider};
use laravel::config::Section as ConfigSection;
use laravel::config::mail::MailerConfig;
use laravel::container::{Inject, Registrar};
use laravel::foundation::ApplicationBuilder;
use laravel::hash::PasswordHash;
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
    sections.push(Section {
        name: "test",
        crate_name: "no_config_sections",
        configure: |app| app,
        register: test_section_register,
    });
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

#[derive(Clone)]
struct StubUser;

impl Authenticatable for StubUser {
    type Id = u64;

    fn auth_id(&self) -> u64 {
        1
    }

    fn auth_password(&self) -> Option<&PasswordHash> {
        None
    }

    fn remember_token(&self) -> Option<&str> {
        None
    }
}

struct StubUsers;

impl UserProvider for StubUsers {
    type User = StubUser;

    async fn find(&self, _: &u64) -> laravel::Result<Option<StubUser>> {
        Ok(Some(StubUser))
    }

    async fn find_for_login(&self, _: &str) -> laravel::Result<Option<StubUser>> {
        Ok(None)
    }

    async fn update_password(&self, _: &StubUser, _: &PasswordHash) -> laravel::Result<()> {
        Ok(())
    }

    async fn update_remember_token(&self, _: &StubUser, _: &str) -> laravel::Result<()> {
        Ok(())
    }
}

/// Logs the stub user in, which needs a session guard for `StubUser`.
async fn log_in_stub_user(auth: Auth<StubUser>) -> laravel::Result<&'static str> {
    auth.login(&StubUser).await?;
    Ok("logged in")
}

/// A config section the test section's crate (this test binary, `boot`) defines.
#[derive(Clone, ConfigSection)]
struct TestSectionConfig {
    #[env("MONICA_TEST_SECTION_GREETING", default = "hello")]
    greeting: String,
}

fn configuring_section_configure(app: ApplicationBuilder) -> ApplicationBuilder {
    app.with_auth(|auth, _| {
        auth.session::<StubUsers>();
    })
    .with_config(|config, _| {
        config.mail.add_mailer("test-section", MailerConfig::Log);
        // Discovery already loaded the section's config, so configure can change it.
        let test_config = config.section_mut::<TestSectionConfig>();
        test_config.greeting = format!("{}, configured", test_config.greeting);
    })
}

fn configuring_section_register(app: &mut Registrar, _schedule: &mut ScheduledEntries) {
    app.instance(StubUsers);
    app.routing().web(|route| {
        route.get("/test-section/login", log_in_stub_user);
    });
}

fn create_with_sections(
    crate_name: &'static str,
    configure: monica_core::Configure,
) -> Application {
    let mut sections = SECTIONS.to_vec();
    sections.push(Section {
        name: "test",
        crate_name,
        configure,
        register: configuring_section_register,
    });
    app::configure_with(sections, monica_core::schedule::gate)
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .create()
}

fn create_with_configuring_section() -> Application {
    create_with_sections(env!("CARGO_CRATE_NAME"), configuring_section_configure)
}

fn create_without_configuring_section() -> Application {
    create_with_sections("no_config_sections", |app| app)
}

#[laravel::test(app = create_with_configuring_section)]
async fn a_section_sets_the_guard_mailer_and_config_from_its_own_crate(app: Application) {
    app.get("/test-section/login")
        .await
        .assert_ok()
        .assert_see("logged in");

    assert!(app.config().mail.mailers.contains_key("test-section"));
    assert_eq!(
        app.config().section::<TestSectionConfig>().greeting,
        "hello, configured"
    );
}

#[laravel::test(app = create_without_configuring_section)]
async fn without_configure_or_discovery_there_is_no_guard_mailer_or_config(app: Application) {
    app.get("/test-section/login")
        .await
        .assert_server_error()
        .assert_see("session guard");

    assert!(!app.config().mail.mailers.contains_key("test-section"));
    assert!(app.config().get::<TestSectionConfig>().is_none());
}
