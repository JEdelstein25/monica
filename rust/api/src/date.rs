//! `DateHelper::getTimestamp` and `DateHelper::getDate`: dates in API resources, in the formats of
//! [`config::Api`](crate::config::Api).

use laravel::time::{Dates, Timestamp, civil};

use crate::config::Api;

/// `timestamp` in `api.timestamp_format` (`2026-01-01T00:00:00Z` by default), or `None` for
/// `None`, as `DateHelper::getTimestamp` gives it. Timestamps are in UTC, as in PHP.
pub fn timestamp(timestamp: Option<Timestamp>) -> Option<String> {
    let format = strftime(&laravel::config().section::<Api>().timestamp_format);
    timestamp.map(|timestamp| timestamp.format(&format))
}

/// `date` in `api.date_timestamp_format` (`2026-01-01` by default), or `None` for `None`, as
/// `DateHelper::getDate` gives it.
pub fn date(date: Option<civil::Date>) -> Option<String> {
    let format = strftime(&laravel::config().section::<Api>().date_timestamp_format);
    date.map(|date| date.format(&format))
}

/// The `strftime` format for a PHP `date()` format.
///
/// It covers the numeric fields and English names (`d j m n Y y H G h g i s A a D l M F U`) and
/// backslash escapes. Other letters are written as they are, so a custom
/// `API_TIMESTAMP_FORMAT` that uses them differs from PHP, and Carbon's `translatedFormat` would
/// also translate the names.
fn strftime(php: &str) -> String {
    let mut format = String::with_capacity(php.len() * 2);
    let mut characters = php.chars();
    while let Some(character) = characters.next() {
        let directive = match character {
            'd' => "%d",
            'j' => "%-d",
            'm' => "%m",
            'n' => "%-m",
            'Y' => "%Y",
            'y' => "%y",
            'H' => "%H",
            'G' => "%-H",
            'h' => "%I",
            'g' => "%-I",
            'i' => "%M",
            's' => "%S",
            'A' => "%p",
            'a' => "%P",
            'D' => "%a",
            'l' => "%A",
            'M' => "%b",
            'F' => "%B",
            'U' => "%s",
            '\\' => match characters.next() {
                Some('%') | None => "%%",
                Some(escaped) => {
                    format.push(escaped);
                    continue;
                }
            },
            '%' => "%%",
            literal => {
                format.push(literal);
                continue;
            }
        };
        format.push_str(directive);
    }
    format
}

#[cfg(test)]
mod tests {
    use super::strftime;

    #[test]
    fn it_converts_the_default_php_formats() {
        assert_eq!(strftime("Y-m-d\\TH:i:s\\Z"), "%Y-%m-%dT%H:%M:%SZ");
        assert_eq!(strftime("Y-m-d"), "%Y-%m-%d");
        assert_eq!(
            strftime("j/n/y g:i A \\d 100%"),
            "%-d/%-m/%y %-I:%M %p d 100%%"
        );
    }
}
