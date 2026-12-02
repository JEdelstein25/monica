//! Models from PHP's `App\Models\Relationship` namespace: how two contacts are related.
//!
//! A [`Relationship`] says that its `contact_is` contact is the [`RelationshipType`] (such as
//! `uncle`) of its `of_contact` contact. Each type belongs to a [`RelationshipTypeGroup`] (such as
//! `family`), and names its reverse type (`nephew`), whose relationship runs the other way.
//! `Account::populateRelationshipType*` writes an account's default types and groups.

// `models/relationship/relationship.rs` mirrors PHP's `Relationship/Relationship.php`.
#[allow(clippy::module_inception)]
mod relationship;
mod relationship_type;
mod relationship_type_group;
#[cfg(test)]
mod tests;

pub use self::relationship::Relationship;
pub use self::relationship_type::RelationshipType;
pub use self::relationship_type_group::RelationshipTypeGroup;
