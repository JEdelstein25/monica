//! Monica's translations, as Laravel's `trans` and `trans_choice` give them.
//!
//! laravel-rust 0.1 has no translator, so this module ports Laravel 9's `Translator::get`,
//! `Translator::choice` and `MessageSelector` over `rust/lang/<locale>.json`, the same files the
//! Vue app loads. `php rust/lang/import.php` regenerates them from `resources/lang`.
//!
//! ```
//! use monica_frontend::lang::{trans, trans_choice};
//!
//! assert_eq!(trans("app.main_nav_dashboard", &[], "fr"), "Tableau de bord");
//! assert_eq!(
//!     trans_choice("app.footer_modal_version_release_away", 5, &[("number", "5")], "en"),
//!     "You are 5 releases behind the latest version available. You should update your instance.",
//! );
//! ```

use std::cmp::Ordering;
use std::collections::HashMap;
use std::sync::OnceLock;

use serde_json::Value;

/// The locale Laravel falls back to for a missing group line (`config('app.fallback_locale')`).
pub const FALLBACK_LOCALE: &str = "en";

macro_rules! locales {
    ($($locale:literal),* $(,)?) => {
        /// Every locale in `rust/lang`, as Monica 4.x names them (`pt-BR`, `zh-TW`).
        pub const LOCALES: &[&str] = &[$($locale),*];
        const SOURCES: &[&str] = &[$(include_str!(concat!("../../lang/", $locale, ".json"))),*];
    };
}

locales!(
    "ar", "cs", "da", "de", "el", "en", "en-GB", "es", "fa", "fi", "fr", "he", "hr", "id", "it",
    "ja", "nl", "no", "pt", "pt-BR", "ru", "sv", "tr", "uk", "vi", "zh", "zh-TW",
);

/// The parsed lines of a locale, or `None` when Monica has no such locale.
fn messages(locale: &str) -> Option<&'static Value> {
    static PARSED: [OnceLock<Value>; LOCALES.len()] = [const { OnceLock::new() }; LOCALES.len()];
    let index = LOCALES.iter().position(|known| *known == locale)?;
    Some(PARSED[index].get_or_init(|| {
        serde_json::from_str(SOURCES[index])
            .unwrap_or_else(|error| panic!("rust/lang/{locale}.json is not valid JSON: {error}"))
    }))
}

/// Translates `key` in `locale` and fills in `replace`, as Laravel's `trans($key, $replace,
/// $locale)` does.
///
/// Like Laravel, it looks the key up in the locale's JSON strings, then as `group.item` (or
/// `namespace::group.item`) in the locale and then in [`FALLBACK_LOCALE`], and returns the key
/// itself when no line is found. `:name`, `:Name` and `:NAME` are replaced with the value as
/// given, with its first letter upper-cased, and upper-cased. A key that names a group of lines
/// rather than one line counts as missing, because this returns a string.
pub fn trans(key: &str, replace: &[(&str, &str)], locale: &str) -> String {
    let line = line(key, locale).unwrap_or(key);
    make_replacements(line, replace)
}

/// Translates `key` in `locale` for `number` items, as Laravel's `trans_choice($key, $number,
/// $replace, $locale)` does: it picks the `|`-separated segment whose `{n}` or `[from,to]`
/// condition holds, else the one the locale's plural rule picks, else the first, and fills in
/// `replace` plus `:count`.
pub fn trans_choice(key: &str, number: i64, replace: &[(&str, &str)], locale: &str) -> String {
    // Laravel fills in the replacements before choosing and again afterwards, with `count` set.
    let line = trans(key, replace, locale);
    let count = number.to_string();
    let mut replace = replace.to_vec();
    match replace.iter_mut().find(|(name, _)| *name == "count") {
        Some(entry) => entry.1 = &count,
        None => replace.push(("count", &count)),
    }
    make_replacements(choose(&line, number, locale), &replace)
}

