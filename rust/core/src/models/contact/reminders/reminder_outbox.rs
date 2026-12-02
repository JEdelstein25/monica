use laravel::model::{BelongsTo, Column, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::{Account, Reminder, User};
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Contact\ReminderOutbox`: a reminder, or a notification some days before it,
/// planned for one user on one date.
///
/// PHP extends `ModelBindingHasherWithContact`, but the table has no `contact_id` and no route
/// binds it (PHP's binding query would fail), so it has no
/// [`RouteBinding`](crate::binding::RouteBinding).
#[model(table = "reminder_outbox")]
pub struct ReminderOutbox {
    pub id: i64,
    pub account_id: i64,
    pub reminder_id: i64,
    pub user_id: i64,
    /// PHP lists it in `$dates`, so its model holds a midnight Carbon; the column is a `DATE`.
    pub planned_date: Date,
    /// `reminder` or `notification`.
    #[default]
    pub nature: String,
    /// For a `notification`, how many days before the reminder it is sent.
    pub notification_number_days_before: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
    #[belongs_to]
    pub reminder: BelongsTo<Reminder>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl AccountScoped for ReminderOutbox {
    const ACCOUNT_ID: Column<Self, i64> = ReminderOutbox::account_id;
}
