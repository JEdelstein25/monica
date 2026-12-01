//! PHP's `App\Models\Instance\Cron` and `App\Console\Scheduling\CronEvent`.

use laravel::db;
use laravel::model::{create, model};
use laravel::time::civil::{self, DateTime};
use laravel::time::tz::TimeZone;
use laravel::time::{RoundMode, Timestamp, TimestampRound, ToSpan, Unit};

/// A row of `crons`: when the scheduled command named `command` last ran. PHP and Rust share it,
/// so a command runs once per period whichever app runs the scheduler.
#[model(table = "crons")]
pub struct Cron {
    pub id: i64,
    pub command: String,
    /// `None` for a row PHP's `firstOrCreate` (or [`CronEvent::command`]) just inserted, whose
    /// `NOT NULL` column MySQL filled with the zero date.
    pub last_run: Option<Timestamp>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// How often a [`CronEvent`] lets its command run: PHP's `$minutes` and `$days`.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Frequency {
    /// Once per minute, CronEvent's default.
    #[default]
    EveryMinute,
    Hourly,
    Daily,
    Weekly,
}

impl Frequency {
    /// The frequency `app/Console/Kernel.php` gives `command`, or [`Frequency::EveryMinute`] for a
    /// command it doesn't schedule.
    pub fn of(command: &str) -> Self {
        match command {
            "send:reminders" | "send:stay_in_touch" | "monica:davclients" => Self::Hourly,
            "queue:prune-batches"
            | "monica:calculatestatistics"
            | "monica:ping"
            | "monica:clean"
            | "cloudflare:reload"
            | "model:prune" => Self::Daily,
            "monica:updategravatars" => Self::Weekly,
            _ => Self::EveryMinute,
        }
    }

    /// The first time a command that last ran at `last_run` (UTC) may run again, computed as
    /// `CronEvent::isDue` does:
    ///
    /// - every minute and hourly: the start of `last_run`'s minute or hour, plus one of it;
    /// - daily: midnight of `last_run`'s day, plus one day;
    /// - weekly: midnight of day `floor(day / 7) * 7` of `last_run`'s month, plus seven days. For
    ///   days 1 to 6 that is day 0, which Carbon reads as the last day of the previous month.
    pub fn next_run(self, last_run: DateTime) -> DateTime {
        let (year, month, day, hour, minute) = (
            last_run.year(),
            last_run.month(),
            last_run.day(),
            last_run.hour(),
            last_run.minute(),
        );
        match self {
            Self::EveryMinute => civil::date(year, month, day).at(hour, minute, 0, 0) + 1.minute(),
            Self::Hourly => civil::date(year, month, day).at(hour, 0, 0, 0) + 1.hour(),
            Self::Daily => civil::date(year, month, day).at(0, 0, 0, 0) + 1.day(),
            Self::Weekly => {
                // Day 0 is the day before the 1st, as with Carbon::create.
                let first = civil::date(year, month, 1).at(0, 0, 0, 0);
                first + (day / 7 * 7 - 1).days() + 7.days()
            }
        }
    }
}

/// PHP's `CronEvent`: decides whether a scheduled command is due and records that it ran.
///
/// ```ignore
/// if CronEvent::command("send:reminders").await?.hourly().is_due(laravel::now().timestamp()).await? {
///     // run it
/// }
/// ```
#[derive(Debug)]
pub struct CronEvent {
    cron: Cron,
    frequency: Frequency,
}

impl CronEvent {
    /// Wrap a row, running once per minute until a frequency method changes it.
    pub fn new(cron: Cron) -> Self {
        Self {
            cron,
            frequency: Frequency::EveryMinute,
        }
    }

    /// The event for `command`'s row, which is inserted when missing (`Cron::firstOrCreate`).
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn command(command: &str) -> laravel::Result<Self> {
        let cron = Cron::first_or_create(Cron::command.eq(command), create!(Cron { .. })).await?;
        Ok(Self::new(cron))
    }

    /// The row this event reads and updates.
    pub fn cron(&self) -> &Cron {
        &self.cron
    }

    pub fn frequency(mut self, frequency: Frequency) -> Self {
        self.frequency = frequency;
        self
    }

    pub fn hourly(self) -> Self {
        self.frequency(Frequency::Hourly)
    }

    pub fn daily(self) -> Self {
        self.frequency(Frequency::Daily)
    }

    pub fn weekly(self) -> Self {
        self.frequency(Frequency::Weekly)
    }

    /// Whether the command is due at `now`. When it is, sets `last_run` to `now` (PHP's
    /// `isDue`, which also writes the row).
    ///
    /// A row with no `last_run` is always due. Otherwise the command is due once
    /// [`Frequency::next_run`] of `last_run` is no later than `now`.
    ///
    /// The write only succeeds while the row still holds the `last_run` this event read, so of
    /// several schedulers checking the same command at once, in PHP or Rust, only one runs it.
    /// PHP has no such check.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn is_due(&mut self, now: Timestamp) -> laravel::Result<bool> {
        if let Some(last_run) = self.cron.last_run {
            let next_run = self
                .frequency
                .next_run(last_run.to_zoned_datetime(TimeZone::UTC).datetime())
                .to_zoned_datetime(TimeZone::UTC)?
                .timestamp();
            if next_run > now {
                return Ok(false);
            }
        }

        // `timestamp` columns keep whole seconds: PHP drops the fraction when it formats `now()`.
        let now = now.round(
            TimestampRound::new()
                .smallest(Unit::Second)
                .mode(RoundMode::Trunc),
        )?;
        let id = self.cron.id;
        let claimed = match self.cron.last_run {
            Some(last_run) => {
                db::query!(
                    "UPDATE crons SET last_run = {now}, updated_at = {now} WHERE id = {id} AND last_run = {last_run}"
                )
                .update()
                .await?
            }
            None => {
                db::query!(
                    "UPDATE crons SET last_run = {now}, updated_at = {now} WHERE id = {id} AND (last_run IS NULL OR last_run = 0)"
                )
                .update()
                .await?
            }
        };
        if claimed == 0 {
            return Ok(false);
        }
        self.cron.last_run = Some(now);
        self.cron.updated_at = Some(now);
        Ok(true)
    }
}
