//! A [`CurrentAccount`] for tests, so a feature section's HTTP tests can use [`Bind`](super::Bind)
//! before the auth section registers the real one. Only `cfg(test)` and the `testing` feature
//! compile it, so the shipped app can't call it.

use std::sync::Arc;

use async_trait::async_trait;
use laravel::Application;
use laravel::axum::http::request::Parts;

use super::CurrentAccount;

/// Every request belongs to this account, or to a guest for `None`.
struct FixedAccount(Option<i64>);

#[async_trait]
impl CurrentAccount for FixedAccount {
    async fn account_id(&self, _request: &Parts) -> laravel::Result<Option<i64>> {
        Ok(self.0)
    }
}

/// Make every later request of `app` belong to the account `account_id`, for route binding: PHP's
/// `actingAs($user)` as far as `Bind<T>` is concerned. It replaces any registered
/// [`CurrentAccount`], so call it before the requests it should affect.
pub fn act_as_account(app: &Application, account_id: i64) {
    app.swap_as::<dyn CurrentAccount>(Arc::new(FixedAccount(Some(account_id))));
}

/// Make every later request of `app` a guest's, for route binding.
pub fn act_as_guest(app: &Application) {
    app.swap_as::<dyn CurrentAccount>(Arc::new(FixedAccount(None)));
}
