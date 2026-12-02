//! The product changelog the dashboard and `/changelog` show: PHP's
//! `InstanceHelper::getChangelogEntries()`, which reads `public/changelog.json`.
//!
//! PHP still has a `Changelog` model with a `changelog_user` read pivot, but the migration
//! `2018_11_11_145035_remove_changelogs_table` dropped both tables and no PHP code uses the
//! model, so there is nothing to port: the entries come from this file.

use std::sync::LazyLock;

use serde::{Deserialize, Serialize};

/// One entry of `public/changelog.json`, newest first.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct Entry {
    /// The date as PHP shows it, such as `Jan 11, 2022`.
    pub date: String,
    pub title: String,
    /// Markdown.
    pub description: String,
}

#[derive(Deserialize)]
struct Changelog {
    entries: Vec<Entry>,
}

static ENTRIES: LazyLock<Vec<Entry>> = LazyLock::new(|| {
    serde_json::from_str::<Changelog>(include_str!("../../../../../public/changelog.json"))
        .map(|changelog| changelog.entries)
        .unwrap_or_else(|error| panic!("public/changelog.json is not a changelog: {error}"))
});

/// The changelog's entries, newest first, or the first `limit` of them (the dashboard shows 3).
/// Like PHP, a `limit` of `0` gives every entry.
pub fn entries(limit: Option<usize>) -> &'static [Entry] {
    let entries = ENTRIES.as_slice();
    match limit {
        Some(limit) if limit > 0 => &entries[..limit.min(entries.len())],
        _ => entries,
    }
}
