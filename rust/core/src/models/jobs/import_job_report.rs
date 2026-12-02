use laravel::model::{BelongsTo, Column, model};
use laravel::time::Timestamp;

use crate::models::{Account, ImportJob, User};
use crate::scoping::AccountScoped;

/// A row of `import_job_reports`: what an [`ImportJob`] did with one vCard entry. PHP's
/// `App\Models\Account\ImportJobReport`.
#[model(table = "import_job_reports")]
pub struct ImportJobReport {
    pub id: i64,
    pub account_id: i64,
    pub user_id: i64,
    pub import_job_id: i64,
    /// The entry's name, as the import found it.
    pub contact_information: String,
    /// [`ImportJob::VCARD_SKIPPED`] or [`ImportJob::VCARD_IMPORTED`]. Not cast in PHP, so PHP's
    /// `toArray()` gives `0` or `1`.
    pub skipped: bool,
    pub skip_reason: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
    #[belongs_to]
    pub user: BelongsTo<User>,
    #[belongs_to]
    pub import_job: BelongsTo<ImportJob>,
}

impl AccountScoped for ImportJobReport {
    const ACCOUNT_ID: Column<Self, i64> = ImportJobReport::account_id;
}
