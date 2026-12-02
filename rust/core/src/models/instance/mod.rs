//! PHP's `App\Models\Instance`: rows that describe the whole instance rather than one account,
//! plus the account-owned audit logs and special dates PHP keeps in the same namespace.
//!
//! `Cron` is [`crate::schedule::cron`]'s.

mod audit_log;
pub mod changelog;
mod emotion;
#[allow(clippy::module_inception)]
mod instance;
mod special_date;
mod statistic;

pub use self::audit_log::AuditLog;
pub use self::emotion::{Emotion, PrimaryEmotion, SecondaryEmotion};
pub use self::instance::Instance;
pub use self::special_date::SpecialDate;
pub use self::statistic::Statistic;
