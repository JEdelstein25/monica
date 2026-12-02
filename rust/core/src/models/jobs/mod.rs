//! The account's import and export jobs and its invitations: [`ImportJob`], [`ImportJobReport`],
//! [`ExportJob`] and [`Invitation`], from PHP's `App\Models\Account` namespace.
//!
//! Only their fields and relations live here. The vCard import itself (PHP's
//! `ImportJob::process`) belongs to the features that run it.

// One file per model, named after it, as in `app/Models/Account`.
mod export_job;
mod import_job;
mod import_job_report;
mod invitation;

pub use self::export_job::ExportJob;
pub use self::import_job::ImportJob;
pub use self::import_job_report::ImportJobReport;
pub use self::invitation::Invitation;

#[cfg(test)]
mod tests;
