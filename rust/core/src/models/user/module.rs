use laravel::db::Condition;
use laravel::model::{BelongsTo, Column, model};
use laravel::time::Timestamp;

use crate::binding::RouteBinding;
use crate::models::account::Account;
use crate::scoping::AccountScoped;

/// A row of `modules`: a section of the contact sheet (such as "Activities" or "Notes") that an
/// account shows or hides. PHP's `App\Models\User\Module`, a `ModelBinding`.
#[model(table = "modules")]
pub struct Module {
    pub id: i64,
    pub account_id: i64,
    pub key: String,
    pub translation_key: String,
    /// Cast to `boolean` in PHP.
    #[default]
    pub active: bool,
    /// Cast to `boolean` in PHP.
    #[default]
    pub delible: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

impl AccountScoped for Module {
    const ACCOUNT_ID: Column<Self, i64> = Module::account_id;
}

/// `/settings/personalization/modules/{module}`.
impl RouteBinding for Module {
    const PARAMETER: &'static str = "module";
    const ID: Column<Self, i64> = Module::id;
}

impl Module {
    /// The modules that are shown: PHP's `scopeActive`.
    pub fn is_active() -> Condition {
        Module::active.eq(true)
    }
}
