//! PHP's `App\Helpers\CountriesHelper`: the countries of rinvex/countries, with their names in
//! the user's language.
//!
//! `data/countries.json` holds what PHP reads from rinvex/countries, in its order: the codes,
//! the English name, the names `Country::getTranslation()` picks from (sorted by language code,
//! as PHP sorts them, so the first is its fallback), the languages, and the first timezone PHP
//! lists for the country.
//!
//! PHP reads the request's locale; here callers pass it.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

use super::collection::sort_by_collator;
use super::locale::{extract_country, locale_alpha};

/// A country of rinvex/countries.
#[derive(Debug, Deserialize)]
pub struct Country {
    /// ISO 3166-1 alpha-2, `FR`.
    pub alpha2: String,
    /// ISO 3166-1 alpha-3, `FRA`.
    pub alpha3: String,
    /// The English common name, `France`.
    pub name: String,
    /// ISO 639-2 codes of its languages.
    languages: Vec<String>,
    /// The first timezone PHP lists for it.
    timezone: Option<String>,
    no_alt_spellings: bool,
    /// Common names by ISO 639-2 code, in code order.
    names: BTreeMap<String, String>,
}

impl Country {
    /// `CountriesHelper::getCommonNameLocale`: the common name in `locale`'s language. A locale
    /// whose language has no three-letter code, which includes every locale with a region such
    /// as `pt-BR`, or a language rinvex has no name in, gets the name in the first language
    /// code rinvex has, as PHP does.
    pub fn common_name(&self, locale: &str) -> &str {
        let lang = locale_alpha(locale);
        self.names
            .get(&lang)
            .or_else(|| self.names.values().next())
            .map_or("", String::as_str)
    }
}

static COUNTRIES: LazyLock<Vec<Country>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/countries.json"))
        .expect("data/countries.json is rinvex/countries' data")
});

/// One country of [`all`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct CountryItem {
    pub id: String,
    pub country: String,
}

/// `CountriesHelper::getAll`: every country with its name in `locale`, sorted by name in
/// `locale`'s collation.
pub fn all(locale: &str) -> Vec<CountryItem> {
    let mut items: Vec<CountryItem> = COUNTRIES
        .iter()
        .map(|c| CountryItem {
            id: c.alpha2.clone(),
            country: c.common_name(locale).to_owned(),
        })
        .collect();
    sort_by_collator(&mut items, locale, |item| &item.country);
    items
}

/// `CountriesHelper::get`: the name in `locale` of the country `iso`, or "".
pub fn get(iso: &str, locale: &str) -> String {
    country(iso).map_or_else(String::new, |c| c.common_name(locale).to_owned())
}

/// `CountriesHelper::find`: the code of the country whose English common name is `name`
/// (case-sensitive), or whose code is `name` in any case, or "".
pub fn find(name: &str) -> String {
    let upper = name.to_uppercase();
    COUNTRIES
        .iter()
        .find(|c| c.name == name)
        .or_else(|| COUNTRIES.iter().find(|c| c.alpha2 == upper))
        .map_or_else(String::new, |c| c.alpha2.clone())
}

/// `CountriesHelper::getCountry`: the country whose code is `iso` in any case. PHP also looks
/// `iso` up in the alternative spellings, but its comparison never matches those, except that
/// "" matches the first country that has none (Bonaire).
pub fn country(iso: &str) -> Option<&'static Country> {
    let upper = iso.to_uppercase();
    COUNTRIES.iter().find(|c| c.alpha2 == upper).or_else(|| {
        upper
            .is_empty()
            .then(|| COUNTRIES.iter().find(|c| c.no_alt_spellings))
            .flatten()
    })
}

/// `CountriesHelper::getCountryFromLocale`: the country `locale` names (`BR` for `pt-BR`), else
/// the default country of its language, else the first country that speaks it. `None` where
/// PHP finds none, or fails because the locale names a country rinvex doesn't have (`xx-YY`).
pub fn country_from_locale(locale: &str) -> Option<&'static Country> {
    let code = extract_country(locale)
        // PHP's empty(): "" and "0".
        .filter(|code| !code.is_empty() && code != "0")
        .or_else(|| default_country_from_locale(locale).map(str::to_owned));
    match code {
        Some(code) => COUNTRIES.iter().find(|c| c.alpha2 == code.to_uppercase()),
        None => {
            let lang = locale_alpha(locale);
            COUNTRIES.iter().find(|c| c.languages.contains(&lang))
        }
    }
}

/// `CountriesHelper::getDefaultCountryFromLocale`.
fn default_country_from_locale(locale: &str) -> Option<&'static str> {
    Some(match locale.to_lowercase().as_str() {
        "cs" => "CZ",
        "en" => "US",
        "he" => "IL",
        "zh" => "CN",
        "de" => "DE",
        "es" => "ES",
        "fr" => "FR",
        "hr" => "HR",
        "it" => "IT",
        "nl" => "NL",
        "pt" => "PT",
        "ru" => "RU",
        "tr" => "TR",
        _ => return None,
    })
}

/// `CountriesHelper::getDefaultTimezone`: Monica's choice for countries with several
/// timezones, else the first PHP lists, else `app.timezone`, which config/app.php fixes to UTC
/// (Bouvet Island, which Norwegian finds first, has none).
pub fn default_timezone(country: &Country) -> &str {
    match country.alpha3.as_str() {
        "AUS" => "Australia/Melbourne",
        "CHN" => "Asia/Shanghai",
        "ESP" => "Europe/Madrid",
        "PRT" => "Europe/Lisbon",
        "RUS" => "Europe/Moscow",
        "CAN" => "America/Toronto",
        "USA" => "America/Chicago",
        _ => country.timezone.as_deref().unwrap_or("UTC"),
    }
}

#[cfg(test)]
mod tests;
