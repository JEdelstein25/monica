//! Scheduled entries that sections register, and the gate every entry passes through.
//!
//! Sections never call `Registrar::schedule()` directly. They add named entries to
//! [`ScheduledEntries`], and `rust/app` hands each one to the framework's scheduler after
//! passing it through [`gate`].

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use laravel::schedule::Task;

mod cron;
#[cfg(test)]
mod tests;

pub use self::cron::{Cron, CronEvent, Frequency};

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
    /// Add an entry that runs `job` on the five-field cron expression `cron`. The name must be
    /// unique: the gate and `schedule:list` use it.
    ///
    /// For a command PHP schedules, use its PHP name and `"* * * * *"`, as in
    /// `schedule.add("send:reminders", "* * * * *", send_reminders)`: [`gate`] then runs it once
    /// per period from [`Frequency::of`], as PHP's `CronEvent` does.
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
/// frequency: PHP's `Kernel::scheduleCommand`, which runs the entry only when
/// [`CronEvent::is_due`] says so.
///
/// `entry` is the PHP command name, such as `send:reminders`, which keys the `crons` row both
/// apps share, and [`Frequency::of`] gives its period as `app/Console/Kernel.php` does. Register
/// every entry with `"* * * * *"`, as PHP runs `schedule:run` each minute and lets CronEvent
/// decide: the framework's scheduler doesn't catch up on minutes it missed, so an entry that
/// fired only at minute 0 would skip a period after downtime that spans it.
pub fn gate(task: &mut Task, entry: &str) {
    let command: Arc<str> = entry.into();
    let frequency = Frequency::of(entry);
    task.when(move || {
        let command = Arc::clone(&command);
        async move {
            CronEvent::command(&command)
                .await?
                .frequency(frequency)
                .is_due(laravel::now().timestamp())
                .await
        }
    });
}
