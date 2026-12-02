//! PHP's `App\Helpers\StorageHelper`: how much an account stores, and its limit.
//!
//! `StorageHelper::disk` has no port: Rust code takes a disk from `laravel::storage` directly.

use laravel::db;

/// `StorageHelper::getAccountStorageSize`: the bytes of the account's documents and photos.
///
/// # Errors
///
/// Fails when the query fails.
pub async fn account_storage_size(account_id: i64) -> laravel::Result<i64> {
    let size = db::query!(
        "SELECT CAST((SELECT COALESCE(SUM(filesize), 0) FROM documents WHERE account_id = {account_id})
            + (SELECT COALESCE(SUM(filesize), 0) FROM photos WHERE account_id = {account_id}) AS SIGNED)"
    )
    .scalar::<i64>()
    .await?;
    Ok(size.unwrap_or(0))
}

/// `StorageHelper::hasReachedAccountStorageLimit`: whether the account stores more than
/// `max_storage_size` megabytes (`monica.max_storage_size`, `DEFAULT_MAX_STORAGE_SIZE`), when
/// `requires_subscription` (`monica.requires_subscription`, `REQUIRES_SUBSCRIPTION`).
///
/// # Errors
///
/// Fails when the query fails.
pub async fn has_reached_account_storage_limit(
    account_id: i64,
    requires_subscription: bool,
    max_storage_size: f64,
) -> laravel::Result<bool> {
    if !requires_subscription {
        return Ok(false);
    }
    let size = account_storage_size(account_id).await?;
    Ok(size as f64 > max_storage_size * 1_000_000.0)
}

#[cfg(test)]
mod tests {
    use laravel::db::{self, values};
    use laravel::testing::prelude::*;

    use super::*;

    fn app() -> Application {
        let mut builder = Application::configure().for_testing(env!("CARGO_MANIFEST_DIR"));
        for (key, default) in [
            ("DB_TEST_HOST", "127.0.0.1"),
            ("DB_TEST_PORT", "3306"),
            ("DB_TEST_DATABASE", "monica_test"),
            ("DB_TEST_USERNAME", "monica"),
            ("DB_TEST_PASSWORD", "monica"),
        ] {
            if std::env::var_os(key).is_none() {
                builder = builder.with_env(key, default);
            }
        }
        builder.with_config(crate::db::configure_testing).create()
    }

    async fn add_document(account_id: i64, contact_id: i64, filesize: i64) -> laravel::Result<()> {
        db::table("documents")
            .insert(values! {
                account_id: account_id,
                contact_id: contact_id,
                original_filename: "a.pdf",
                new_filename: "a.pdf",
                filesize: filesize,
            })
            .await?;
        Ok(())
    }

    async fn add_photo(account_id: i64, filesize: i64) -> laravel::Result<()> {
        db::table("photos")
            .insert(values! {
                account_id: account_id,
                original_filename: "a.jpg",
                new_filename: "a.jpg",
                filesize: filesize,
            })
            .await?;
        Ok(())
    }

    /// tests/Unit/Helpers/StorageHelperTest.php, on a fresh account it deletes afterwards.
    #[laravel::test(app = app)]
    async fn sums_documents_and_photos_and_checks_the_limit() -> laravel::Result<()> {
        let account_id = db::table("accounts")
            .insert_get_id(values! { api_key: "storage-helper-test" }, "id")
            .await?;
        let contact_id = db::table("contacts")
            .insert_get_id(
                values! { account_id: account_id, first_name: "Storage", default_avatar_color: "#fff" },
                "id",
            )
            .await?;
        let result = async {
            add_document(account_id, contact_id, 1_000_000).await?;
            assert_eq!(account_storage_size(account_id).await?, 1_000_000);
            assert!(has_reached_account_storage_limit(account_id, true, 0.1).await?);
            assert!(!has_reached_account_storage_limit(account_id, true, 1.0).await?);
            add_photo(account_id, 1_000_000).await?;
            assert_eq!(account_storage_size(account_id).await?, 2_000_000);
            assert!(!has_reached_account_storage_limit(account_id, true, 2.0).await?);
            assert!(has_reached_account_storage_limit(account_id, true, 1.0).await?);
            assert!(!has_reached_account_storage_limit(account_id, false, 1.0).await?);
            // Another account's files don't count.
            assert_eq!(account_storage_size(account_id + 1_000_000).await?, 0);
            laravel::Result::Ok(())
        }
        .await;
        db::query!("DELETE FROM documents WHERE account_id = {account_id}")
            .update()
            .await?;
        db::query!("DELETE FROM photos WHERE account_id = {account_id}")
            .update()
            .await?;
        db::query!("DELETE FROM contacts WHERE account_id = {account_id}")
            .update()
            .await?;
        db::query!("DELETE FROM accounts WHERE id = {account_id}")
            .update()
            .await?;
        result
    }
}
