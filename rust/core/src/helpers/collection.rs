//! PHP's `App\Helpers\CollectionHelper`: locale-aware sorting and grouping.

use std::collections::HashMap;
use std::hash::Hash;

use icu_collator::options::CollatorOptions;
use icu_collator::{Collator, CollatorBorrowed};
use icu_locale_core::Locale;

use super::locale::lang;

/// `CollectionHelper::getCollator`: the collator of `locale` (`fr`, `pt-BR`), with French
/// accents compared from the end of the word in French, as PHP sets `FRENCH_COLLATION`. An
/// unknown or invalid locale collates like the root locale.
pub fn collator(locale: &str) -> CollatorBorrowed<'static> {
    // ICU4X doesn't expose the backward-accent attribute, but CLDR's Canadian French
    // tailoring is exactly root plus backward accents.
    let tag = if lang(locale) == "fr" {
        "fr-CA"
    } else {
        locale
    };
    let locale = Locale::try_from_str(tag).unwrap_or(Locale::UNKNOWN);
    Collator::try_new((&locale).into(), CollatorOptions::default())
        .or_else(|_| Collator::try_new((&Locale::UNKNOWN).into(), CollatorOptions::default()))
        .expect("the root collator is compiled in")
}

/// `CollectionHelper::sortByCollator` (and the `sortByCollator` macro): sort `items` by the
/// string `key` gives, in `locale`'s collation. Like PHP's `asort`, equal keys keep their order.
pub fn sort_by_collator<T>(items: &mut [T], locale: &str, key: impl Fn(&T) -> &str) {
    let collator = collator(locale);
    items.sort_by(|a, b| collator.compare(key(a), key(b)));
}

/// `CollectionHelper::groupByItemsProperty`: the items grouped by `key`, each group in the
/// items' order, and the groups in the order their key first appears.
pub fn group_by_items_property<T, K: Eq + Hash + Clone>(
    items: Vec<T>,
    key: impl Fn(&T) -> K,
) -> Vec<(K, Vec<T>)> {
    let mut groups: Vec<(K, Vec<T>)> = Vec::new();
    let mut index: HashMap<K, usize> = HashMap::new();
    for item in items {
        let k = key(&item);
        match index.get(&k) {
            Some(&i) => groups[i].1.push(item),
            None => {
                index.insert(k.clone(), groups.len());
                groups.push((k, vec![item]));
            }
        }
    }
    groups
}

#[cfg(test)]
mod tests {
    use super::*;

    // Ported from tests/Unit/Helpers/CollectionHelperTest.php.

    fn sorted(locale: &str, words: &[&'static str]) -> Vec<&'static str> {
        let mut words = words.to_vec();
        sort_by_collator(&mut words, locale, |w| w);
        words
    }

    #[test]
    fn sorts_by_collator() {
        assert_eq!(sorted("en", &["a", "c", "b"]), ["a", "b", "c"]);
    }

    #[test]
    fn default_collation_compares_accents_from_the_start() {
        assert_eq!(
            sorted("en", &["cote", "côté", "coté", "côte"]),
            ["cote", "coté", "côte", "côté"]
        );
    }

    #[test]
    fn french_collation_compares_accents_from_the_end() {
        assert_eq!(
            sorted("fr", &["cote", "côté", "coté", "côte"]),
            ["cote", "côte", "coté", "côté"]
        );
    }

    #[test]
    fn groups_by_items_property() {
        let groups =
            group_by_items_property(vec![("John", 1), ("Jack", 2), ("John", 3)], |item| item.0);
        assert_eq!(
            groups,
            [
                ("John", vec![("John", 1), ("John", 3)]),
                ("Jack", vec![("Jack", 2)])
            ]
        );
    }
}
