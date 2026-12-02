use laravel::model::{BelongsTo, Column, model};
use laravel::time::Timestamp;

use crate::binding::RouteBinding;
use crate::models::Account;
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Contact\ReminderRule`: an account's setting to notify users some days
/// before each reminder.
#[model(table = "reminder_rules")]
pub struct ReminderRule {
    pub id: i64,
    pub account_id: i64,
    pub number_of_days_before: i64,
    #[default]
    pub active: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

impl AccountScoped for ReminderRule {
    const ACCOUNT_ID: Column<Self, i64> = ReminderRule::account_id;
}

/// PHP: `class ReminderRule extends ModelBinding`.
impl RouteBinding for ReminderRule {
    const PARAMETER: &str = "reminderRule";
    const ID: Column<Self, i64> = ReminderRule::id;
}
