//! The props every Inertia page shares, from Monica 4.x's `layouts.skeleton` (`window.Laravel`,
//! `data-account-id`, and the `success` and `status` session flashes).

use async_trait::async_trait;
use laravel::db;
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
    /// `users.name_order`, such as `firstname_lastname`. Pages get it as `form_name_order`.
    #[serde(skip)]
    pub name_order: String,
}

/// `FormHelper::getNameOrderForForms`: `lastname` when the user's name order starts with the last
/// name (or the nickname, then the last name), otherwise `firstname`. The contact forms and the
/// header search ask for that name first.
fn form_name_order(name_order: &str) -> &'static str {
    match name_order {
        "lastname_firstname"
        | "lastname_firstname_nickname"
        | "lastname_nickname_firstname"
        | "nickname_lastname_firstname" => "lastname",
        _ => "firstname",
    }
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

/// The columns of `instances` that the footer's new-version notice reads.
#[derive(db::FromRow)]
struct Instance {
    latest_version: Option<String>,
    latest_release_notes: Option<String>,
    number_of_versions_since_current_version: Option<i32>,
}

/// Whether `latest` is a newer version than `current`, as `version_compare($latest, $current) > 0`
/// decides for Monica's `x.y.z` versions: part by part as numbers, and a version with more parts
/// is newer than its prefix (`1.0.1` > `1.0`).
fn is_newer(latest: &str, current: &str) -> bool {
    let parts = |version: &str| {
        version
            .split('.')
            .map(|part| part.parse::<u64>().unwrap_or(0))
            .collect::<Vec<_>>()
    };
    !latest.is_empty() && parts(latest) > parts(current)
}

/// Shares Monica's props with every page and renders the root view `frontend::app`.
pub struct HandleInertiaRequests {
    /// Monica's version, from `APP_VERSION` at startup, as `config('monica.app_version')`.
    pub version: String,
    /// `config('monica.support_email_address')`, the footer's "Send us an email" address.
    pub support_email_address: String,
    /// `config('monica.check_version')`: whether the footer offers a newer version.
    pub check_version: bool,
}

impl HandleInertiaRequests {
    /// The newer release the footer offers, as `partials/check` reads it from `Instance::first()`:
    /// only when the version check is on, this instance knows its version, and `instances` has a
    /// newer one.
    async fn new_version(&self) -> laravel::Result<Option<serde_json::Value>> {
        if !self.check_version || self.version.is_empty() {
            return Ok(None);
        }
        let Some(instance) = db::table("instances").first::<Instance>().await? else {
            return Ok(None);
        };
        let latest = instance.latest_version.unwrap_or_default();
        Ok(is_newer(&latest, &self.version).then(|| {
            json!({
                "latest_version": latest,
                "releases_behind": instance.number_of_versions_since_current_version.unwrap_or(0),
                "release_notes": instance.latest_release_notes.unwrap_or_default(),
            })
        }))
    }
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
        let shared_user = user.as_ref().map(|user| {
            let mut shared = json!(user);
            shared["form_name_order"] = json!(form_name_order(&user.name_order));
            shared
        });

        Ok(props! {
            auth => json!({
                "user": shared_user,
                "account_id": user.as_ref().map(|user| user.account_id),
            }),
            htmldir => html_dir(&locale),
            locale,
            env => laravel::config().app.env.as_str(),
            version => &self.version,
            support_email_address => &self.support_email_address,
            new_version => self.new_version().await?,
            flash => json!({
                "success": session.get::<String>("success"),
                "status": session.get::<String>("status"),
            }),
        })
    }
}

#[cfg(test)]
mod tests {
    use super::is_newer;

    #[test]
    fn is_newer_compares_versions_as_version_compare_does() {
        assert!(is_newer("4.10.0", "4.9.3"));
        assert!(is_newer("1.0.1", "1.0"));
        assert!(!is_newer("1.0", "1.0.0"));
        assert!(!is_newer("2.17.0", "2.17.0"));
        assert!(!is_newer("", "2.17.0"));
    }
}
