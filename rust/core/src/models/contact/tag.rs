use laravel::db::{self, col};
use laravel::model::{BelongsTo, BelongsToMany, Column, join_row, model};
use laravel::time::Timestamp;
use serde::Serialize;

use crate::helpers::collection::sort_by_collator;
use crate::models::Account;
use crate::models::Contact;
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Contact\Tag`: a label an account puts on contacts.
///
/// Not yet ported: `account` (`Account`).
#[model(table = "tags")]
pub struct Tag {
    pub id: i64,
    pub account_id: i64,
    pub name: String,
    pub name_slug: String,
    pub description: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    /// The tagged contacts, with the `contact_tag` row. Add `Contact::not_trashed()` as for
    /// every contact query.
    #[belongs_to_many]
    pub contacts: BelongsToMany<Contact, ContactTag>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

/// A `contact_tag` row: PHP's `withPivot('account_id')->withTimestamps()`. Attaching a tag
/// must set `account_id`, which has no default.
#[join_row(table = "contact_tag")]
pub struct ContactTag {
    pub account_id: i64,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

/// A row of [`Tag::contacts_count`].
#[derive(Clone, Debug, PartialEq, Eq, Serialize, db::FromRow)]
pub struct TagContactCount {
    /// The tag's id.
    pub id: i64,
    pub name: String,
    pub contact_count: i64,
}

impl AccountScoped for Tag {
    const ACCOUNT_ID: Column<Self, i64> = Tag::account_id;
}

impl Tag {
    /// PHP's `Tag::contactsCount()`: each tag of the account with how many contacts of the
    /// default address book carry it, sorted by name in `locale`'s collation. Tags without
    /// contacts are left out, as in PHP.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn contacts_count(
        account_id: i64,
        locale: &str,
    ) -> laravel::Result<Vec<TagContactCount>> {
        let mut counts = db::table("contact_tag")
            .select((
                col("tag_id").count().alias("contact_count"),
                "name",
                "tag_id as id",
            ))
            .join(
                "tags",
                col("tags.id").eq(col("contact_tag.tag_id"))
                    & col("tags.account_id").eq(col("contact_tag.account_id")),
            )
            .join(
                "contacts",
                col("contacts.id").eq(col("contact_tag.contact_id"))
                    & col("contacts.account_id").eq(col("contact_tag.account_id")),
            )
            .filter(
                col("tags.account_id").eq(account_id) & col("contacts.address_book_id").is_null(),
            )
            .group_by(["tag_id"])
            .get::<TagContactCount>()
            .await?;
        sort_by_collator(&mut counts, locale, |count| &count.name);
        Ok(counts)
    }
}
