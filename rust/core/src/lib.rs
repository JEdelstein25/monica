//! Shared code for every Monica section, and the `core` section itself.

pub mod mail;
pub mod schedule;

use laravel::container::Registrar;

use crate::schedule::ScheduledEntries;

/// The signature of every section's `register` function, which `rust/app` calls at startup.
pub type Register = fn(&mut Registrar, &mut ScheduledEntries);

/// Add the core section's routes, services, console commands, and scheduled entries.
pub fn register(_app: &mut Registrar, _schedule: &mut ScheduledEntries) {}
