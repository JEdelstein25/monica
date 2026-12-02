//! Monica's models, ported from `app/Models` as `#[model]` structs.
//!
//! Every model keeps its PHP table and column names, and each field has the Rust type of its
//! column: `INT` ids are `i64`, `TINYINT(1)` flags are `bool`, `DATE` columns are
//! [`civil::Date`](laravel::time::civil::Date), `TIMESTAMP` and `DATETIME` columns are
//! [`Timestamp`](laravel::time::Timestamp), and a nullable column is an `Option`.
//!
//! `#[model]` has no global scopes and no `$with`, so read the conventions in [`crate::db`]
//! before querying: add [`AccountScoped::in_account`](crate::scoping::AccountScoped::in_account)
//! to every query a user can reach, [`SoftDeletes::not_trashed`](crate::db::SoftDeletes) to every
//! `Contact` query, and chain [`Contact::with_defaults`] where PHP eager-loads `$with`.
//!
//! PHP's accessors that read the signed-in user (such as `Contact::getNameAttribute`, which reads
//! the user's `name_order`) take that value as an argument here.
//!
//! A relation is declared only when the model on its other side is ported. The task that ports
//! that model adds the relation.
//!
//! - [`account`]: [`Account`] and the `populate*` default data a new account gets, [`Company`]
//!   and [`Place`].
//! - [`contact`]: [`Contact`] and the models of its sheet.
//! - [`instance`]: the instance-wide models ([`Instance`], [`AuditLog`], [`SpecialDate`],
//!   [`Statistic`], the emotions) and the product [`changelog`](instance::changelog).
//! - [`jobs`]: the account's [`ImportJob`]s with their [`ImportJobReport`]s, its [`ExportJob`]s
//!   and its [`Invitation`]s.
//! - [`settings`]: [`Currency`] and [`Term`].
//! - [`user`]: [`User`], [`Module`] and [`RecoveryCode`].

pub mod account;
pub mod contact;
pub mod instance;
pub mod jobs;
pub mod relationship;
pub mod settings;
pub mod user;

#[cfg(test)]
mod account_user_tests;
#[cfg(test)]
mod tests;

pub use self::account::{Account, Company, GENDER_TRANSLATION_KEYS, Place};
pub use self::contact::{
    Address, AddressContactFieldLabel, Contact, ContactField, ContactFieldContactFieldLabel,
    ContactFieldLabel, ContactFieldType, ContactTag, Gender, Occupation, Reminder, ReminderOutbox,
    ReminderRule, Tag,
};
pub use self::instance::{
    AuditLog, Emotion, Instance, PrimaryEmotion, SecondaryEmotion, SpecialDate, Statistic,
};
pub use self::jobs::{ExportJob, ImportJob, ImportJobReport, Invitation};
pub use self::relationship::{Relationship, RelationshipType, RelationshipTypeGroup};
pub use self::settings::{Currency, Term, TermUser};
pub use self::user::{Module, NAMES_ORDER, RecoveryCode, User};

use laravel::time::Timestamp;

/// The current time to the whole second, as PHP writes `created_at` and `updated_at`, for rows
/// written with `db::table` (model writes truncate by themselves).
pub(crate) fn now() -> Timestamp {
    Timestamp::from_second(laravel::now().timestamp().as_second())
        .unwrap_or_else(|_| laravel::now().timestamp())
}
