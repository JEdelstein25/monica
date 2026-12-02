//! PHP's `App\Models\User`: users, their contact-sheet modules and their 2FA recovery codes.
//! `SyncToken` is the DAV models'.

mod module;
mod recovery_code;
#[allow(clippy::module_inception)]
mod user;

pub use self::module::Module;
pub use self::recovery_code::RecoveryCode;
pub use self::user::{NAMES_ORDER, User};
