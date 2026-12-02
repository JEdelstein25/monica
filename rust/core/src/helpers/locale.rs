//! PHP's `App\Helpers\LocaleHelper`: the language and country of a locale, and text direction.
//!
//! PHP reads the request's locale when none is given; here callers always pass it.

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

/// `LocaleHelper::getDirection`: `rtl` for right-to-left languages, else `ltr`.
pub fn direction(locale: &str) -> &'static str {
    match lang(locale).as_str() {
        "ar" | "arc" | "dv" | "fa" | "ha" | "he" | "khw" | "ks" | "ku" | "ps" | "ur" | "yi" => {
            "rtl"
        }
        _ => "ltr",
    }
}

#[cfg(test)]
mod tests {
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
