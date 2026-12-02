use std::collections::BTreeMap;

use serde::Deserialize;

use super::*;
use crate::helpers::locale::{self, LocaleItem};

#[derive(Deserialize)]
struct Fixture {
    locales: Vec<LocaleCase>,
    all: BTreeMap<String, Vec<CountryItem>>,
    get: Vec<GetCase>,
    find: Vec<FindCase>,
    locale_list: BTreeMap<String, Vec<LocaleItem>>,
}

#[derive(Deserialize)]
struct LocaleCase {
    locale: String,
    alpha: String,
    country: Option<String>,
    country_from_locale: Option<String>,
    default_timezone: Option<String>,
}

#[derive(Deserialize)]
struct GetCase {
    locale: String,
    iso: String,
    name: String,
}

#[derive(Deserialize)]
struct FindCase {
    name: String,
    iso: String,
    country: Option<String>,
}

fn fixture() -> Fixture {
    serde_json::from_str(include_str!("../fixtures/countries.json"))
        .expect("fixtures/countries.json")
}

#[test]
fn locales_match_php() {
    for case in fixture().locales {
        let l = case.locale.as_str();
        assert_eq!(locale::locale_alpha(l), case.alpha, "getLocaleAlpha({l:?})");
        assert_eq!(locale::country(l), case.country, "getCountry({l:?})");
        let from_locale = country_from_locale(l);
        assert_eq!(
            from_locale.map(|c| c.alpha2.clone()),
            case.country_from_locale,
            "getCountryFromLocale({l:?})"
        );
        assert_eq!(
            from_locale.map(default_timezone).map(str::to_owned),
            case.default_timezone,
            "getDefaultTimezone({l:?})"
        );
    }
}

#[test]
fn country_lists_and_names_match_php() {
    let fixture = fixture();
    for (l, expected) in &fixture.all {
        assert_eq!(&all(l), expected, "getAll in {l}");
    }
    for case in &fixture.get {
        assert_eq!(
            get(&case.iso, &case.locale),
            case.name,
            "get({:?}) in {}",
            case.iso,
            case.locale
        );
    }
    for case in &fixture.find {
        assert_eq!(find(&case.name), case.iso, "find({:?})", case.name);
        assert_eq!(
            country(&case.name).map(|c| c.alpha2.clone()),
            case.country,
            "getCountry({:?})",
            case.name
        );
    }
    for (l, expected) in &fixture.locale_list {
        assert_eq!(&locale::locale_list(l), expected, "getLocaleList in {l}");
    }
}

/// tests/Unit/Helpers/CountryHelperTest.php and LocaleHelperTest.php's country and locale cases.
#[test]
fn php_unit_test_cases() {
    for (l, iso, timezone) in [
        ("en", "US", "America/Chicago"),
        ("cs", "CZ", "Europe/Prague"),
        ("he", "IL", "Asia/Jerusalem"),
        ("zh", "CN", "Asia/Shanghai"),
        ("de", "DE", "Europe/Berlin"),
        ("es", "ES", "Europe/Madrid"),
        ("fr", "FR", "Europe/Paris"),
        ("hr", "HR", "Europe/Zagreb"),
        ("id", "ID", "Asia/Jakarta"),
        ("it", "IT", "Europe/Rome"),
        ("nl", "NL", "Europe/Amsterdam"),
        ("pt", "PT", "Europe/Lisbon"),
        ("ru", "RU", "Europe/Moscow"),
        ("tr", "TR", "Europe/Istanbul"),
        ("ja", "JP", "Asia/Tokyo"),
    ] {
        let country = country_from_locale(l).expect("a country");
        assert_eq!(country.alpha2, iso);
        assert_eq!(default_timezone(country), timezone);
    }
    for (l, iso) in [
        ("En", "US"),
        ("EN", "US"),
        ("en-US", "US"),
        ("pt-BR", "BR"),
        ("fr-BE", "BE"),
    ] {
        assert_eq!(country_from_locale(l).map(|c| c.alpha2.as_str()), Some(iso));
    }
    for (l, iso) in [
        ("en", "US"),
        ("en-us", "US"),
        ("en-US", "US"),
        ("en_US", "US"),
        ("pt-BR", "BR"),
        ("xx-YY", "YY"),
    ] {
        assert_eq!(locale::country(l).as_deref(), Some(iso));
    }
    assert_eq!(locale::locale(None, None, "en"), "en");
    assert_eq!(locale::locale(Some("fr"), Some("de"), "en"), "fr");
}
