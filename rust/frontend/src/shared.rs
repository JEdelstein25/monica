//! The props every Inertia page shares, from Monica 4.x's `layouts.skeleton` (`window.Laravel`,
//! `data-account-id`, and the `success` and `status` session flashes).

use async_trait::async_trait;
use laravel::http::Request;
use laravel::inertia::{self, Props, RootPage, props};
use laravel::view::Html;
use serde::Serialize;
use serde_json::json;

/// The signed-in user as every page sees it.
#[derive(Clone, Debug, Serialize)]
pub struct SharedUser {
    pub id: i64,
    #[serde(skip)]
    pub account_id: i64,
    /// The full name, as `User::name` returns it in Monica 4.x.
    pub name: String,
    #[serde(skip)]
    pub locale: String,
    pub timezone: Option<String>,
    pub profile_active_tab: String,
}

/// Finds the signed-in user for the shared props.
///
/// The frontend section registers [`Guest`], so every page renders as a guest's until the
/// sign-in section replaces it with `app.instance_as::<dyn CurrentUser>(...)` in its `register`,
/// which runs after the frontend's.
#[async_trait]
pub trait CurrentUser: Send + Sync {
    async fn user(&self, request: &Request) -> laravel::Result<Option<SharedUser>>;
}

/// No one is signed in.
pub struct Guest;

#[async_trait]
impl CurrentUser for Guest {
    async fn user(&self, _request: &Request) -> laravel::Result<Option<SharedUser>> {
        Ok(None)
    }
}

#[laravel::query]
struct LocaleQuery {
    lang: Option<String>,
}

/// The locale for a request, as Monica 4.x's `CheckLocale` middleware picks it: `?lang=`, then
/// the user's locale, then `en`.
async fn locale(request: &Request, user: Option<&SharedUser>) -> laravel::Result<String> {
    let query: LocaleQuery = request.query().await?;
    Ok(query
        .lang
        .or_else(|| user.map(|user| user.locale.clone()))
        .unwrap_or_else(|| "en".to_owned()))
}

/// `rtl` for right-to-left languages, otherwise `ltr`, as `LocaleHelper::getDirection` decides
/// from the locale's language (`ar` for `ar-SA` or `ar_SA`).
pub fn html_dir(locale: &str) -> &'static str {
    let lang = locale
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_lowercase();
    match lang.as_str() {
        "ar" | "arc" | "dv" | "fa" | "ha" | "he" | "khw" | "ks" | "ku" | "ps" | "ur" | "yi" => {
            "rtl"
        }
        _ => "ltr",
    }
}

/// Shares Monica's props with every page and renders the root view `frontend::app`.
pub struct HandleInertiaRequests {
    /// Monica's version, from `APP_VERSION` at startup, as `config('monica.app_version')`.
    pub version: String,
}

impl inertia::Middleware for HandleInertiaRequests {
    fn root_view(&self, page: &RootPage<'_>) -> laravel::Result<Html> {
        page.view("frontend::app").render()
    }

    async fn share(&self, request: &Request) -> laravel::Result<Props> {
        let user = laravel::resolve::<dyn CurrentUser>()
            .await?
            .user(request)
            .await?;
        let locale = locale(request, user.as_ref()).await?;
        let session = request.session()?;

        Ok(props! {
            auth => json!({
                "user": user,
                "account_id": user.as_ref().map(|user| user.account_id),
            }),
            htmldir => html_dir(&locale),
            locale,
            env => laravel::config().app.env.as_str(),
            version => &self.version,
            flash => json!({
                "success": session.get::<String>("success"),
                "status": session.get::<String>("status"),
            }),
        })
    }
}
