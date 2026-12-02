//! The `api` section of Monica: the `/api` routes and the pieces every API route shares.
//!
//! - [`auth`]: the `auth:api` middleware and PHP's response to a guest.
//! - [`respond`]: `JsonRespondController`'s responses and the API error codes.
//! - [`resource`]: `JsonResource`'s `data` wrapper and the paginated [`resource::Collection`].
//! - [`json`]: bodies encoded as PHP's `json_encode` writes them.
//! - [`date`]: timestamps and dates in the formats of [`config::Api`].
//! - [`controller`]: `ApiController`'s parameters and `GET /api`.

pub mod auth;
pub mod config;
pub mod controller;
pub mod date;
pub mod json;
pub mod resource;
pub mod respond;

use std::sync::Arc;

use laravel::container::Registrar;
use laravel::foundation::ApplicationBuilder;
use monica_core::schedule::ScheduledEntries;

use crate::auth::{ApiAuthenticator, AuthenticateApi, NoTokens};

/// Add this section's routes, services, console commands, and scheduled entries.
///
/// `rust/app` calls this once at startup, in the order listed in `app::SECTIONS`.
pub fn register(app: &mut Registrar, _schedule: &mut ScheduledEntries) {
    app.discover(env!("CARGO_CRATE_NAME"));
    app.instance_as::<dyn ApiAuthenticator>(Arc::new(NoTokens));

    app.routing().api(|route| {
        route.middleware(AuthenticateApi).group(|route| {
            route.get("/", controller::success);
            // A stand-in until the contacts task (#145) replaces it, so a guest's
            // `GET /api/contacts` already gets PHP's 401 or redirect.
            route.get("/contacts", controller::not_ported);
        });
    });
}

/// Set this section's application-wide builder config, such as the session guard (`with_auth`)
/// or a mailer (`with_config`), and return the builder.
///
/// `rust/app` calls this once while it builds the application, before any section's `register`,
/// in the order listed in `app::SECTIONS`.
pub fn configure(app: ApplicationBuilder) -> ApplicationBuilder {
    app
}
