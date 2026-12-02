use laravel::model::{BelongsTo, Column, model};
use laravel::time::Timestamp;

use crate::models::{Account, User};
use crate::scoping::AccountScoped;

/// A row of `invitations`: an email invited to join an account as a user. PHP's
/// `App\Models\Account\Invitation`.
///
/// PHP's model is `Notifiable` and is notified at `email`; the feature that sends invitations
/// mails that address.
#[model(table = "invitations")]
pub struct Invitation {
    pub id: i64,
    pub account_id: i64,
    pub invited_by_user_id: i64,
    pub email: String,
    /// The secret in the invitation link.
    pub invitation_key: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
    /// The user who sent the invitation: PHP's `invitedBy()`.
    #[belongs_to(foreign_key = "invited_by_user_id")]
    pub invited_by: BelongsTo<User>,
}

impl AccountScoped for Invitation {
    const ACCOUNT_ID: Column<Self, i64> = Invitation::account_id;
}
