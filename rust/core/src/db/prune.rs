use std::future::Future;

use laravel::db::Builder;
use laravel::model::Model;
use laravel::stream::TryStreamExt;

/// PHP's `Prunable`: [`prune`] deletes the rows [`prunable`](Self::prunable) selects, as the
/// daily `model:prune` command does.
///
/// ```ignore
/// impl Prunable for Contact {
///     fn prunable() -> Builder<Self> {
///         Contact::query().filter(Contact::deleted_at.le(laravel::now().minus(1.week()).timestamp()))
///     }
///
///     async fn pruning(&self) -> laravel::Result<()> {
///         self.delete_avatars(true).await
///     }
/// }
///
/// schedule.add("model:prune", "0 0 * * *", || async { prune::<Contact>().await.map(drop) });
/// ```
///
/// The query sees soft-deleted rows, as PHP's `withTrashed()` prune query does, because
/// `#[model]` has no global scopes.
pub trait Prunable: Model {
    /// The rows to delete.
    fn prunable() -> Builder<Self>;

    /// Runs before each row is deleted, such as to remove the files it owns.
    fn pruning(&self) -> impl Future<Output = laravel::Result<()>> + Send {
        async { Ok(()) }
    }
}

/// Delete every row of [`Prunable::prunable`], 1000 at a time as PHP's `model:prune` does,
/// calling [`Prunable::pruning`] first and dispatching `Deleted` for each. Returns how many rows
/// were deleted.
///
/// # Errors
///
/// Fails when a query, a `pruning` call, or a `Deleted` listener fails. Rows deleted before the
/// failure stay deleted.
pub async fn prune<M: Prunable>() -> laravel::Result<u64> {
    let mut pages = M::prunable().chunk_by_id(1000);
    let mut deleted = 0;
    while let Some(models) = pages.try_next().await? {
        for model in models {
            model.pruning().await?;
            laravel::model::__delete(model).await?;
            deleted += 1;
        }
    }
    Ok(deleted)
}
