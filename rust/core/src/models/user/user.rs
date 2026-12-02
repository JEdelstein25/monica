use laravel::auth::RememberToken;
use laravel::db::{self, Builder, col};
use laravel::hash::PasswordHash;
use laravel::model::{BelongsTo, BelongsToMany, Column, HasMany, model, update};
use laravel::time::Timestamp;
use laravel::time::civil::Date;
use laravel::time::tz::TimeZone;

use crate::db::HasUuid;
use crate::models::settings::{Currency, Term, TermUser};
use crate::models::user::RecoveryCode;
use crate::models::{Account, Contact};
use crate::scoping::AccountScoped;

/// The orders a user can show contact names in (`users.name_order`): PHP's `User::NAMES_ORDER`.
pub const NAMES_ORDER: [&str; 10] = [
    "firstname_lastname",
    "lastname_firstname",
    "firstname_lastname_nickname",
    "firstname_nickname_lastname",
    "lastname_firstname_nickname",
    "lastname_nickname_firstname",
    "nickname_firstname_lastname",
    "nickname_lastname_firstname",
    "nickname_bracketed_firstname_lastname",
    "nickname",
];

/// A row of `users`: PHP's `App\Models\User\User`.
///
/// `password`, `remember_token` and `google2fa_secret` are hidden from JSON, as PHP's `$hidden`.
/// PHP eager-loads `account` with every user (`$with`); chain [`with_defaults`](Self::with_defaults)
/// for the same. Read the uuid with [`HasUuid::ensure_uuid`].
#[model(table = "users")]
pub struct User {
    pub id: i64,
    pub uuid: Option<String>,
    pub first_name: String,
    pub last_name: String,
    pub email: String,
    pub me_contact_id: Option<i64>,
    /// Cast to `boolean` in PHP.
    #[default]
    pub admin: bool,
    pub email_verified_at: Option<Timestamp>,
    #[serde(skip)]
    pub password: PasswordHash,
    #[serde(skip)]
    pub remember_token: Option<RememberToken>,
    /// PHP's `encrypt()` of the secret. Read and write it with
    /// [`google2fa_secret_value`](Self::google2fa_secret_value) and
    /// [`set_google2fa_secret`](Self::set_google2fa_secret).
    #[serde(skip)]
    pub google2fa_secret: Option<String>,
    pub account_id: i64,
    pub timezone: Option<String>,
    #[default]
    pub currency_id: Option<i64>,
    #[default]
    pub locale: String,
    #[default]
    pub metric: String,
    /// `"true"` or `"false"` from the settings form, or `"1"`/`"0"`. PHP casts it to `boolean`,
    /// where every non-empty string but `"0"` is true, `"false"` included; read it with
    /// [`is_fluid_container`](Self::is_fluid_container).
    #[default]
    pub fluid_container: String,
    /// Read it with [`sort_order`](Self::sort_order), PHP's accessor.
    #[default]
    pub contacts_sort_order: String,
    /// One of [`NAMES_ORDER`].
    #[default]
    pub name_order: String,
    pub invited_by_user_id: Option<i64>,
    #[default]
    pub dashboard_active_tab: String,
    #[default]
    pub gifts_active_tab: String,
    #[default]
    pub profile_active_tab: String,
    /// Cast to `boolean` in PHP.
    #[default]
    pub profile_new_life_event_badge_seen: bool,
    #[default]
    pub temperature_scale: Option<String>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
    #[belongs_to]
    pub currency: BelongsTo<Option<Currency>>,
    /// The contact that is the user: PHP's `me()`, a `hasOne` keyed on `me_contact_id`.
    #[belongs_to(foreign_key = "me_contact_id")]
    pub me: BelongsTo<Option<Contact>>,
    /// The terms the user accepted, with the IP address they accepted them from.
    #[belongs_to_many]
    pub terms: BelongsToMany<Term, TermUser>,
    #[has_many]
    pub recovery_codes: HasMany<RecoveryCode>,
}

impl AccountScoped for User {
    const ACCOUNT_ID: Column<Self, i64> = User::account_id;
}

impl HasUuid for User {
    const UUID: Column<Self, Option<String>> = User::uuid;
}

impl User {
    /// PHP's `$with`: the account.
    pub fn with_defaults(query: Builder<Self>) -> Builder<Self> {
        query.with(User::account)
    }

    /// The user's full name in their name order: "First Last", or "Last First" for the
    /// orders that start with the last name. PHP's `$user->name`.
    pub fn name(&self) -> String {
        if crate::helpers::form::name_order_for_forms(&self.name_order) == "lastname" {
            // PHP starts from "" and appends " first_name", so an empty last name leaves a
            // leading space.
            format!("{} {}", self.last_name, self.first_name)
        } else if self.last_name.is_empty() {
            self.first_name.clone()
        } else {
            format!("{} {}", self.first_name, self.last_name)
        }
    }

