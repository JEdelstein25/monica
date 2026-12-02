//! Models from PHP's `App\Models\Account` namespace.

// One file per model, named after it, as in `app/Models/Account`.
#[allow(clippy::module_inception)]
mod account;
mod company;
mod place;

pub use self::account::{Account, GENDER_TRANSLATION_KEYS};
pub use self::company::Company;
pub use self::place::Place;
