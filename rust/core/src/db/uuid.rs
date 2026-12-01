use std::future::Future;

use laravel::db::{self, Values};
use laravel::model::{Column, Model};

/// PHP's `HasUuid`: the first read of an empty `uuid` generates a version 4 uuid and saves it.
///
/// Rust can't intercept a field read, so read the uuid through [`ensure_uuid`](Self::ensure_uuid)
/// wherever PHP reads `$model->uuid`:
///
/// ```ignore
/// impl HasUuid for Contact {
///     const UUID: Column<Self, Option<String>> = Contact::uuid;
/// }
///
/// let uuid = contact.ensure_uuid().await?;
/// ```
pub trait HasUuid: Model {
    /// The nullable `uuid` column.
    const UUID: Column<Self, Option<String>>;

    /// Return the model's uuid. When it's `NULL` or empty, generate one, write it to the row
    /// without touching `updated_at` (PHP saves with `timestamps => false`) and without hooks or
    /// events, and keep it on the model.
    fn ensure_uuid(&mut self) -> impl Future<Output = laravel::Result<String>> + Send {
        async move {
            // PHP's `empty()` is also true for "0".
            if let Some(uuid) = Self::UUID
                .get(self)
                .as_deref()
                .filter(|uuid| !uuid.is_empty() && *uuid != "0")
            {
                return Ok(uuid.to_owned());
            }

            let uuid = laravel::str::uuid().to_string();
            let key = Self::META.key.get(self).clone();
            let table = match Self::META.connection {
                Some(connection) => db::connection(connection)?.table(Self::META.table),
                None => db::table(Self::META.table),
            };
            table
                .filter(db::col(Self::META.key.name()).eq(key))
                .update(Values::new().set(Self::UUID.name(), uuid.clone()))
                .await?;
            *Self::UUID.__get_mut(self) = Some(uuid.clone());

            Ok(uuid)
        }
    }
}
