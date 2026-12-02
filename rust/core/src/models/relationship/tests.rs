//! Ports of `tests/Unit/Models/RelationshipTest.php`, `RelationshipTypeTest.php`,
//! `RelationshipTypeGroupTest.php` and the relationship cases of `ContactTest.php`, against
//! `monica_test`.

use std::sync::OnceLock;

use laravel::model::{Relation, create};
use laravel::testing::prelude::*;
use laravel::time::ToSpan;
use serde_json::Value;

use crate::db::{HasUuid, SoftDeletes};
use crate::models::tests::{account, app, contact, delete_account};
use crate::models::{
    Account, Contact, Gender, Relationship, RelationshipType, RelationshipTypeGroup,
};
use crate::scoping::AccountScoped;

/// PHP's `trans($key, $replace)` in `en`, over `rust/lang/en.json` (monica-frontend's `lang`
/// reads the same file, but core can't depend on it).
fn trans(key: &str, replace: &[(&str, &str)]) -> String {
    static EN: OnceLock<Value> = OnceLock::new();
    let en = EN.get_or_init(|| {
        serde_json::from_str(include_str!("../../../../lang/en.json")).expect("valid JSON")
    });
    let (group, item) = key.split_once('.').expect("a group key");
    let Some(line) = en[group][item].as_str() else {
        return key.to_owned();
    };
    replace.iter().fold(line.to_owned(), |line, (name, value)| {
        line.replace(&format!(":{name}"), value)
    })
}

async fn group(account_id: i64, name: &str) -> laravel::Result<RelationshipTypeGroup> {
    create!(RelationshipTypeGroup { account_id, name }).await
}

async fn kind(
    account_id: i64,
    group_id: i64,
    name: &str,
    reverse: &str,
) -> laravel::Result<RelationshipType> {
    create!(RelationshipType {
        account_id,
        relationship_type_group_id: group_id,
        name,
        name_reverse_relationship: reverse,
    })
    .await
}

async fn relate(
    account_id: i64,
    kind: &RelationshipType,
    contact_is: &Contact,
    of_contact: &Contact,
) -> laravel::Result<Relationship> {
    create!(Relationship {
        account_id,
        relationship_type_id: kind.id,
        contact_is: contact_is.id,
        of_contact: of_contact.id,
    })
    .await
}

#[laravel::test(app = app)]
async fn a_relationship_belongs_to_its_contacts_and_type(app: Application) -> laravel::Result<()> {
    let account_id = account().await?;
    let family = group(account_id, "family").await?;
    let uncle = kind(account_id, family.id, "uncle", "nephew").await?;
    let mark = contact(account_id, "Mark").await?;
    let tom = contact(account_id, "Tom").await?;

    // $touches: creating a relationship sets both contacts' updated_at.
    app.freeze_second();
    app.travel(1.hour());
    let mut relationship = relate(account_id, &uncle, &mark, &tom).await?;
    for id in [mark.id, tom.id] {
        let touched = Contact::find_or_fail(id).await?;
        assert_eq!(touched.updated_at, Some(laravel::now().timestamp()));
    }

    let loaded = Relationship::query()
        .filter(Relationship::in_account(account_id))
        .with((
            Relationship::contact_is_contact,
            Relationship::of_contact_contact,
            Relationship::relationship_type.with(RelationshipType::relationship_type_group),
        ))
        .find_or_fail(relationship.id)
        .await?;
    assert_eq!(loaded.contact_is_contact.id, mark.id);
    assert_eq!(loaded.of_contact_contact.id, tom.id);
    assert_eq!(loaded.relationship_type.id, uncle.id);
    assert_eq!(
        loaded.relationship_type.relationship_type_group.id,
        family.id
    );
    assert!(!loaded.relationship_type.delible);

    // The `account` relations (it_belongs_to_an_account in the three PHP tests) and Account's
    // `relationships`, `relationshipTypes` and `relationshipTypeGroups`.
    let loaded = Relationship::query()
        .with((
            Relationship::account,
            Relationship::relationship_type.with((
                RelationshipType::account,
                RelationshipType::relationship_type_group.with(RelationshipTypeGroup::account),
            )),
        ))
        .find_or_fail(relationship.id)
        .await?;
    assert_eq!(loaded.account.id, account_id);
    assert_eq!(loaded.relationship_type.account.id, account_id);
    assert_eq!(
        loaded.relationship_type.relationship_type_group.account.id,
        account_id
    );
    let account = Account::query()
        .with((
            Account::relationships,
            Account::relationship_types,
            Account::relationship_type_groups,
        ))
        .find_or_fail(account_id)
        .await?;
    assert_eq!(
        account
            .relationships
            .iter()
            .map(|r| r.id)
            .collect::<Vec<_>>(),
        [relationship.id]
    );
    assert_eq!(
        account
            .relationship_types
            .iter()
            .map(|t| t.id)
            .collect::<Vec<_>>(),
        [uncle.id]
    );
    assert_eq!(
        account
            .relationship_type_groups
            .iter()
            .map(|g| g.id)
            .collect::<Vec<_>>(),
        [family.id]
    );

    // HasUuid.
    assert_eq!(relationship.uuid, None);
    let uuid = relationship.ensure_uuid().await?;
    assert_eq!(
        Relationship::find_or_fail(relationship.id).await?.uuid,
        Some(uuid)
    );

    // Contact::relationships (ContactTest::it_has_many_relationships).
    let mark = Contact::query()
        .with(Contact::relationships)
        .find_or_fail(mark.id)
        .await?;
    assert_eq!(
        mark.relationships.iter().map(|r| r.id).collect::<Vec<_>>(),
        [relationship.id]
    );
    let tom = Contact::query()
        .with(Contact::relationships)
        .find_or_fail(tom.id)
        .await?;
    assert!(tom.relationships.is_empty());

    delete_account(account_id).await
}

