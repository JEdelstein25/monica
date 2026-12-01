//! The `reminders` section of Monica. See `rust/AGENTS.md` for what goes here.

use laravel::container::Registrar;
use monica_core::schedule::ScheduledEntries;

/// Add this section's routes, services, console commands, and scheduled entries.
///
/// `rust/app` calls this once at startup, in the order listed in `app::SECTIONS`.
pub fn register(_app: &mut Registrar, _schedule: &mut ScheduledEntries) {}
