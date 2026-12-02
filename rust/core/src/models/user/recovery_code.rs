use laravel::db::Condition;
use laravel::model::{Column, model};
use laravel::time::Timestamp;

use crate::binding::RouteBinding;
use crate::scoping::AccountScoped;

/// A row of `recovery_codes`: a one-time code that signs a user in without their second factor.
/// PHP's `App\Models\User\RecoveryCode`, a `ModelBinding`.
/// [`User::recovery_challenge`](crate::models::user::User::recovery_challenge) uses them.
#[model(table = "recovery_codes")]
pub struct RecoveryCode {
    pub id: i64,
    pub account_id: i64,
    pub user_id: i64,
    pub recovery: String,
    /// Not cast in PHP, so PHP's `toArray()` gives `0` or `1`.
    #[default]
    pub used: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl AccountScoped for RecoveryCode {
    const ACCOUNT_ID: Column<Self, i64> = RecoveryCode::account_id;
}

/// No PHP route binds a recovery code; the parameter is PHP's implicit binding name.
impl RouteBinding for RecoveryCode {
    const PARAMETER: &'static str = "recoveryCode";
    const ID: Column<Self, i64> = RecoveryCode::id;
}

impl RecoveryCode {
    /// The codes that haven't been used: PHP's `scopeUnused`.
    pub fn is_unused() -> Condition {
        RecoveryCode::used.eq(false)
    }
}
