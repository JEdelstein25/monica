use laravel::model::{BelongsTo, Column, model};
use laravel::time::Timestamp;

use crate::models::Account;
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Relationship\RelationshipTypeGroup`: a group of an account's relationship
/// types, such as `love`, `family`, `friend` or `work`.
#[model(table = "relationship_type_groups")]
pub struct RelationshipTypeGroup {
    pub id: i64,
    pub account_id: i64,
    pub name: String,
    /// Whether the user may delete the group. PHP casts it to a boolean.
    #[default]
    pub delible: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

impl AccountScoped for RelationshipTypeGroup {
    const ACCOUNT_ID: Column<Self, i64> = RelationshipTypeGroup::account_id;
}

impl RelationshipTypeGroup {
    /// The first group of the account `account_id` first group named exactly
    /// `name`.
    ///
    /// PHP filters the loaded collection, so the match is case-sensitive, unlike MySQL's
    /// collation; this filters the SQL result the same way.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn find_by_name(account_id: i64, name: &str) -> laravel::Result<Option<Self>> {
        let groups = Self::query()
            .filter(Self::in_account(account_id) & Self::name.eq(name))
            .order_by(Self::id.asc())
            .get()
            .await?;
        Ok(groups.into_iter().find(|group| group.name == name))
    }
}
