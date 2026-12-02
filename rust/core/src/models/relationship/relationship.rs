use laravel::model::{BelongsTo, Changes, Column, Draft, Hooks, Relation, model};
use laravel::time::Timestamp;

use crate::binding::RouteBinding;
use crate::db::{HasUuid, SoftDeletes};
use crate::models::contact::touch_contact;
use crate::models::{Account, Contact, RelationshipType, RelationshipTypeGroup};
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Relationship\Relationship`: its `contact_is` contact is the
/// [`RelationshipType`] of its `of_contact` contact, such as "Mark is the uncle of Tom".
///
/// The two contact relations are named `contact_is_contact` and `of_contact_contact`, because
/// the columns already take the names of PHP's relations (`contactIs`, `ofContact`). They load a
/// trashed contact too, where PHP's SoftDeletes scope gives `null`, so check
/// [`is_trashed`](SoftDeletes::is_trashed) where that matters.
///
/// Saving or deleting one sets the `updated_at` of both contacts, as PHP's `$touches` does.
#[model(table = "relationships", hooks)]
pub struct Relationship {
    pub id: i64,
    /// Read it with [`HasUuid::ensure_uuid`], which writes one when it's empty.
    pub uuid: Option<String>,
    pub account_id: i64,
    pub relationship_type_id: i64,
    /// The contact who is the [`relationship_type`](Self::relationship_type), such as the uncle.
    pub contact_is: i64,
    /// The contact the relationship is about, such as the nephew.
    pub of_contact: i64,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
    /// PHP's `contactIs`.
    #[belongs_to(foreign_key = "contact_is")]
    pub contact_is_contact: BelongsTo<Contact>,
    /// PHP's `ofContact`.
    #[belongs_to(foreign_key = "of_contact")]
    pub of_contact_contact: BelongsTo<Contact>,
    #[belongs_to]
    pub relationship_type: BelongsTo<RelationshipType>,
}

impl AccountScoped for Relationship {
    const ACCOUNT_ID: Column<Self, i64> = Relationship::account_id;
}

impl HasUuid for Relationship {
    const UUID: Column<Self, Option<String>> = Relationship::uuid;
}

/// PHP: `class Relationship extends ModelBinding`, bound as `{relationship}` by the API's
/// `relationships` resource.
impl RouteBinding for Relationship {
    const PARAMETER: &str = "relationship";
    const ID: Column<Self, i64> = Relationship::id;
}

impl Hooks for Relationship {
    async fn creating(relationship: &mut Draft<Self>) -> laravel::Result<()> {
        for column in [Relationship::contact_is, Relationship::of_contact] {
            if let Some(contact_id) = relationship.get(column) {
                touch_contact(*contact_id).await?;
            }
        }
        Ok(())
    }

    async fn updating(&mut self, _changes: &Changes<Self>) -> laravel::Result<()> {
        self.touch_contacts().await
    }

    async fn deleting(&self) -> laravel::Result<()> {
        self.touch_contacts().await
    }
}

impl Relationship {
    async fn touch_contacts(&self) -> laravel::Result<()> {
        touch_contact(self.contact_is).await?;
        touch_contact(self.of_contact).await
    }

    /// PHP's `reverseRelationship()`: the relationship of the account that runs the other way,
    /// from `of_contact` to `contact_is`, with the
    /// [reverse type](RelationshipType::reverse_relationship_type). `None` when either is missing.
    ///
    /// # Errors
    ///
    /// Fails when a query fails, or when the relationship's type is gone (PHP throws too).
    pub async fn reverse_relationship(&self) -> laravel::Result<Option<Self>> {
        let kind = RelationshipType::find_or_fail(self.relationship_type_id).await?;
        let Some(reverse_kind) = kind.reverse_relationship_type().await? else {
            return Ok(None);
        };
        Self::query()
            .filter(
                Self::in_account(self.account_id)
                    & Self::contact_is.eq(self.of_contact)
                    & Self::of_contact.eq(self.contact_is)
                    & Self::relationship_type_id.eq(reverse_kind.id),
            )
            .order_by(Self::id.asc())
            .first()
            .await
    }
}

/// The Contact methods that read its relationships.
impl Contact {
    /// PHP's `getRelationshipsByRelationshipTypeGroup($type)`: the contact's
    /// [`relationships`](Contact::relationships) whose type is in the group named `group_name`,
    /// such as `love`, with their type and its group loaded. `None` when the account has no group
    /// of that name.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn relationships_by_relationship_type_group(
        &self,
        group_name: &str,
    ) -> laravel::Result<Option<Vec<Relationship>>> {
        if RelationshipTypeGroup::find_by_name(self.account_id, group_name)
            .await?
            .is_none()
        {
            return Ok(None);
        }
        let relationships = Relationship::query()
            .filter(Relationship::contact_is.eq(self.id))
            .with(Relationship::relationship_type.with(RelationshipType::relationship_type_group))
            .order_by(Relationship::id.asc())
            .get()
            .await?;
        Ok(Some(
            relationships
                .into_iter()
                .filter(|relationship| {
                    relationship.relationship_type.relationship_type_group.name == group_name
                })
                .collect(),
        ))
    }

    /// PHP's `getRelatedRealContact()`: for a partial contact, the contact of its first
    /// relationship's `of_contact`, the real contact it was added to. `None` when there is none or
    /// it is trashed. PHP clears the `$with` eager loads, so this loads none.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn related_real_contact(&self) -> laravel::Result<Option<Contact>> {
        // PHP: `where('id', (select of_contact from relationships where ... limit 1))`.
        let Some(relationship) = Relationship::query()
            .filter(
                Relationship::in_account(self.account_id) & Relationship::contact_is.eq(self.id),
            )
            .order_by(Relationship::id.asc())
            .first()
            .await?
        else {
            return Ok(None);
        };
        Contact::query()
            .filter(
                Contact::in_account(self.account_id)
                    & Contact::id.eq(relationship.of_contact)
                    & Contact::not_trashed(),
            )
            .first()
            .await
    }
}