#[laravel::test(app = app)]
async fn reverse_relationships_and_types() -> laravel::Result<()> {
    let account_id = account().await?;
    let other_account = account().await?;
    let family = group(account_id, "family").await?;
    let uncle = kind(account_id, family.id, "uncle", "nephew").await?;
    let nephew = kind(account_id, family.id, "nephew", "uncle").await?;
    let lonely = kind(account_id, family.id, "godfather", "godson").await?;
    // Another account's `godson` and a differently cased `Godson` aren't the reverse.
    let other_family = group(other_account, "family").await?;
    kind(other_account, other_family.id, "godson", "godfather").await?;
    kind(account_id, family.id, "Godson", "godfather").await?;

    let a = contact(account_id, "A").await?;
    let b = contact(account_id, "B").await?;
    let a_uncle_of_b = relate(account_id, &uncle, &a, &b).await?;
    let b_nephew_of_a = relate(account_id, &nephew, &b, &a).await?;
    let a_godfather_of_b = relate(account_id, &lonely, &a, &b).await?;

    // RelationshipTypeTest::it_gets_the_reverse_relationship_type.
    let reverse = uncle.reverse_relationship_type().await?.expect("nephew");
    assert_eq!(reverse.id, nephew.id);
    let back = reverse.reverse_relationship_type().await?.expect("uncle");
    assert_eq!(back.id, uncle.id);
    assert!(lonely.reverse_relationship_type().await?.is_none());

    // RelationshipTest::it_gets_the_reverse_relationship and it_not_gets_the_reverse_relationship.
    let reverse = a_uncle_of_b.reverse_relationship().await?.expect("reverse");
    assert_eq!(reverse.id, b_nephew_of_a.id);
    let back = reverse.reverse_relationship().await?.expect("reverse");
    assert_eq!(back.id, a_uncle_of_b.id);
    assert!(a_godfather_of_b.reverse_relationship().await?.is_none());

    // Account::getRelationshipTypeByType and getRelationshipTypeGroupByType.
    let account = Account::find_or_fail(account_id).await?;
    assert_eq!(
        account
            .relationship_type_by_type("nephew")
            .await?
            .map(|t| t.id),
        Some(nephew.id)
    );
    assert!(account.relationship_type_by_type("godson").await?.is_none());
    assert_eq!(
        account
            .relationship_type_group_by_type("family")
            .await?
            .map(|g| g.id),
        Some(family.id)
    );
    assert!(
        account
            .relationship_type_group_by_type("Family")
            .await?
            .is_none()
    );

    delete_account(other_account).await?;
    delete_account(account_id).await
}

