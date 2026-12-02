use laravel::model::{BelongsTo, BelongsToMany, Changes, Column, Draft, Hooks, join_row, model};
use laravel::time::Timestamp;

use super::touch_contact;
use crate::binding::RouteBinding;
use crate::db::HasUuid;
use crate::models::Account;
use crate::models::{Contact, ContactFieldLabel, Place};
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Contact\Address`: a named address of a contact, such as "Home". The street
/// and city live on its [`Place`].
///
/// Saving or deleting one sets its contact's `updated_at`, as PHP's `$touches` does.
///
/// Not yet ported: `account` (`Account`).
#[model(table = "addresses", hooks)]
pub struct Address {
    pub id: i64,
    pub uuid: Option<String>,
    pub account_id: i64,
    pub place_id: Option<i64>,
    pub contact_id: i64,
    pub name: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub contact: BelongsTo<Contact>,
    #[belongs_to]
    pub place: BelongsTo<Option<Place>>,
    /// The labels, through `address_contact_field_label`.
    #[belongs_to_many]
    pub labels: BelongsToMany<ContactFieldLabel, AddressContactFieldLabel>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

/// An `address_contact_field_label` row. PHP reads no column of it, but attaching a label must
/// set `account_id`, which has no default.
#[join_row(table = "address_contact_field_label")]
pub struct AddressContactFieldLabel {
    pub account_id: i64,
}

impl Hooks for Address {
    async fn creating(address: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(contact_id) = address.get(Address::contact_id) {
            touch_contact(*contact_id).await?;
        }
        Ok(())
    }

    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        touch_contact(self.contact_id).await
    }

    async fn deleting(&self) -> laravel::Result<()> {
        touch_contact(self.contact_id).await
    }
}

impl AccountScoped for Address {
    const ACCOUNT_ID: Column<Self, i64> = Address::account_id;
}

impl HasUuid for Address {
    const UUID: Column<Self, Option<String>> = Address::uuid;
}

/// PHP: `class Address extends ModelBindingWithContact`.
impl RouteBinding for Address {
    const PARAMETER: &str = "address";
    const ID: Column<Self, i64> = Address::id;
    const CONTACT_ID: Option<Column<Self, i64>> = Some(Address::contact_id);
}
