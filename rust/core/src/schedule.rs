//! Scheduled entries that sections register, and the gate every entry passes through.
//!
//! Sections never call `Registrar::schedule()` directly. They add named entries to
//! [`ScheduledEntries`], and `rust/app` hands each one to the framework's scheduler after
//! passing it through [`gate`].

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::schedule::Task;

/// The future a scheduled entry returns each time it runs.
pub type JobFuture = Pin<Box<dyn Future<Output = laravel::Result<()>> + Send>>;

/// The work of a scheduled entry.
pub type Job = Arc<dyn Fn() -> JobFuture + Send + Sync>;

/// One named scheduled entry and its five-field cron frequency (UTC).
#[derive(Clone)]
pub struct ScheduledEntry {
    pub name: String,
    pub cron: String,
    pub job: Job,
}

/// The scheduled entries that the sections' `register` functions add.
#[derive(Clone, Default)]
pub struct ScheduledEntries {
    entries: Vec<ScheduledEntry>,
}

impl ScheduledEntries {
    /// Add an entry that runs `job` on the five-field cron expression `cron`, such as
    /// `"0 * * * *"` for hourly. The name must be unique: the gate and `schedule:list` use it.
    pub fn add<F, Fut>(&mut self, name: impl Into<String>, cron: impl Into<String>, job: F)
    where
        F: Fn() -> Fut + Send + Sync + 'static,
        Fut: Future<Output = laravel::Result<()>> + Send + 'static,
    {
        self.entries.push(ScheduledEntry {
            name: name.into(),
            cron: cron.into(),
            job: Arc::new(move || Box::pin(job())),
        });
    }

    pub fn entries(&self) -> &[ScheduledEntry] {
        &self.entries
    }
}

/// The hook `rust/app` applies to every scheduled entry after naming it and setting its
/// frequency.
///
/// Section #2 implements the CronEvent `last_run` gate here, for example with `task.when(..)`
/// and `task.after(..)`. Until then it leaves the task unchanged.
pub fn gate(_task: &mut Task, _entry: &str) {}
