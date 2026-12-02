use laravel::db::Condition;
use laravel::model::{
    BelongsTo, BelongsToMany, Changes, Column, Draft, Hooks, Relation, join_row, model,
};
use laravel::time::Timestamp;

use super::touch_contact;
use crate::binding::RouteBinding;
use crate::db::HasUuid;
use crate::models::Account;
use crate::models::{Contact, ContactFieldLabel, ContactFieldType};
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Contact\ContactField`: one way to reach a contact, such as an email
/// address or a phone number, of a [`ContactFieldType`].
///
/// Saving or deleting one sets its contact's `updated_at`, as PHP's `$touches` does.
///
/// Not yet ported: `account` (`Account`).
#[model(table = "contact_fields", hooks)]
pub struct ContactField {
    pub id: i64,
    pub uuid: Option<String>,
    pub account_id: i64,
    pub contact_id: i64,
    pub contact_field_type_id: i64,
    /// The address, number or handle.
    pub data: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub contact: BelongsTo<Contact>,
    #[belongs_to]
    pub contact_field_type: BelongsTo<ContactFieldType>,
    /// The labels, through `contact_field_contact_field_label`.
    #[belongs_to_many]
    pub labels: BelongsToMany<ContactFieldLabel, ContactFieldContactFieldLabel>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

/// A `contact_field_contact_field_label` row. PHP reads no column of it, but attaching a label
/// must set `account_id`, which has no default.
#[join_row(table = "contact_field_contact_field_label")]
pub struct ContactFieldContactFieldLabel {
    pub account_id: i64,
}

impl ContactField {
    /// PHP's `scopeEmail`: fields whose type is [`ContactFieldType::EMAIL`].
    pub fn email() -> Condition {
        ContactField::contact_field_type
            .exists_where(ContactFieldType::r#type.eq(ContactFieldType::EMAIL))
    }

    /// PHP's `scopePhone`: fields whose type is [`ContactFieldType::PHONE`].
    pub fn phone() -> Condition {
        ContactField::contact_field_type
            .exists_where(ContactFieldType::r#type.eq(ContactFieldType::PHONE))
    }
}

impl Hooks for ContactField {
    async fn creating(field: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(contact_id) = field.get(ContactField::contact_id) {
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

impl AccountScoped for ContactField {
    const ACCOUNT_ID: Column<Self, i64> = ContactField::account_id;
}

impl HasUuid for ContactField {
    const UUID: Column<Self, Option<String>> = ContactField::uuid;
}

/// PHP: `class ContactField extends ModelBindingWithContact`.
impl RouteBinding for ContactField {
    const PARAMETER: &str = "contactField";
    const ID: Column<Self, i64> = ContactField::id;
    const CONTACT_ID: Option<Column<Self, i64>> = Some(ContactField::contact_id);
}