/// The line for `key`, as `Translator::get` finds it before making replacements.
fn line(key: &str, locale: &str) -> Option<&'static str> {
    if let Some(line) = messages(locale).and_then(|lines| lines.get("*")?.get(key)?.as_str()) {
        return Some(line);
    }

    let (namespace, rest) = match key.split_once("::") {
        Some((namespace, rest)) => (Some(namespace), rest),
        None => (None, key),
    };
    let (group, item) = match rest.split_once('.') {
        Some((group, item)) => (group, Some(item)),
        None => (rest, None),
    };
    let group = match namespace {
        Some(namespace) => format!("{namespace}::{group}"),
        None if group == "*" => return None,
        None => group.to_owned(),
    };

    let mut locales = vec![locale];
    if locale != FALLBACK_LOCALE {
        locales.push(FALLBACK_LOCALE);
    }
    locales.into_iter().find_map(|locale| {
        let lines = messages(locale)?.get(&group)?;
        let value = match item {
            None => lines,
            // Arr::get: the whole item as a key first, then a dot path.
            Some(item) => match lines.get(item) {
                Some(value) => value,
                None => item
                    .split('.')
                    .try_fold(lines, |value, segment| value.get(segment))?,
            },
        };
        value.as_str()
    })
}

/// PHP's `strtr($line, [':key' => value, ':Key' => Value, ':KEY' => VALUE, ...])`.
fn make_replacements(line: &str, replace: &[(&str, &str)]) -> String {
    if replace.is_empty() {
        return line.to_owned();
    }

    // Later entries win when two names give the same placeholder, as in a PHP array.
    let mut placeholders: HashMap<String, String> = HashMap::new();
    for (name, value) in replace {
        placeholders.insert(format!(":{}", ucfirst(name)), ucfirst(value));
        placeholders.insert(format!(":{}", name.to_uppercase()), value.to_uppercase());
        placeholders.insert(format!(":{name}"), (*value).to_owned());
    }
    let longest = placeholders.keys().map(String::len).max().unwrap_or(0);

    // strtr tries the longest placeholder first and never rescans replaced text.
    let mut result = String::with_capacity(line.len());
    let mut rest = line;
    'scan: while let Some(start) = rest.find(':') {
        result.push_str(&rest[..start]);
        rest = &rest[start..];
        let mut end = longest.min(rest.len());
        while end > 0 {
            if rest.is_char_boundary(end)
                && let Some(value) = placeholders.get(&rest[..end])
            {
                result.push_str(value);
                rest = &rest[end..];
                continue 'scan;
            }
            end -= 1;
        }
        result.push(':');
        rest = &rest[1..];
    }
    result.push_str(rest);
    result
}

/// `Str::ucfirst`: the first character upper-cased.
fn ucfirst(value: &str) -> String {
    let mut chars = value.chars();
    match chars.next() {
        Some(first) => first.to_uppercase().chain(chars).collect(),
        None => String::new(),
    }
}

/// `MessageSelector::choose`.
fn choose<'a>(line: &'a str, number: i64, locale: &str) -> &'a str {
    let segments: Vec<&str> = line.split('|').collect();

    for segment in &segments {
        if let Some((condition, value)) = split_condition(segment)
            && condition_matches(condition, number)
        {
            return value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B']);
        }
    }

    let segments: Vec<&str> = segments
        .iter()
        .map(|segment| split_condition(segment).map_or(*segment, |(_, value)| value))
        .collect();
    segments
        .get(plural_index(locale, number))
        .unwrap_or(&segments[0])
}

/// Splits `{condition}value` or `[condition]value` (`/^[\{\[]([^\[\]\{\}]*)[\}\]](.*)/s`).
fn split_condition(segment: &str) -> Option<(&str, &str)> {
    let rest = segment
        .strip_prefix('{')
        .or_else(|| segment.strip_prefix('['))?;
    let end = rest.find(['[', ']', '{', '}'])?;
    match rest.as_bytes()[end] {
        b'}' | b']' => Some((&rest[..end], &rest[end + 1..])),
        _ => None,
    }
}

