//! PHP's reminder models: `Reminder`, `ReminderOutbox` and `ReminderRule`.
//!
//! Only their fields, casts, scopes and relations are ported here. Scheduling (PHP's
//! `calculateNextExpectedDate`, `schedule` and `scheduleNotifications`) belongs to the reminders
//! section.

mod reminder;
mod reminder_outbox;
mod reminder_rule;
#[cfg(test)]
mod tests;

pub use self::reminder::Reminder;
pub use self::reminder_outbox::ReminderOutbox;
pub use self::reminder_rule::ReminderRule;
