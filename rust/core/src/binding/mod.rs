//! Route model binding for account data: PHP's `ModelBinding`, `ModelBindingWithContact`,
//! `ModelBindingHasher` and `ModelBindingHasherWithContact` (`app/Models/ModelBinding*.php`).
//!
//! Laravel Rust's own binding (`post: Post`, or `Bound<Post>`) finds a row by its key alone, and
//! `#[model]` has no global scopes, so it would load another account's rows. A model that PHP
//! binds through one of the four bases implements [`RouteBinding`] instead, and handlers take it
//! as [`Bind<T>`]:
//!
//! ```ignore
//! impl AccountScoped for Debt {
//!     const ACCOUNT_ID: Column<Self, i64> = Debt::account_id;
//! }
//!
//! // PHP: `class Debt extends ModelBindingHasherWithContact`.
//! impl RouteBinding for Debt {
//!     const PARAMETER: &str = "debt";
//!     const ID: Column<Self, i64> = Debt::id;
//!     const HASHED: bool = true;
//!     const CONTACT_ID: Option<Column<Self, i64>> = Some(Debt::contact_id);
//! }
//!
//! // GET /people/{contact}/debts/{debt}
//! pub async fn show(Bind(debt): Bind<Debt>) -> Json<Debt> { .. }
//! ```
//!
//! [`Bind`] finds the row of the signed-in user's account ([`CurrentAccount`]) whose id is the
//! route parameter, decoded from its `h:…` hash when [`HASHED`](RouteBinding::HASHED), and whose
//! `contact_id` is the `{contact}` parameter's when [`CONTACT_ID`](RouteBinding::CONTACT_ID) is
//! set. Like PHP, it answers `404` for a guest, a missing `{contact}`, or no such row, and `500`
//! ([`DecodeIdError::WrongId`], PHP's `WrongIdException`) for a parameter that isn't a hash.
//!
//! # Tests
//!
//! Until the auth section registers [`CurrentAccount`], every [`Bind`] answers `500`. A feature
//! section's tests act as an account with [`testing::act_as_account`], PHP's `actingAs` for
//! route binding, after enabling the `testing` feature under `[dev-dependencies]` only:
//!
//! ```toml
//! [dev-dependencies]
//! monica-core = { workspace = true, features = ["testing"] }
//! ```
//!
//! ```ignore
//! use monica_core::binding::testing::act_as_account;
//!
//! #[laravel::test]
//! async fn a_debt_of_another_account_is_not_found(app: Application) {
//!     act_as_account(&app, account.id);
//!     app.get(&format!("/people/{contact}/debts/{debt}")).await.assert_not_found();
//! }
//! ```

#[cfg(any(test, feature = "testing"))]
pub mod testing;
#[cfg(test)]
mod tests;

use async_trait::async_trait;
use laravel::axum::extract::FromRequestParts;
use laravel::axum::http::request::Parts;
use laravel::db::Condition;
use laravel::model::{Column, ModelNotFound};

use crate::hashing::{DecodeIdError, IdHasher};
use crate::scoping::AccountScoped;

/// The signed-in user's account, which [`Bind`] scopes rows to.
///
/// The auth section registers it with `app.instance_as::<dyn CurrentAccount>(..)`; until then,
/// [`Bind`] fails with a `500` saying the contract isn't bound.
#[async_trait]
pub trait CurrentAccount: Send + Sync {
    /// The `account_id` of the request's user, or `None` for a guest.
    async fn account_id(&self, request: &Parts) -> laravel::Result<Option<i64>>;
}

