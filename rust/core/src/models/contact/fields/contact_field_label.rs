use laravel::model::{Column, model};
use laravel::time::Timestamp;

use crate::binding::RouteBinding;
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Contact\ContactFieldLabel`: a label such as "home" or "work" on a
/// [`ContactField`](crate::models::ContactField) or an [`Address`](crate::models::Address).
///
/// Not yet ported: `account` (`Account`).
#[model(table = "contact_field_labels")]
pub struct ContactFieldLabel {
    pub id: i64,
    pub account_id: i64,
    /// One of [`STANDARD_LABELS`](Self::STANDARD_LABELS), translated when shown, or `NULL` for a
    /// custom [`label`](Self::label).
    pub label_i18n: Option<String>,
    pub label: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl ContactFieldLabel {
    /// PHP's `$standardLabels`.
    pub const STANDARD_LABELS: [&str; 7] =
        ["home", "work", "cell", "fax", "pager", "main", "other"];
}

impl AccountScoped for ContactFieldLabel {
    const ACCOUNT_ID: Column<Self, i64> = ContactFieldLabel::account_id;
}

/// PHP: `class ContactFieldLabel extends ModelBinding`. No PHP route names it yet.
impl RouteBinding for ContactFieldLabel {
    const PARAMETER: &str = "contactFieldLabel";
    const ID: Column<Self, i64> = ContactFieldLabel::id;
}