/// `MessageSelector::extractFromString`'s test of `{n}`, `[from,to]`, `[from,*]` and `[*,to]`.
fn condition_matches(condition: &str, number: i64) -> bool {
    if let Some((from, to)) = condition.split_once(',') {
        let at_least = |bound: &str| compare(number, bound) != Ordering::Less;
        let at_most = |bound: &str| compare(number, bound) != Ordering::Greater;
        if (to == "*" && at_least(from)) || (from == "*" && at_most(to)) {
            return true;
        }
        if at_least(from) && at_most(to) {
            return true;
        }
    }
    compare(number, condition) == Ordering::Equal
}

/// PHP 8's `$number <=> $string`: numerically when the string is numeric (surrounding whitespace
/// allowed), otherwise as strings.
fn compare(number: i64, string: &str) -> Ordering {
    let trimmed = string.trim_matches([' ', '\t', '\n', '\r', '\x0B', '\x0C']);
    let numeric = trimmed.contains(|c: char| c.is_ascii_digit())
        && trimmed
            .chars()
            .all(|c| c.is_ascii_digit() || "+-.eE".contains(c));
    match trimmed.parse::<f64>() {
        Ok(bound) if numeric => (number as f64).total_cmp(&bound),
        _ => number.to_string().as_str().cmp(string),
    }
}

