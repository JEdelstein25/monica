//! PHP's `App\Helpers\LocaleHelper`: the language and country of a locale, text direction,
//! the languages of the settings page, and phone numbers.
//!
//! PHP reads the request's locale when none is given; here callers always pass it.
//! `data/locales.json` holds matriphe/iso-639's two- to three-letter codes, the
//! `lang-detector.languages` list and the translated name of each of its languages in each
//! Monica locale, as the PHP app gives them.

mod phone;
#[cfg(test)]
mod tests;

pub use phone::PhoneNumberFormat;

use std::collections::HashMap;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use super::countries;

#[derive(Deserialize)]
struct Locales {
    alpha: HashMap<String, String>,
    list: Vec<String>,
    names: HashMap<String, HashMap<String, String>>,
}

static LOCALES: LazyLock<Locales> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/locales.json"))
        .expect("data/locales.json is the PHP app's locale data")
});

/// `LocaleHelper::getLocale`: the signed-in user's locale, else the one detected from the
/// request, else `app.locale`.
pub fn locale<'a>(
    user_locale: Option<&'a str>,
    detected: Option<&'a str>,
    default: &'a str,
) -> &'a str {
    user_locale
        .or(detected.filter(|d| !d.is_empty()))
        .unwrap_or(default)
}

/// `LocaleHelper::getLang`: the language of `locale` in lowercase, `pt` for `pt-BR` or `pt_BR`.
pub fn lang(locale: &str) -> String {
    locale
        .split(['-', '_'])
        .next()
        .unwrap_or_default()
        .to_lowercase()
}

/// `LocaleHelper::extractCountry`: the country of `locale` in uppercase, `BR` for `pt-BR`, or
/// `None` when it names no country.
pub fn extract_country(locale: &str) -> Option<String> {
    locale
        .split_once(['-', '_'])
        .map(|(_, country)| country.to_uppercase())
}

/// `LocaleHelper::getCountry`: the country of `locale` in uppercase, else the country
/// [`countries::country_from_locale`] finds. `None` where PHP fails because there is none.
pub fn country(locale: &str) -> Option<String> {
    extract_country(locale)
        .or_else(|| countries::country_from_locale(locale).map(|c| c.alpha2.clone()))
}

/// One language of [`locale_list`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct LocaleItem {
    pub lang: String,
    /// The language's name in the current locale.
    pub name: String,
    /// The language's name in itself.
    #[serde(rename = "name-orig")]
    pub name_orig: String,
}

/// `LocaleHelper::getLocaleList`: the languages a user can choose, named in `locale` (English
/// for a locale Monica doesn't have, as Laravel falls back) and in themselves.
pub fn locale_list(locale: &str) -> Vec<LocaleItem> {
    let names = |locale: &str| LOCALES.names.get(locale).unwrap_or(&LOCALES.names["en"]);
    LOCALES
        .list
        .iter()
        .map(|lang| LocaleItem {
            lang: lang.clone(),
            name: names(locale)[lang].clone(),
            name_orig: names(lang)[lang].clone(),
        })
        .collect()
}

/// `LocaleHelper::getLocaleAlpha`: the ISO 639-2/T code of a two-letter language code in any
/// case (`fra` for `fr`), or "" for anything else, including locales with a region.
pub fn locale_alpha(locale: &str) -> String {
    LOCALES
        .alpha
        .get(&locale.to_lowercase())
        .cloned()
        .unwrap_or_default()
}

/// `LocaleHelper::getDirection`: `rtl` for right-to-left languages, else `ltr`.
pub fn direction(locale: &str) -> &'static str {
    match lang(locale).as_str() {
        "ar" | "arc" | "dv" | "fa" | "ha" | "he" | "khw" | "ks" | "ku" | "ps" | "ur" | "yi" => {
            "rtl"
        }
        _ => "ltr",
    }
}

/// `LocaleHelper::formatTelephoneNumberByISO`: `tel` formatted for the country `iso` (any
/// case), or `tel` unchanged when `iso` is empty or `tel` is not a phone number. PHP's default
/// format is [`PhoneNumberFormat::International`].
pub fn format_telephone_number_by_iso(
    tel: &str,
    iso: Option<&str>,
    format: PhoneNumberFormat,
) -> String {
    // PHP's `empty()`.
    let Some(iso) = iso.filter(|iso| !iso.is_empty() && *iso != "0") else {
        return tel.to_owned();
    };
    phone::format_by_iso(tel, iso, format).unwrap_or_else(|| tel.to_owned())
}

#[cfg(test)]
mod unit_tests {
    use super::*;

    #[test]
    fn splits_locales() {
        assert_eq!(lang("pt-BR"), "pt");
        assert_eq!(lang("EN_us"), "en");
        assert_eq!(lang("fr"), "fr");
        assert_eq!(extract_country("pt-BR"), Some("BR".to_owned()));
        assert_eq!(extract_country("en_us"), Some("US".to_owned()));
        assert_eq!(extract_country("fr"), None);
        assert_eq!(direction("he"), "rtl");
        assert_eq!(direction("ar-SA"), "rtl");
        assert_eq!(direction("en"), "ltr");
    }
}