/// A model that PHP binds to routes through one of the `ModelBinding*` bases.
pub trait RouteBinding: AccountScoped + Clone + Send + Sync + 'static {
    /// The route parameter that names the row, such as `"debt"` for `{debt}`.
    const PARAMETER: &'static str;

    /// The `id` column, which PHP's `getRouteKeyName()` names for every Monica model.
    const ID: Column<Self, i64>;

    /// `true` for `ModelBindingHasher` and `ModelBindingHasherWithContact`: the parameter is
    /// the id's `h:…` hash.
    const HASHED: bool = false;

    /// The `contact_id` column for `ModelBindingWithContact` and
    /// `ModelBindingHasherWithContact`: the row must belong to the `{contact}` parameter's
    /// contact.
    const CONTACT_ID: Option<Column<Self, i64>> = None;

    /// What PHP's global scopes add to the binding query, such as `Contact`'s
    /// [`not_trashed`](crate::db::SoftDeletes::not_trashed), since `#[model]` has none.
    fn route_scope() -> Option<Condition> {
        None
    }

    /// PHP's `hashID()` and the hashed models' `getRouteKey()`: the id's `h:…` hash, for links
    /// and API responses.
    fn hash_id(&self) -> String {
        IdHasher::from_config().encode_id(id_of(*Self::ID.get(self)))
    }
}

/// A handler argument that holds the [`RouteBinding`] model the route names. It dereferences to
/// the model.
#[derive(Debug, Clone)]
pub struct Bind<T>(pub T);

impl<T> std::ops::Deref for Bind<T> {
    type Target = T;

    fn deref(&self) -> &T {
        &self.0
    }
}

impl<T: RouteBinding, S: Send + Sync> FromRequestParts<S> for Bind<T> {
    type Rejection = laravel::Error;

    async fn from_request_parts(parts: &mut Parts, _state: &S) -> laravel::Result<Self> {
        find(parts).await.map(Self)
    }
}

/// The row [`Bind`] finds, for code outside a handler's arguments, such as middleware.
///
/// # Errors
///
/// `404` for a guest, a missing `{contact}`, an id that isn't a number, or no such row in the
/// user's account; `500` for a hashed parameter that isn't a hash, when the route has no
/// [`RouteBinding::PARAMETER`], or when the query fails.
pub async fn find<T: RouteBinding>(parts: &Parts) -> laravel::Result<T> {
    let route = parts
        .extensions
        .get::<laravel::routing::CurrentRoute>()
        .ok_or_else(|| laravel::Error::msg("route binding needs a matched route"))?;
    let value = route.param(T::PARAMETER).ok_or_else(|| {
        laravel::Error::msg(format!("the route has no `{{{}}}` parameter", T::PARAMETER))
    })?;
    let not_found = || {
        laravel::Error::from(ModelNotFound {
            model: T::META.name,
            key: Some(value.to_owned()),
        })
    };

    // PHP's `Auth::guest()` check returns null, which Laravel's binding turns into a 404.
    let account = laravel::resolve::<dyn CurrentAccount>().await?;
    let Some(account_id) = account.account_id(parts).await? else {
        return Err(not_found());
    };

    let hasher = IdHasher::from_config();
    let id = if T::HASHED {
        row_id(&hasher, value)?
    } else {
        // PHP compares the raw string with `id`, which matches no row unless it is the number.
        value.parse::<i64>().map_err(|_| not_found())?
    };

    let mut query = laravel::model::__query::<T>()
        .filter(T::in_account(account_id))
        .filter(T::ID.eq(id));
    if let Some(scope) = T::route_scope() {
        query = query.filter(scope);
    }
    if let Some(contact_id) = T::CONTACT_ID {
        // PHP reads the `{contact}` parameter that `RouteServiceProvider` already bound to a
        // contact of the user's account; null (no such parameter) returns null, a 404.
        let contact = route.param("contact").ok_or_else(not_found)?;
        query = query.filter(contact_id.eq(row_id(&hasher, contact)?));
    }

    query.first().await?.ok_or_else(not_found)
}

/// The row id a hashed parameter names. A hash of an id past `i64::MAX` names no row, a `404`.
fn row_id(hasher: &IdHasher, hash: &str) -> Result<i64, DecodeIdError> {
    let id = hasher.decode_id(hash)?;
    i64::try_from(id).map_err(|_| DecodeIdError::NoSuchId(u128::from(id)))
}

/// A row id as the hasher takes it. Ids are never negative.
fn id_of(id: i64) -> u64 {
    u64::try_from(id).unwrap_or_default()
}
