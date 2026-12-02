//! The `auth:api` middleware of the `/api` routes, and the response a guest gets.
//!
//! The middleware asks the registered [`ApiAuthenticator`] for the request's user. This crate
//! registers [`NoTokens`], which authenticates nobody; the Passport guard (#139) replaces it with
//! `app.instance_as::<dyn ApiAuthenticator>(..)` and uses [`unauthenticated`] for its own
//! rejections, so both give PHP's response.

use async_trait::async_trait;
use laravel::http::{IntoResponse, Middleware, Next, Request, Response, StatusCode};
use serde_json::json;

/// The user an API request authenticates as. Handlers read it with
/// `request.extension::<ApiUser>()`.
#[derive(Clone, Debug, PartialEq, Eq)]
pub struct ApiUser {
    pub id: u64,
    pub account_id: u64,
    /// The user's locale, which `CheckLocale` uses when the request has no `?lang=`.
    pub locale: String,
}

/// Finds the user an API request authenticates as, such as by its bearer token.
#[async_trait]
pub trait ApiAuthenticator: Send + Sync {
    async fn user(&self, request: &Request) -> laravel::Result<Option<ApiUser>>;
}

/// Authenticates nobody, until the Passport guard replaces it.
pub struct NoTokens;

#[async_trait]
impl ApiAuthenticator for NoTokens {
    async fn user(&self, _request: &Request) -> laravel::Result<Option<ApiUser>> {
        Ok(None)
    }
}

/// `auth:api`: lets through requests the [`ApiAuthenticator`] finds a user for, and puts the
/// [`ApiUser`] in the request's extensions. Others get [`unauthenticated`].
#[derive(Clone, Copy, Debug, Default)]
pub struct AuthenticateApi;

impl Middleware for AuthenticateApi {
    async fn handle(&self, mut request: Request, next: Next) -> laravel::Result<Response> {
        let authenticator = laravel::resolve::<dyn ApiAuthenticator>().await?;
        match authenticator.user(&request).await? {
            Some(user) => {
                request.extensions_mut().insert(user);
                Ok(next.run(request).await)
            }
            None => Ok(unauthenticated(&request)),
        }
    }
}

/// What PHP answers a guest on an `auth:api` route: `401 {"message":"Unauthenticated."}` when
/// the request expects JSON, otherwise a `302` to `loginRedirect` (`/`), from
/// `App\Http\Middleware\Authenticate::redirectTo`.
pub fn unauthenticated(request: &Request) -> Response {
    if expects_json(request) {
        crate::json::response(401, &json!({ "message": "Unauthenticated." }))
    } else {
        redirect(&laravel::url::to("/"))
    }
}

/// A `302` to `url` with the body and `Content-Type` of Symfony's `RedirectResponse`.
fn redirect(url: &str) -> Response {
    let escaped = url
        .replace('&', "&amp;")
        .replace('"', "&quot;")
        .replace('\'', "&#039;")
        .replace('<', "&lt;")
        .replace('>', "&gt;");
    let body = format!(
        "<!DOCTYPE html>
<html>
    <head>
        <meta charset=\"UTF-8\" />
        <meta http-equiv=\"refresh\" content=\"0;url='{escaped}'\" />

        <title>Redirecting to {escaped}</title>
    </head>
    <body>
        Redirecting to <a href=\"{escaped}\">{escaped}</a>.
    </body>
</html>"
    );

    (
        StatusCode::FOUND,
        [
            ("location", url),
            ("content-type", "text/html; charset=utf-8"),
        ],
        body,
    )
        .into_response()
}

/// Laravel 9's `Request::expectsJson`: an XHR that accepts any type and isn't PJAX, or a request
/// whose preferred type is JSON. Unlike laravel-rust's `expects_json`, being an `api` route does
/// not count.
fn expects_json(request: &Request) -> bool {
    let accepts_anything = request
        .acceptable_types()
        .first()
        .is_none_or(|preferred| preferred == "*/*" || preferred == "*");
    // PHP compares the header loosely with `true`: any value but "" and "0" counts.
    let pjax = request
        .header("x-pjax")
        .is_some_and(|value| !value.is_empty() && value != "0");

    request.wants_json() || (request.ajax() && !pjax && accepts_anything)
}
