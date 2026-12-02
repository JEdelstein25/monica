//! PHP's `App\Models\Settings`: the currencies users pick and the terms they accept.

mod currency;
mod term;

pub use self::currency::Currency;
pub use self::term::{Term, TermUser};
