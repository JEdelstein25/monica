//! Models from PHP's `App\Models\Contact` namespace.

mod ascii;
// `models/contact/contact.rs` is the path the migration's plan gives Contact.
#[allow(clippy::module_inception)]
mod contact;
mod fields;
mod gender;
mod occupation;
mod reminders;
mod tag;

pub use self::contact::Contact;
pub(super) use self::fields::touch_contact;
pub use self::fields::{
    Address, AddressContactFieldLabel, ContactField, ContactFieldContactFieldLabel,
    ContactFieldLabel, ContactFieldType,
};
pub use self::gender::Gender;
pub use self::occupation::Occupation;
pub use self::reminders::{Reminder, ReminderOutbox, ReminderRule};
pub use self::tag::{ContactTag, Tag, TagContactCount};