    /// `contacts_sort_order`, or `firstnameAZ` when it's empty: PHP's accessor.
    pub fn sort_order(&self) -> &str {
        if self.contacts_sort_order.is_empty() || self.contacts_sort_order == "0" {
            "firstnameAZ"
        } else {
            &self.contacts_sort_order
        }
    }

    /// `fluid_container` as PHP's `boolean` cast reads it.
    pub fn is_fluid_container(&self) -> bool {
        !self.fluid_container.is_empty() && self.fluid_container != "0"
    }

    /// The CSS class of the page container: PHP's `getFluidLayout()`.
    pub fn fluid_layout(&self) -> &'static str {
        if self.is_fluid_container() {
            "container-fluid"
        } else {
            "container"
        }
    }

    /// The user's 2FA secret, decrypted, or `None` when 2FA is off: PHP's
    /// `$user->google2fa_secret`.
    ///
    /// # Errors
    ///
    /// Fails when the stored value can't be decrypted with `APP_KEY`, or isn't a string.
    pub fn google2fa_secret_value(&self) -> laravel::Result<Option<String>> {
        let Some(payload) = &self.google2fa_secret else {
            return Ok(None);
        };
        crate::crypt::decrypt(payload)?
            .into_string()
            .map(Some)
            .ok_or_else(|| laravel::Error::msg("users.google2fa_secret isn't a string"))
    }

    /// Store `secret` encrypted as PHP's `encrypt()` does, or clear it with `None`: PHP's
    /// `$user->google2fa_secret = $secret; $user->save()`. PHP encrypts `null` too, so a
    /// cleared secret is the encrypted `null`, which [`google2fa_secret_value`]
    /// (Self::google2fa_secret_value) reads as an error, as PHP does; PHP's 2FA code checks
    /// `is_null` before it reads, and its `Deactivate2FA` command writes a real `NULL`, which
    /// is what `None` writes here.
    ///
    /// # Errors
    ///
    /// Fails when encrypting or the update fails.
    pub async fn set_google2fa_secret(&mut self, secret: Option<&str>) -> laravel::Result<()> {
        let value = match secret {
            Some(secret) => Some(crate::crypt::encrypt(secret)?),
            None => None,
        };
        update!(self {
            google2fa_secret: value
        })
        .await?;
        Ok(())
    }

    /// Whether the user has accepted the latest terms: PHP's `$user->policy_compliant`.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn policy_compliant(&self) -> laravel::Result<bool> {
        let Some(term) = Term::query()
            .order_by(Term::created_at.desc())
            .first()
            .await?
        else {
            return Ok(false);
        };
        db::table("term_user")
            .filter(col("user_id").eq(self.id))
            .filter(col("account_id").eq(self.account_id))
            .filter(col("term_id").eq(term.id))
            .exists()
            .await
    }

    /// Whether a reminder for `date` should go out now: today is `date` in the user's
    /// timezone (UTC when unset), and it is the hour of the account's
    /// `default_time_reminder_is_sent`. PHP's `isTheRightTimeToBeReminded($date)`.
    pub fn is_the_right_time_to_be_reminded(&self, date: Option<Date>, account: &Account) -> bool {
        let Some(date) = date else {
            return false;
        };
        let zone = self
            .timezone
            .as_deref()
            .and_then(|name| TimeZone::get(name).ok())
            .unwrap_or(TimeZone::UTC);
        let now = laravel::now().with_time_zone(zone);
        let hour = account
            .default_time_reminder_is_sent
            .split(':')
            .next()
            .and_then(|hour| hour.trim().parse::<i8>().ok())
            .unwrap_or(0);
        date == now.date() && now.hour() == hour
    }

    /// The locale notifications to the user use: PHP's `preferredLocale()`.
    pub fn preferred_locale(&self) -> &str {
        &self.locale
    }

    /// Use `recovery` if it is one of the user's unused recovery codes, and mark it used:
    /// PHP's `recoveryChallenge($recovery)`. Returns whether it was.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn recovery_challenge(&self, recovery: &str) -> laravel::Result<bool> {
        let codes = RecoveryCode::query()
            .filter(RecoveryCode::user_id.eq(self.id))
            .filter(RecoveryCode::is_unused())
            .order_by(RecoveryCode::id)
            .get()
            .await?;
        for mut code in codes {
            // PHP compares with `===`, which is case-sensitive, unlike MySQL's collation.
            if code.recovery == recovery {
                update!(code { used: true }).await?;
                return Ok(true);
            }
        }
        Ok(false)
    }
}
