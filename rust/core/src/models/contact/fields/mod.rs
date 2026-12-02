//! A contact's ways of being reached: contact fields (email, phone, ...) of a
//! [`ContactFieldType`], postal [`Address`]es, and the [`ContactFieldLabel`]s both carry.

mod address;
mod contact_field;
mod contact_field_label;
mod contact_field_type;

pub use self::address::{Address, AddressContactFieldLabel};
pub use self::contact_field::{ContactField, ContactFieldContactFieldLabel};
pub use self::contact_field_label::ContactFieldLabel;
pub use self::contact_field_type::ContactFieldType;

use laravel::db::{self, Values, col};

/// PHP's `$touches = ['contact']`: after a contact field, an address or a relationship is saved
/// or deleted, Eloquent sets its contact's `updated_at` with a raw update through the relation,
/// which keeps Contact's `deleted_at` scope and fires no contact events.
///
/// The models call it from their hooks, so it runs just before their own write instead of just
/// after it.
pub(in crate::models) async fn touch_contact(contact_id: i64) -> laravel::Result<()> {
    db::table("contacts")
        .filter(col("id").eq(contact_id) & col("deleted_at").is_null())
        .update(Values::new().set("updated_at", laravel::now().timestamp()))
        .await?;
    Ok(())
}
