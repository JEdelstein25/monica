//! Laravel's `Str::ascii($value, $language)`, which is voku/portable-ascii's `ASCII::to_ascii`
//! with its defaults, for [`Contact::initials`](super::Contact::initials).
//!
//! `data/ascii.json` holds voku's replacement tables for the languages of Monica's locales;
//! `data/generate.php` regenerates it from the PHP app.
//!
//! voku replaces runs of up to five non-ASCII characters, then single ones, from the shared
//! table merged with the language's. For a language without a table of its own (such as `es`,
//! `ja` or `zh`) it then transliterates what is left with its Unidecode tables, also in
//! `data/ascii.json`. Finally it drops every character outside tab, newline and printable ASCII.

use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;

use serde::Deserialize;

#[derive(Deserialize)]
struct Tables {
    base: HashMap<String, String>,
    languages: HashMap<String, Language>,
    /// `to_transliterate`'s tables by bank (code point >> 8), `""` where it keeps the character.
    transliterate: HashMap<u32, Vec<String>>,
}

#[derive(Deserialize)]
struct Language {
    has_map: bool,
    max_key: usize,
    map: HashMap<String, String>,
}

static TABLES: LazyLock<Tables> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/ascii.json")).expect("data/ascii.json is valid")
});

/// `[^\x09\x10\x13\x0A\x0D\x20-\x7E]`: the characters voku replaces or drops.
fn is_unsupported(c: char) -> bool {
    !matches!(
        c,
        '\x09' | '\x10' | '\x13' | '\x0A' | '\x0D' | '\x20'..='\x7E'
    )
}

/// voku's `get_language`: lowercase, and `de-DE` or `de_de` to `de`.
fn language_code(language: &str) -> String {
    let language = language.to_lowercase().replace('-', "_");
    match language.split_once('_') {
        Some((first, second)) if first == second => first.to_owned(),
        _ => language,
    }
}

/// `Str::ascii(value, language)`, where `language` is `LocaleHelper::getLang()` of the user's
/// locale, such as `de`.
pub(super) fn to_ascii(value: &str, language: &str) -> String {
    if value.is_empty() {
        return String::new();
    }
    let tables = &*TABLES;
    let language = tables.languages.get(&language_code(language));
    let lookup = |key: &str| {
        language
            .and_then(|language| language.map.get(key))
            .or_else(|| tables.base.get(key))
    };

    let mut text = value.to_owned();
    let matches: Vec<char> = value.chars().filter(|&c| is_unsupported(c)).collect();
    if !matches.is_empty() {
        let max_key = language.map_or(0, |language| language.max_key);
        let mut done = HashSet::new();
        // Windows of consecutive matched characters (not necessarily adjacent in the text),
        // longest first: five and four only for languages with keys that long.
        let widths = [5, 4, 3, 2, 1]
            .into_iter()
            .filter(|&width| width <= 3 || max_key >= width);
        for width in widths {
            for window in matches.windows(width) {
                let key: String = window.iter().collect();
                if done.contains(&key) || !text.contains(&key) {
                    continue;
                }
                if let Some(replacement) = lookup(&key) {
                    text = text.replace(&key, replacement);
                    done.insert(key);
                }
            }
        }
    }

    if !language.is_some_and(|language| language.has_map) {
        text = transliterate(&text, &tables.transliterate);
    }

    text.replace("\n\r", " ")
        .replace(['\n', '\r', '\t'], " ")
        .chars()
        .filter(|&c| !is_unsupported(c))
        .collect()
}

/// voku's `to_transliterate($str, null, false)`: after `clean()` turns Unicode spaces into
/// spaces, each character with a table entry becomes that entry; the others stay, and
/// [`to_ascii`] drops them.
fn transliterate(text: &str, tables: &HashMap<u32, Vec<String>>) -> String {
    if text.is_ascii() {
        return text.to_owned();
    }
    let mut out = String::with_capacity(text.len());
    for c in text.chars() {
        if c.is_ascii() {
            out.push(c);
        } else if c.is_whitespace() {
            out.push(' ');
        } else {
            let code = u32::from(c);
            match tables
                .get(&(code >> 8))
                .and_then(|bank| bank.get(usize::try_from(code & 0xFF).unwrap_or_default()))
                .filter(|replacement| !replacement.is_empty())
            {
                Some(replacement) => out.push_str(replacement),
                None => out.push(c),
            }
        }
    }
    out
}
