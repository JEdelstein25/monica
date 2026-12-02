use laravel::model::{BelongsTo, Column, model};
use laravel::time::Timestamp;

use crate::binding::RouteBinding;
use crate::db::HasUuid;
use crate::models::Account;
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Contact\ContactFieldType`: a kind of contact field an account offers, such
/// as Email, Phone or Twitter.
///
/// Not yet ported: `account` (`Account`) and `conversations` (`Conversation`).
#[model(table = "contact_field_types")]
pub struct ContactFieldType {
    pub id: i64,
    pub uuid: Option<String>,
    pub account_id: i64,
    pub name: String,
    pub fontawesome_icon: Option<String>,
    /// The link prefix, such as `mailto:`.
    pub protocol: Option<String>,
    /// Whether the account may delete it.
    #[default]
    pub delible: bool,
    /// [`EMAIL`](Self::EMAIL), [`PHONE`](Self::PHONE), or `NULL` for the others.
    pub r#type: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

impl ContactFieldType {
    /// The `type` of email fields.
    pub const EMAIL: &str = "email";
    /// The `type` of phone fields.
    pub const PHONE: &str = "phone";
}

impl AccountScoped for ContactFieldType {
    const ACCOUNT_ID: Column<Self, i64> = ContactFieldType::account_id;
}

impl HasUuid for ContactFieldType {
    const UUID: Column<Self, Option<String>> = ContactFieldType::uuid;
}

/// PHP: `class ContactFieldType extends ModelBinding`.
impl RouteBinding for ContactFieldType {
    const PARAMETER: &str = "contactFieldType";
    const ID: Column<Self, i64> = ContactFieldType::id;
}
