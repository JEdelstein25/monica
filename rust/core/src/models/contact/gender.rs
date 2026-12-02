use laravel::model::{Column, HasMany, model};
use laravel::time::Timestamp;

use crate::binding::RouteBinding;
use crate::db::HasUuid;
use crate::models::Contact;
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Contact\Gender`: one of an account's genders.
///
/// Not yet ported: `account` (`Account`), and `isDefault()`, which reads the account's
/// `default_gender_id`.
#[model(table = "genders")]
pub struct Gender {
    pub id: i64,
    pub uuid: Option<String>,
    pub account_id: i64,
    pub name: String,
    /// One of [`Gender::LIST`].
    pub r#type: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    /// The contacts of this gender. Add `Contact::not_trashed()` as for every contact query.
    #[has_many]
    pub contacts: HasMany<Contact>,
}

impl Gender {
    pub const MALE: &str = "M";
    pub const FEMALE: &str = "F";
    pub const OTHER: &str = "O";
    pub const UNKNOWN: &str = "U";
    pub const NONE: &str = "N";
    /// Every `type`.
    pub const LIST: [&str; 5] = [
        Self::MALE,
        Self::FEMALE,
        Self::OTHER,
        Self::UNKNOWN,
        Self::NONE,
    ];
}

impl AccountScoped for Gender {
    const ACCOUNT_ID: Column<Self, i64> = Gender::account_id;
}

impl HasUuid for Gender {
    const UUID: Column<Self, Option<String>> = Gender::uuid;
}

/// PHP: `class Gender extends ModelBinding`. Routes name it `{gender}`; the
/// `{genderToReplaceWith}` parameter of `genders/{gender}/replaceby/{genderToReplaceWith}` needs
/// a binding of its own in the settings section.
impl RouteBinding for Gender {
    const PARAMETER: &str = "gender";
    const ID: Column<Self, i64> = Gender::id;
}
