use std::future::Future;

use laravel::db::Condition;
use laravel::model::{Column, Model, UpdateBuilder};
use laravel::time::Timestamp;

/// PHP's `SoftDeletes`: deleting sets `deleted_at` instead of removing the row.
///
/// `#[model]` has no soft deletes and no global scopes, so queries see trashed rows unless they
/// filter with [`not_trashed`](Self::not_trashed), and `delete()` still removes the row (PHP's
/// `forceDelete`). Implement it by naming the column:
///
/// ```ignore
/// impl SoftDeletes for Contact {
///     const DELETED_AT: Column<Self, Option<Timestamp>> = Contact::deleted_at;
/// }
///
/// let contacts = Contact::query().filter(Contact::not_trashed()).get().await?;
/// contact.soft_delete().await?;
/// ```
///
/// [`soft_delete`](Self::soft_delete) and [`restore`](Self::restore) are model updates: they set
/// `updated_at` as PHP does, and run the `updating` hook and dispatch `Updated`, where PHP fires
/// `deleting`/`deleted` and `restoring`/`restored`.
pub trait SoftDeletes: Model {
    /// The nullable `deleted_at` column.
    const DELETED_AT: Column<Self, Option<Timestamp>>;

    /// Rows that aren't soft-deleted: PHP's default scope.
    fn not_trashed() -> Condition {
        Self::DELETED_AT.is_null()
    }

    /// Only soft-deleted rows: PHP's `onlyTrashed()`.
    fn only_trashed() -> Condition {
        Self::DELETED_AT.is_not_null()
    }

    /// Whether the model is soft-deleted: PHP's `trashed()`.
    fn is_trashed(&self) -> bool {
        Self::DELETED_AT.get(self).is_some()
    }

    /// Set `deleted_at` and `updated_at` to now.
    fn soft_delete(&mut self) -> impl Future<Output = laravel::Result<()>> + Send {
        UpdateBuilder::new(self)
            .set(Self::DELETED_AT, laravel::now())
            .into_future()
    }

    /// Clear `deleted_at`.
    fn restore(&mut self) -> impl Future<Output = laravel::Result<()>> + Send {
        UpdateBuilder::new(self)
            .set(Self::DELETED_AT, None::<Timestamp>)
            .into_future()
    }
}
