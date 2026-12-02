use laravel::model::{BelongsTo, Column, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::Account;
use crate::models::{Company, Contact};
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Contact\Occupation`: a job a contact holds or held at a [`Company`].
///
/// Not yet ported: `account` (`Account`).
#[model(table = "occupations")]
pub struct Occupation {
    pub id: i64,
    pub account_id: i64,
    pub contact_id: i64,
    pub company_id: i64,
    pub title: String,
    pub description: Option<String>,
    pub salary: Option<i64>,
    /// One of [`Occupation::SALARY_UNITS`].
    pub salary_unit: Option<String>,
    #[default]
    pub currently_works_here: Option<bool>,
    /// PHP casts it to `datetime:Y-m-d`, which serializes as the date alone, as here.
    pub start_date: Option<Date>,
    pub end_date: Option<Date>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub contact: BelongsTo<Contact>,
    #[belongs_to]
    pub company: BelongsTo<Company>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

impl Occupation {
    /// PHP's `$salaryUnits`.
    pub const SALARY_UNITS: [&str; 5] = ["year", "month", "week", "day", "hour"];
}

impl AccountScoped for Occupation {
    const ACCOUNT_ID: Column<Self, i64> = Occupation::account_id;
}
