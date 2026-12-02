use laravel::model::{BelongsTo, Column, HasMany, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::models::{Account, ImportJobReport, User};
use crate::scoping::AccountScoped;

/// A row of `import_jobs`: one upload of a vCard file and its outcome. PHP's
/// `App\Models\Account\ImportJob`.
///
/// `started_at` and `ended_at` are `DATE` columns, so PHP's `now()` is stored as the day only.
/// The import (PHP's `process` and the private steps it calls) is ported by the feature that runs
/// it, not here.
#[model(table = "import_jobs")]
pub struct ImportJob {
    pub id: i64,
    pub account_id: i64,
    pub user_id: i64,
    /// Always `vcard`, the column's default.
    #[default]
    pub r#type: String,
    pub contacts_found: Option<i64>,
    pub contacts_skipped: Option<i64>,
    pub contacts_imported: Option<i64>,
    /// The uploaded file, on the `public` disk.
    pub filename: Option<String>,
    pub started_at: Option<Date>,
    pub ended_at: Option<Date>,
    /// Not cast in PHP, so PHP's `toArray()` gives `0` or `1`.
    #[default]
    pub failed: bool,
    pub failed_reason: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    /// One report per vCard entry the job imported or skipped.
    #[has_many]
    pub import_job_reports: HasMany<ImportJobReport>,
}

impl ImportJob {
    /// PHP's `VCARD_SKIPPED`: the `skipped` value of a report on a skipped entry.
    pub const VCARD_SKIPPED: bool = true;
    /// PHP's `VCARD_IMPORTED`: the `skipped` value of a report on an imported entry.
    pub const VCARD_IMPORTED: bool = false;
}

impl AccountScoped for ImportJob {
    const ACCOUNT_ID: Column<Self, i64> = ImportJob::account_id;
}
