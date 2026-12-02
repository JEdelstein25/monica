//! PHP's `App\Helpers\StringHelper`.

/// `StringHelper::isNullOrWhitespace`: whether `text` is null, empty, or only PHP's
/// `ctype_space` characters (space, tab, line feed, carriage return, vertical tab, form feed).
pub fn is_null_or_whitespace(text: Option<&str>) -> bool {
    text.is_none_or(|text| {
        text.bytes()
            .all(|b| matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
    })
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn matches_ctype_space() {
        for text in [None, Some(""), Some(" "), Some(" \t\n\r\u{b}\u{c}")] {
            assert!(is_null_or_whitespace(text), "{text:?}");
        }
        // ctype_space is ASCII only: a no-break space is not whitespace to PHP.
        for text in [
            Some("a"),
            Some(" a "),
            Some("\u{a0}"),
            Some("\u{2003}"),
            Some("0"),
        ] {
            assert!(!is_null_or_whitespace(text), "{text:?}");
        }
    }
}
