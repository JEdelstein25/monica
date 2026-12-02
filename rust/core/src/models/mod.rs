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

pub mod account;
pub mod contact;
#[cfg(test)]
mod tests;

pub use self::account::{Company, Place};
pub use self::contact::{
    Address, AddressContactFieldLabel, Contact, ContactField, ContactFieldContactFieldLabel,
    ContactFieldLabel, ContactFieldType, ContactTag, Gender, Occupation, Tag,
};
