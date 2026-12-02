use laravel::model::{BelongsTo, Column, model, update};
use laravel::time::Timestamp;

use crate::db::HasUuid;
use crate::models::{Account, User};
use crate::scoping::AccountScoped;

/// A row of `export_jobs`: a user's request to export their account, and the file it wrote.
/// PHP's `App\Models\Account\ExportJob`. Read the uuid with [`HasUuid::ensure_uuid`].
///
/// PHP's `$fillable` lists a `filesystem` attribute, but the column is `location`, which is what
/// PHP's export reads and writes.
#[model(table = "export_jobs")]
pub struct ExportJob {
    pub id: i64,
    pub uuid: Option<String>,
    pub account_id: i64,
    pub user_id: i64,
    /// [`ExportJob::SQL`] or [`ExportJob::JSON`].
    pub r#type: String,
    /// One of [`ExportJob::EXPORT_TODO`], [`EXPORT_DOING`](ExportJob::EXPORT_DOING),
    /// [`EXPORT_DONE`](ExportJob::EXPORT_DONE) or [`EXPORT_FAILED`](ExportJob::EXPORT_FAILED).
    pub status: Option<String>,
    /// The storage disk the export was written to.
    pub location: Option<String>,
    pub filename: Option<String>,
    pub started_at: Option<Timestamp>,
    pub ended_at: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
    #[belongs_to]
    pub user: BelongsTo<User>,
}

impl ExportJob {
    pub const EXPORT_TODO: &'static str = "todo";
    pub const EXPORT_DOING: &'static str = "doing";
    pub const EXPORT_DONE: &'static str = "done";
    pub const EXPORT_FAILED: &'static str = "failed";

    /// Export as SQL.
    pub const SQL: &'static str = "sql";
    /// Export as JSON.
    pub const JSON: &'static str = "json";

    /// Mark the job as running since now: PHP's `start()`.
    ///
    /// PHP's `end()`, which also notifies the user with `ExportAccountDone`, belongs to the
    /// export feature.
    ///
    /// # Errors
    ///
    /// Fails when the update fails.
    pub async fn start(&mut self) -> laravel::Result<()> {
        update!(self {
            status: Some(Self::EXPORT_DOING.to_owned()),
            started_at: Some(crate::models::now()),
        })
        .await?;
        Ok(())
    }
}

impl HasUuid for ExportJob {
    const UUID: Column<Self, Option<String>> = ExportJob::uuid;
}

impl AccountScoped for ExportJob {
    const ACCOUNT_ID: Column<Self, i64> = ExportJob::account_id;
}
