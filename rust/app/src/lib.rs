//! Monica's Laravel Rust application: boots the framework and calls every section's `configure`
//! and `register`.
//!
//! Only section #1 (platform) edits this crate. Sections add their code to their own crate's
//! `configure` and `register` functions instead.

use laravel::Application;
use laravel::foundation::ApplicationBuilder;
use laravel::schedule::Task;
use monica_core::schedule::ScheduledEntries;
use monica_core::{Configure, Register};

/// A section crate: its short name, the crate whose config sections the app discovers, and its
/// `configure` and `register` functions.
#[derive(Clone, Copy)]
pub struct Section {
    pub name: &'static str,
    pub crate_name: &'static str,
    pub configure: Configure,
    pub register: Register,
}

/// The [`Section`] for the crate `monica_<name>`.
macro_rules! section {
    ($name:ident, $krate:ident) => {
        Section {
            name: stringify!($name),
            crate_name: stringify!($krate),
            configure: $krate::configure,
            register: $krate::register,
        }
    };
}

/// Every section, in the order the application discovers their config sections and calls their
/// `configure` functions, and then calls their `register` functions.
pub const SECTIONS: [Section; 9] = [
    section!(core, monica_core),
    section!(frontend, monica_frontend),
    section!(auth, monica_auth),
    section!(api, monica_api),
    section!(contacts, monica_contacts),
    section!(activity, monica_activity),
    section!(reminders, monica_reminders),
    section!(dav, monica_dav),
    section!(settings, monica_settings),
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
///
/// For each section in order, the app first loads the config sections its crate defines
/// (`#[derive(Section)]` structs and `#[config::section]` functions), then calls its `configure`,
/// so a section's own `with_config` can change what discovery loaded. Every `register` runs later.
pub fn configure_with(sections: Vec<Section>, gate: Gate) -> ApplicationBuilder {
    let builder = Application::configure()
        .with_routing(|routing, _| {
            routing.health("/up");
        })
        // The orb's Caddy fronts (https://localhost:8444) forward from loopback; trusting only
        // loopback keeps X-Forwarded-* from any other client ignored.
        .with_middleware(|middleware, _| {
            middleware.trust_proxies(["127.0.0.1", "::1"]);
        });
    let builder = sections.iter().fold(builder, |builder, section| {
        let crate_name = section.crate_name;
        (section.configure)(builder.with_config(move |config, env| {
            config.discover(crate_name, env);
        }))
    });

    builder.with_services(move |app| {
        let mut entries = ScheduledEntries::default();
        let mut registered = Vec::with_capacity(sections.len());
        for section in sections {
            (section.register)(app, &mut entries);
            registered.push(section.name);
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
