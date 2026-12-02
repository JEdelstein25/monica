use laravel::model::{BelongsToMany, join_row, model};
use laravel::time::Timestamp;

use crate::models::user::User;

/// A row of `terms`: one version of the terms of use and privacy policy. PHP's
/// `App\Models\Settings\Term`.
#[model(table = "terms")]
pub struct Term {
    pub id: i64,
    pub term_version: String,
    pub term_content: String,
    pub privacy_version: String,
    pub privacy_content: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    /// The users who accepted this version.
    #[belongs_to_many]
    pub users: BelongsToMany<User, TermUser>,
}

/// A row of `term_user`: a user's acceptance of a [`Term`], from `ip_address`. Attach with the
/// user's account, as PHP's `sync([$id => ['account_id' => ..]])`:
///
/// ```ignore
/// user.terms().attach((&term, joined!(TermUser { account_id: user.account_id, ip_address: ip }))).await?;
/// ```
#[join_row(table = "term_user")]
pub struct TermUser {
    pub account_id: i64,
    pub ip_address: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