/// `MessageSelector::getPluralIndex`. Laravel names regional locales with an underscore, so
/// Monica's `pt-BR`, `en-GB` and `zh-TW` take the default rule, which is always the first form.
pub fn plural_index(locale: &str, number: i64) -> usize {
    let n = number;
    match locale {
        "af" | "af_ZA" | "bn" | "bn_BD" | "bn_IN" | "bg" | "bg_BG" | "ca" | "ca_AD" | "ca_ES"
        | "ca_FR" | "ca_IT" | "da" | "da_DK" | "de" | "de_AT" | "de_BE" | "de_CH" | "de_DE"
        | "de_LI" | "de_LU" | "el" | "el_CY" | "el_GR" | "en" | "en_AG" | "en_AU" | "en_BW"
        | "en_CA" | "en_DK" | "en_GB" | "en_HK" | "en_IE" | "en_IN" | "en_NG" | "en_NZ"
        | "en_PH" | "en_SG" | "en_US" | "en_ZA" | "en_ZM" | "en_ZW" | "eo" | "eo_US" | "es"
        | "es_AR" | "es_BO" | "es_CL" | "es_CO" | "es_CR" | "es_CU" | "es_DO" | "es_EC"
        | "es_ES" | "es_GT" | "es_HN" | "es_MX" | "es_NI" | "es_PA" | "es_PE" | "es_PR"
        | "es_PY" | "es_SV" | "es_US" | "es_UY" | "es_VE" | "et" | "et_EE" | "eu" | "eu_ES"
        | "eu_FR" | "fa" | "fa_IR" | "fi" | "fi_FI" | "fo" | "fo_FO" | "fur" | "fur_IT" | "fy"
        | "fy_DE" | "fy_NL" | "gl" | "gl_ES" | "gu" | "gu_IN" | "ha" | "ha_NG" | "he" | "he_IL"
        | "hu" | "hu_HU" | "is" | "is_IS" | "it" | "it_CH" | "it_IT" | "ku" | "ku_TR" | "lb"
        | "lb_LU" | "ml" | "ml_IN" | "mn" | "mn_MN" | "mr" | "mr_IN" | "nah" | "nb" | "nb_NO"
        | "ne" | "ne_NP" | "nl" | "nl_AW" | "nl_BE" | "nl_NL" | "nn" | "nn_NO" | "no" | "om"
        | "om_ET" | "om_KE" | "or" | "or_IN" | "pa" | "pa_IN" | "pa_PK" | "pap" | "pap_AN"
        | "pap_AW" | "pap_CW" | "ps" | "ps_AF" | "pt" | "pt_BR" | "pt_PT" | "so" | "so_DJ"
        | "so_ET" | "so_KE" | "so_SO" | "sq" | "sq_AL" | "sq_MK" | "sv" | "sv_FI" | "sv_SE"
        | "sw" | "sw_KE" | "sw_TZ" | "ta" | "ta_IN" | "ta_LK" | "te" | "te_IN" | "tk" | "tk_TM"
        | "ur" | "ur_IN" | "ur_PK" | "zu" | "zu_ZA" => usize::from(n != 1),
        "am" | "am_ET" | "bh" | "fil" | "fil_PH" | "fr" | "fr_BE" | "fr_CA" | "fr_CH" | "fr_FR"
        | "fr_LU" | "gun" | "hi" | "hi_IN" | "hy" | "hy_AM" | "ln" | "ln_CD" | "mg" | "mg_MG"
        | "nso" | "nso_ZA" | "ti" | "ti_ER" | "ti_ET" | "wa" | "wa_BE" | "xbr" => {
            usize::from(n != 0 && n != 1)
        }
        "be" | "be_BY" | "bs" | "bs_BA" | "hr" | "hr_HR" | "ru" | "ru_RU" | "ru_UA" | "sr"
        | "sr_ME" | "sr_RS" | "uk" | "uk_UA" => {
            if n % 10 == 1 && n % 100 != 11 {
                0
            } else if (2..=4).contains(&(n % 10)) && (n % 100 < 10 || n % 100 >= 20) {
                1
            } else {
                2
            }
        }
        "cs" | "cs_CZ" | "sk" | "sk_SK" => match n {
            1 => 0,
            2..=4 => 1,
            _ => 2,
        },
        "ga" | "ga_IE" => match n {
            1 => 0,
            2 => 1,
            _ => 2,
        },
        "lt" | "lt_LT" => {
            if n % 10 == 1 && n % 100 != 11 {
                0
            } else if n % 10 >= 2 && (n % 100 < 10 || n % 100 >= 20) {
                1
            } else {
                2
            }
        }
        "sl" | "sl_SI" => match n % 100 {
            1 => 0,
            2 => 1,
            3 | 4 => 2,
            _ => 3,
        },
        "mk" | "mk_MK" => usize::from(n % 10 != 1),
        "mt" | "mt_MT" => {
            if n == 1 {
                0
            } else if n == 0 || (n % 100 > 1 && n % 100 < 11) {
                1
            } else if n % 100 > 10 && n % 100 < 20 {
                2
            } else {
                3
            }
        }
        "lv" | "lv_LV" => {
            if n == 0 {
                0
            } else if n % 10 == 1 && n % 100 != 11 {
                1
            } else {
                2
            }
        }
        "pl" | "pl_PL" => {
            if n == 1 {
                0
            } else if (2..=4).contains(&(n % 10)) && (n % 100 < 12 || n % 100 > 14) {
                1
            } else {
                2
            }
        }
        "cy" | "cy_GB" => match n {
            1 => 0,
            2 => 1,
            8 | 11 => 2,
            _ => 3,
        },
        "ro" | "ro_RO" => {
            if n == 1 {
                0
            } else if n == 0 || (n % 100 > 0 && n % 100 < 20) {
                1
            } else {
                2
            }
        }
        "ar" | "ar_AE" | "ar_BH" | "ar_DZ" | "ar_EG" | "ar_IN" | "ar_IQ" | "ar_JO" | "ar_KW"
        | "ar_LB" | "ar_LY" | "ar_MA" | "ar_OM" | "ar_QA" | "ar_SA" | "ar_SD" | "ar_SS"
        | "ar_SY" | "ar_TN" | "ar_YE" => match n {
            0 => 0,
            1 => 1,
            2 => 2,
            _ if (3..=10).contains(&(n % 100)) => 3,
            _ if (11..=99).contains(&(n % 100)) => 4,
            _ => 5,
        },
        // az, id, ja, ko, th, tr, vi, zh and every locale Laravel does not list.
        _ => 0,
    }
}