#[laravel::test(app = app)]
async fn localized_names_match_php() -> laravel::Result<()> {
    let account_id = account().await?;
    let family = group(account_id, "family").await?;
    let uncle = kind(account_id, family.id, "uncle", "nephew").await?;
    let partner = kind(account_id, family.id, "partner", "partner").await?;
    let unknown = kind(account_id, family.id, "nope", "nope").await?;
    let name = Some("Mark Twain");
    let u = Gender::UNKNOWN;
    let f = Gender::FEMALE;

    // RelationshipTypeTest's cases.
    assert_eq!(uncle.localized_name(trans, u, None, false, None), "uncle");
    assert_eq!(uncle.localized_name(trans, u, None, false, Some(f)), "aunt");
    assert_eq!(
        uncle.localized_name(trans, u, name, false, Some(Gender::MALE)),
        "Mark Twain’s uncle"
    );
    assert_eq!(
        uncle.localized_name(trans, u, name, false, Some(f)),
        "Mark Twain’s aunt"
    );
    assert_eq!(
        uncle.localized_name(trans, u, name, true, None),
        "Mark Twain’s uncle/aunt"
    );
    assert_eq!(
        partner.localized_name(trans, u, name, true, None),
        "Mark Twain’s significant other"
    );

    // From the PHP app (tinker): an account whose default gender is female puts the female
    // line first, and the default gender applies when none is given.
    assert_eq!(
        uncle.localized_name(trans, f, name, true, None),
        "Mark Twain’s aunt/uncle"
    );
    assert_eq!(uncle.localized_name(trans, f, None, false, None), "aunt");
    // A type without lines gives its keys, with the `_with_name` fallback's `:name` kept.
    assert_eq!(
        unknown.localized_name(trans, u, None, false, None),
        "app.relationship_type_nope"
    );
    assert_eq!(
        unknown.localized_name(trans, u, name, false, None),
        "app.relationship_type_nope_with_name"
    );

    delete_account(account_id).await
}

#[laravel::test(app = app)]
async fn contact_relationship_methods() -> laravel::Result<()> {
    let account_id = account().await?;
    let friends = group(account_id, "friend").await?;
    let family = group(account_id, "family").await?;
    let friend = kind(account_id, friends.id, "friend", "friend").await?;
    let uncle = kind(account_id, family.id, "uncle", "nephew").await?;
    let c = contact(account_id, "Contact").await?;
    let related = contact(account_id, "Related").await?;
    let other = contact(account_id, "Other").await?;
    relate(account_id, &friend, &c, &related).await?;
    relate(account_id, &friend, &c, &other).await?;
    relate(account_id, &uncle, &c, &other).await?;

    // ContactTest::it_gets_related_relationships_of_a_certain_relationshiptype_group_name.
    let found = c
        .relationships_by_relationship_type_group("friend")
        .await?
        .expect("a friend group");
    assert_eq!(found.len(), 2);
    assert!(
        found
            .iter()
            .all(|r| r.relationship_type.relationship_type_group.name == "friend")
    );
    assert!(
        c.relationships_by_relationship_type_group("love")
            .await?
            .is_none()
    );

    // ContactTest::it_fetches_the_partial_contact_who_belongs_to_a_real_contact.
    let partial = create!(Contact {
        account_id,
        first_name: "Kid",
        is_partial: true,
        default_avatar_color: "#fdb660",
    })
    .await?;
    relate(account_id, &uncle, &partial, &related).await?;
    assert_eq!(
        partial.related_real_contact().await?.map(|c| c.id),
        Some(related.id)
    );
    assert!(related.related_real_contact().await?.is_none());
    let mut related = related;
    related.soft_delete().await?;
    assert!(partial.related_real_contact().await?.is_none());

    // siblingContacts: the same account and address book, without trashed contacts.
    let other_account = account().await?;
    contact(other_account, "Stranger").await?;
    let siblings = c
        .sibling_contacts()
        .order_by(Contact::id.asc())
        .get()
        .await?
        .into_iter()
        .map(|c| c.id)
        .collect::<Vec<_>>();
    assert_eq!(siblings, [c.id, other.id, partial.id]);

    delete_account(other_account).await?;
    delete_account(account_id).await
}
