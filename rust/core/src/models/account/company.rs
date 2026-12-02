use laravel::model::{BelongsTo, Column, HasMany, model};
use laravel::time::Timestamp;

use crate::models::Account;
use crate::models::Occupation;
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Account\Company`: a company a contact works or worked at.
///
/// Not yet ported: `account` (`Account`).
#[model(table = "companies")]
pub struct Company {
    pub id: i64,
    pub account_id: i64,
    pub name: String,
    pub website: Option<String>,
    pub number_of_employees: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    /// The jobs held at this company.
    #[has_many]
    pub occupations: HasMany<Occupation>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

impl AccountScoped for Company {
    const ACCOUNT_ID: Column<Self, i64> = Company::account_id;
}
