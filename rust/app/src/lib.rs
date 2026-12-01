//! Monica's Laravel Rust application: boots the framework and calls every section's `register`.
//!
//! Only section #1 (platform) edits this crate. Sections add their code to their own crate's
//! `register` function instead.

use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::schedule::Task;
use monica_core::Register;
use monica_core::schedule::ScheduledEntries;

/// Every section's `register` function, in the order the application calls them.
pub const SECTIONS: [(&str, Register); 9] = [
    ("core", monica_core::register),
    ("frontend", monica_frontend::register),
    ("auth", monica_auth::register),
    ("api", monica_api::register),
    ("contacts", monica_contacts::register),
    ("activity", monica_activity::register),
    ("reminders", monica_reminders::register),
    ("dav", monica_dav::register),
    ("settings", monica_settings::register),
];

/// The hook that wraps every scheduled entry, such as [`monica_core::schedule::gate`].
pub type Gate = fn(&mut Task, &str);

/// The sections whose `register` function ran, in order. Resolve it with `Inject`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct RegisteredSections(pub Vec<&'static str>);

/// The application Monica ships: every section, with the CronEvent gate from `monica-core`.
pub fn configure() -> ApplicationBuilder {
    configure_with(SECTIONS.to_vec(), monica_core::schedule::gate)
}

/// The application with the given sections and scheduled-entry gate. Tests use it to add a
/// section or record what passes through the gate.
pub fn configure_with(sections: Vec<(&'static str, Register)>, gate: Gate) -> ApplicationBuilder {
    Application::configure()
        .with_routing(|routing, _| {
            routing.health("/up");
        })
        .with_services(move |app| {
            let mut entries = ScheduledEntries::default();
            let mut registered = Vec::with_capacity(sections.len());
            for (name, register) in sections {
                register(app, &mut entries);
                registered.push(name);
            }
            app.instance(RegisteredSections(registered));

            let schedule = app.schedule();
            for entry in entries.entries() {
                let job = entry.job.clone();
                let task = schedule
                    .call(move || job())
                    .name(entry.name.clone())
                    .cron(&entry.cron);
                gate(task, &entry.name);
            }
        })
}
