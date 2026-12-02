use laravel::model::{BelongsTo, Column, model};
use laravel::time::Timestamp;

use crate::models::{Account, Contact, User};
use crate::scoping::AccountScoped;

/// A row of `audit_logs`: one action a user took, which the dashboard and the contact's history
/// list. PHP's `App\Models\Instance\AuditLog`.
#[model(table = "audit_logs")]
pub struct AuditLog {
    pub id: i64,
    pub account_id: i64,
    pub author_id: Option<i64>,
    pub about_contact_id: Option<i64>,
    pub author_name: String,
    pub action: String,
    /// JSON text; [`object`](Self::object) decodes it.
    pub objects: String,
    /// A `datetime` column, which PHP writes in UTC.
    pub audited_at: Timestamp,
    /// Cast to `boolean` in PHP.
    #[default]
    pub should_appear_on_dashboard: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
    #[belongs_to]
    pub author: BelongsTo<Option<User>>,
    /// The contact the action is about.
    #[belongs_to(foreign_key = "about_contact_id")]
    pub contact: BelongsTo<Option<Contact>>,
}

impl AccountScoped for AuditLog {
    const ACCOUNT_ID: Column<Self, i64> = AuditLog::account_id;
}

impl AuditLog {
    /// `objects`, decoded: PHP's `$auditLog->object`.
    ///
    /// # Errors
    ///
    /// Fails when `objects` isn't valid JSON, as PHP's `Safe\json_decode` does.
    pub fn object(&self) -> laravel::Result<serde_json::Value> {
        Ok(serde_json::from_str(&self.objects)?)
    }
}
