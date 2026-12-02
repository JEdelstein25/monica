//! The `frontend` section of Monica: the Inertia root page and the props every page shares. Its
//! Vue app lives in `rust/resources/js`; pages go in `rust/resources/js/Pages/<Feature>/`.

pub mod lang;
mod shared;

use std::sync::Arc;

use laravel::container::Registrar;
use laravel::foundation::ApplicationBuilder;
use laravel::http::Redirect;
use laravel::inertia;
use monica_core::schedule::ScheduledEntries;

pub use lang::{trans, trans_choice};
pub use shared::{CurrentUser, Guest, HandleInertiaRequests, SharedUser, html_dir};

/// Add this section's routes, services, console commands, and scheduled entries.
///
/// `rust/app` calls this once at startup, in the order listed in `app::SECTIONS`.
pub fn register(app: &mut Registrar, _schedule: &mut ScheduledEntries) {
    app.discover(env!("CARGO_CRATE_NAME"));
    app.views()
        .namespace("frontend", laravel::embed!("resources/views"));
    app.instance_as::<dyn CurrentUser>(Arc::new(Guest));

    let version = std::env::var("APP_VERSION").unwrap_or_default();
    let support_email_address = std::env::var("SUPPORT_EMAIL_ADDRESS")
        .unwrap_or_else(|_| "support@monicahq.com".to_owned());
    // config('monica.check_version'): env('CHECK_VERSION', true), with the values Laravel's env()
    // turns into false, '' or null, plus '0', which PHP also reads as false.
    let check_version = std::env::var("CHECK_VERSION").map_or(true, |value| {
        !matches!(
            value.to_lowercase().as_str(),
            "false" | "(false)" | "" | "empty" | "(empty)" | "null" | "(null)" | "0"
        )
    });
    app.middleware().web(|web| {
        web.append(inertia::middleware(HandleInertiaRequests {
            version,
            support_email_address,
            check_version,
        }));
    });

    // A page that only shows the layout, for checking the shell until feature sections add
    // theirs. `/shell/stub/flash` sets a `success` flash, as Monica's controllers do with
    // `redirect()->with('success', ...)`, and redirects to it.
    if !app.config().app.env.is_production() {
        app.routing().web(|route| {
            route.inertia("/shell/stub", "Shell/Stub");
            route.get("/shell/stub/flash", flash_on_stub);
        });
    }
}

async fn flash_on_stub() -> Redirect {
    Redirect::to("/shell/stub").with("success", "This message was flashed before the redirect.")
}

/// Set this section's application-wide builder config, such as the session guard (`with_auth`)
/// or a mailer (`with_config`), and return the builder.
///
/// `rust/app` calls this once while it builds the application, before any section's `register`,
/// in the order listed in `app::SECTIONS`.
pub fn configure(app: ApplicationBuilder) -> ApplicationBuilder {
    app
}
