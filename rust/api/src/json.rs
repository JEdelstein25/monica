//! JSON bodies written byte for byte as Laravel's `JsonResponse` writes them.
//!
//! Laravel encodes with `json_encode($data, 0)`, which escapes `/` as `\/` and every non-ASCII
//! character as a lowercase `\uXXXX` escape (a surrogate pair above U+FFFF). serde_json writes
//! both unescaped, which is the same JSON but different bytes, so API bodies go through
//! [`response`] to compare equal to PHP's in the harness.

use std::io::{self, Write};

use laravel::http::{IntoResponse, Response, StatusCode};
use serde::Serialize;
use serde_json::ser::Formatter;

/// A response with `status` and `body` encoded as PHP's `json_encode` does, with Laravel's
/// `Content-Type: application/json`.
pub fn response(status: u16, body: &impl Serialize) -> Response {
    let status = StatusCode::from_u16(status).unwrap_or(StatusCode::INTERNAL_SERVER_ERROR);
    match encode(body) {
        Ok(json) => (status, [("content-type", "application/json")], json).into_response(),
        Err(error) => laravel::Error::new(500, error).into_response(),
    }
}

/// `body` as PHP's `json_encode($body)` writes it.
///
/// # Errors
///
/// Fails when `body` does not serialize, such as a map with non-string keys.
pub fn encode(body: &impl Serialize) -> serde_json::Result<String> {
    let mut bytes = Vec::new();
    body.serialize(&mut serde_json::Serializer::with_formatter(
        &mut bytes,
        PhpFormatter,
    ))?;
    Ok(String::from_utf8(bytes).expect("the formatter writes only ASCII"))
}

/// Escapes `/` and non-ASCII characters in strings, as `json_encode` does without flags.
struct PhpFormatter;

impl Formatter for PhpFormatter {
    fn write_string_fragment<W: ?Sized + Write>(
        &mut self,
        writer: &mut W,
        fragment: &str,
    ) -> io::Result<()> {
        let mut start = 0;
        for (index, character) in fragment.char_indices() {
            if character != '/' && character.is_ascii() {
                continue;
            }
            writer.write_all(&fragment.as_bytes()[start..index])?;
            if character == '/' {
                writer.write_all(b"\\/")?;
            } else {
                for unit in character.encode_utf16(&mut [0; 2]) {
                    write!(writer, "\\u{unit:04x}")?;
                }
            }
            start = index + character.len_utf8();
        }
        writer.write_all(&fragment.as_bytes()[start..])
    }
}

#[cfg(test)]
mod tests {
    use serde_json::json;

    use super::encode;

    #[test]
    fn it_escapes_slashes_and_non_ascii_like_json_encode() {
        // php -r 'echo json_encode(["label" => "❮ Précédent 😀", "q" => "\"\\\n\x01", "url" => "http://a/b"]);'
        let body = json!({ "label": "❮ Précédent 😀", "q": "\"\\\n\u{1}", "url": "http://a/b" });

        assert_eq!(
            encode(&body).expect("encodes"),
            r#"{"label":"\u276e Pr\u00e9c\u00e9dent \ud83d\ude00","q":"\"\\\n\u0001","url":"http:\/\/a\/b"}"#,
        );
    }
}
