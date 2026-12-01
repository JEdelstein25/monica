//! Account scoping: every account-owned row has an `account_id`, and a user only reads and writes
//! the rows of their own account, as PHP's `where('account_id', auth()->user()->account_id)`.

use laravel::db::Condition;
use laravel::model::{Column, Model};

/// A model whose rows belong to an account.
///
/// `#[model]` has no global scopes, so add [`in_account`](Self::in_account) to every query a user
/// can reach, with the account of the authenticated user:
///
/// ```ignore
/// impl AccountScoped for Contact {
///     const ACCOUNT_ID: Column<Self, i64> = Contact::account_id;
/// }
///
/// let contact = Contact::query()
///     .filter(Contact::in_account(user.account_id))
///     .find_or_fail(id)
///     .await?;
/// ```
///
/// A row of another account then answers `404`, as PHP's `findOrFail` does.
pub trait AccountScoped: Model {
    /// The `account_id` column.
    const ACCOUNT_ID: Column<Self, i64>;

    /// The rows of the account `account_id`.
    fn in_account(account_id: i64) -> Condition {
        Self::ACCOUNT_ID.eq(account_id)
    }

    /// Whether the model belongs to the account `account_id`.
    fn belongs_to_account(&self, account_id: i64) -> bool {
        *Self::ACCOUNT_ID.get(self) == account_id
    }
}
