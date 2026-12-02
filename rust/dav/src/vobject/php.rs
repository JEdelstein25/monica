//! Byte-level helpers that reproduce the PHP functions sabre/vobject relies on,
//! so values round-trip exactly as they do in PHP.

/// `strtoupper` (ASCII only, as in PHP 8.2+ and in the C locale).
pub(crate) fn upper(s: &[u8]) -> Vec<u8> {
    s.to_ascii_uppercase()
}

/// `rtrim($s, "\r\n")`.
pub(crate) fn rtrim_crlf(mut s: &[u8]) -> &[u8] {
    while let [rest @ .., b'\r' | b'\n'] = s {
        s = rest;
    }
    s
}

/// `str_replace($from, $to, $s)` for byte strings.
pub(crate) fn replace(s: &[u8], from: &[u8], to: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i..].starts_with(from) {
            out.extend_from_slice(to);
            i += from.len();
        } else {
            out.push(s[i]);
            i += 1;
        }
    }
    out
}

/// The line folding in `Property::serialize`:
/// `preg_replace('/((?:^.)?X(?![\x80-\xbf]))/x', "$1\r\n ", $str)`,
/// then dropping the last byte.
pub(crate) fn fold(s: &[u8]) -> Vec<u8> {
    let n = s.len();
    let boundary = |e: usize| e >= n || !(0x80..=0xbf).contains(&s[e]);
    let mut out = Vec::with_capacity(n + n / 37 + 3);
    let mut p = 0;
    while p < n {
        // `.` matches any byte except "\n".
        let run = s[p..].iter().take_while(|&&b| b != b'\n').count();
        let mut len = None;
        if p == 0 && run >= 2 {
            len = (1..=74.min(run - 1))
                .rev()
                .find(|k| boundary(1 + k))
                .map(|k| k + 1);
        }
        if len.is_none() {
            len = (1..=74.min(run)).rev().find(|k| boundary(p + k));
        }
        match len {
            Some(len) => {
                out.extend_from_slice(&s[p..p + len]);
                out.extend_from_slice(b"\r\n ");
                p += len;
            }
            None => {
                out.push(s[p]);
                p += 1;
            }
        }
    }
    out.pop();
    out
}

/// `MimeDir::unescapeValue`. With a delimiter it splits into parts; without one it
/// returns a single part.
pub(crate) fn unescape_value(input: &[u8], delimiter: Option<u8>) -> Vec<Vec<u8>> {
    let mut parts = Vec::new();
    let mut cur = Vec::new();
    let mut i = 0;
    while i < input.len() {
        let b = input[i];
        if b == b'\\' && i + 1 < input.len() {
            match input[i + 1] {
                b'\\' => cur.push(b'\\'),
                b'N' | b'n' => cur.push(b'\n'),
                b';' => cur.push(b';'),
                b',' => cur.push(b','),
                _ => {
                    cur.push(b);
                    i += 1;
                    continue;
                }
            }
            i += 2;
            continue;
        }
        if Some(b) == delimiter {
            parts.push(std::mem::take(&mut cur));
        } else {
            cur.push(b);
        }
        i += 1;
    }
    parts.push(cur);
    parts
}

/// The escaping in `Text::getRawMimeDirValue`.
pub(crate) fn escape_text(s: &[u8], out: &mut Vec<u8>) {
    for &b in s {
        match b {
            b'\\' => out.extend_from_slice(b"\\\\"),
            b';' => out.extend_from_slice(b"\\;"),
            b',' => out.extend_from_slice(b"\\,"),
            b'\n' => out.extend_from_slice(b"\\n"),
            b'\r' => {}
            _ => out.push(b),
        }
    }
}

/// `MimeDir::unescapeParam` (RFC 6868).
pub(crate) fn unescape_param(s: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while i < s.len() {
        if s[i] == b'^' && i + 1 < s.len() {
            let r = match s[i + 1] {
                b'^' => Some(b'^'),
                b'n' => Some(b'\n'),
                b'\'' => Some(b'"'),
                _ => None,
            };
            if let Some(r) = r {
                out.push(r);
                i += 2;
                continue;
            }
        }
        out.push(s[i]);
        i += 1;
    }
    out
}

const B64: &[u8; 64] = b"ABCDEFGHIJKLMNOPQRSTUVWXYZabcdefghijklmnopqrstuvwxyz0123456789+/";

/// `base64_encode`.
pub(crate) fn base64_encode(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(data.len().div_ceil(3) * 4);
    for chunk in data.chunks(3) {
        let b = [
            chunk[0],
            *chunk.get(1).unwrap_or(&0),
            *chunk.get(2).unwrap_or(&0),
        ];
        let n = (u32::from(b[0]) << 16) | (u32::from(b[1]) << 8) | u32::from(b[2]);
        out.push(B64[(n >> 18) as usize & 63]);
        out.push(B64[(n >> 12) as usize & 63]);
        out.push(if chunk.len() > 1 {
            B64[(n >> 6) as usize & 63]
        } else {
            b'='
        });
        out.push(if chunk.len() > 2 {
            B64[n as usize & 63]
        } else {
            b'='
        });
    }
    out
}

/// Non-strict `base64_decode`: skips padding and every byte outside the alphabet,
/// and drops a trailing partial byte.
pub(crate) fn base64_decode(input: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(input.len() / 4 * 3);
    let mut pending = 0u8;
    let mut i = 0usize;
    for &c in input {
        let Some(ch) = B64.iter().position(|&x| x == c) else {
            continue;
        };
        let ch = ch as u8;
        match i % 4 {
            0 => pending = ch << 2,
            1 => {
                out.push(pending | (ch >> 4));
                pending = (ch & 0x0f) << 4;
            }
            2 => {
                out.push(pending | (ch >> 2));
                pending = (ch & 0x03) << 6;
            }
            _ => out.push(pending | ch),
        }
        i += 1;
    }
    out
}

/// `quoted_printable_decode`.
pub(crate) fn quoted_printable_decode(s: &[u8]) -> Vec<u8> {
    let at = |i: usize| s.get(i).copied().unwrap_or(0);
    let hex = |b: u8| (b as char).to_digit(16).map(|d| d as u8);
    let mut out = Vec::with_capacity(s.len());
    let mut i = 0;
    while at(i) != 0 {
        if at(i) != b'=' {
            out.push(at(i));
            i += 1;
            continue;
        }
        if let (Some(h), Some(l)) = (hex(at(i + 1)), hex(at(i + 2))) {
            out.push((h << 4) | l);
            i += 3;
            continue;
        }
        let mut k = 1;
        while matches!(at(i + k), b' ' | b'\t') {
            k += 1;
        }
        match (at(i + k), at(i + k + 1)) {
            (0, _) => i += k,
            (b'\r', b'\n') => i += k + 2,
            (b'\r' | b'\n', _) => i += k + 1,
            _ => {
                out.push(at(i));
                i += 1;
            }
        }
    }
    out
}

/// `mb_convert_encoding($s, 'UTF-8', $charset)` for ISO-8859-1 and Windows-1252.
pub(crate) fn to_utf8(s: &[u8], windows_1252: bool) -> Vec<u8> {
    const CP1252: [u16; 32] = [
        0x20AC, 0, 0x201A, 0x0192, 0x201E, 0x2026, 0x2020, 0x2021, 0x02C6, 0x2030, 0x0160, 0x2039,
        0x0152, 0, 0x017D, 0, 0, 0x2018, 0x2019, 0x201C, 0x201D, 0x2022, 0x2013, 0x2014, 0x02DC,
        0x2122, 0x0161, 0x203A, 0x0153, 0, 0x017E, 0x0178,
    ];
    let mut out = String::with_capacity(s.len());
    for &b in s {
        let c = if windows_1252 && (0x80..0xa0).contains(&b) {
            match CP1252[usize::from(b - 0x80)] {
                0 => '?',
                c => char::from_u32(u32::from(c)).unwrap_or('?'),
            }
        } else {
            char::from(b)
        };
        out.push(c);
    }
    out.into_bytes()
}

/// The numeric prefix PHP reads from a string, with whether it looked like a float.
fn numeric_prefix(s: &[u8]) -> (&[u8], bool) {
    let start = s
        .iter()
        .position(|b| !matches!(b, b' ' | b'\t' | b'\n' | b'\r' | 0x0b | 0x0c))
        .unwrap_or(s.len());
    let s = &s[start..];
    let mut i = 0;
    if matches!(s.first(), Some(b'+' | b'-')) {
        i += 1;
    }
    let int_digits = s[i..].iter().take_while(|b| b.is_ascii_digit()).count();
    i += int_digits;
    let mut is_float = false;
    let mut frac_digits = 0;
    if s.get(i) == Some(&b'.') {
        frac_digits = s[i + 1..].iter().take_while(|b| b.is_ascii_digit()).count();
        if int_digits + frac_digits > 0 {
            i += 1 + frac_digits;
            is_float = true;
        }
    }
    if int_digits + frac_digits == 0 {
        return (&s[..0], false);
    }
    if matches!(s.get(i), Some(b'e' | b'E')) {
        let mut j = i + 1;
        if matches!(s.get(j), Some(b'+' | b'-')) {
            j += 1;
        }
        let exp_digits = s[j..].iter().take_while(|b| b.is_ascii_digit()).count();
        if exp_digits > 0 {
            i = j + exp_digits;
            is_float = true;
        }
    }
    (&s[..i], is_float)
}

/// `(float) $s`.
pub(crate) fn float_cast(s: &[u8]) -> f64 {
    let (prefix, _) = numeric_prefix(s);
    std::str::from_utf8(prefix)
        .ok()
        .and_then(|p| p.parse().ok())
        .unwrap_or(0.0)
}

/// `(int) $s`.
pub(crate) fn int_cast(s: &[u8]) -> i64 {
    let (prefix, is_float) = numeric_prefix(s);
    let Ok(p) = std::str::from_utf8(prefix) else {
        return 0;
    };
    if is_float {
        let f: f64 = p.parse().unwrap_or(0.0);
        return if f.is_finite() { f as i64 } else { 0 };
    }
    p.parse::<i64>().unwrap_or_else(|_| {
        if p.is_empty() {
            0
        } else if p.starts_with('-') {
            i64::MIN
        } else {
            i64::MAX
        }
    })
}

/// `(string) $float` with PHP's default `precision` of 14.
pub(crate) fn float_to_string(v: f64) -> String {
    if v.is_nan() {
        return "NAN".into();
    }
    if v.is_infinite() {
        return if v > 0.0 { "INF" } else { "-INF" }.into();
    }
    if v == 0.0 {
        return if v.is_sign_negative() { "-0" } else { "0" }.into();
    }
    let sci = format!("{:.13e}", v.abs());
    let (mantissa, exp) = sci.split_once('e').unwrap_or((&sci, "0"));
    let exp: i32 = exp.parse().unwrap_or(0);
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let decpt = exp + 1;
    let sign = if v < 0.0 { "-" } else { "" };
    if !(-3..=14).contains(&decpt) {
        let (first, rest) = digits.split_at(1);
        let rest = if rest.is_empty() { "0" } else { rest };
        let esign = if decpt - 1 < 0 { '-' } else { '+' };
        return format!("{sign}{first}.{rest}E{esign}{}", (decpt - 1).abs());
    }
    if decpt <= 0 {
        return format!(
            "{sign}0.{}{digits}",
            "0".repeat(decpt.unsigned_abs() as usize)
        );
    }
    let decpt = decpt as usize;
    if digits.len() <= decpt {
        format!("{sign}{digits}{}", "0".repeat(decpt - digits.len()))
    } else {
        format!("{sign}{}.{}", &digits[..decpt], &digits[decpt..])
    }
}

/// `gmdate('Ymd\THis\Z')`.
pub(crate) fn utc_now_ical() -> String {
    let secs = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map_or(0, |d| d.as_secs() as i64);
    let (days, rem) = (secs.div_euclid(86_400), secs.rem_euclid(86_400));
    // Howard Hinnant's civil_from_days.
    let z = days + 719_468;
    let era = z.div_euclid(146_097);
    let doe = z.rem_euclid(146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let day = doy - (153 * mp + 2) / 5 + 1;
    let month = if mp < 10 { mp + 3 } else { mp - 9 };
    let year = yoe + era * 400 + i64::from(month <= 2);
    format!(
        "{year:04}{month:02}{day:02}T{:02}{:02}{:02}Z",
        rem / 3600,
        rem % 3600 / 60,
        rem % 60
    )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fold_never_splits_utf8_and_keeps_75_octet_lines() {
        let line = format!("NOTE:{}", "é".repeat(60));
        let folded = fold(line.as_bytes());
        for l in folded.split(|&b| b == b'\n') {
            let l = l.strip_suffix(b"\r").unwrap_or(l);
            assert!(l.len() <= 75, "{} octets", l.len());
            assert!(std::str::from_utf8(l).is_ok());
        }
        assert!(folded.ends_with(b"\r\n"));
    }

    #[test]
    fn php_float_strings() {
        assert_eq!(float_to_string(1.0), "1");
        assert_eq!(float_to_string(37.386013), "37.386013");
        assert_eq!(float_to_string(0.1 + 0.2), "0.3");
        assert_eq!(float_to_string(1e15), "1.0E+15");
        assert_eq!(float_to_string(0.0001), "0.0001");
        assert_eq!(float_to_string(0.00001), "1.0E-5");
        assert_eq!(float_to_string(-122.5), "-122.5");
        assert_eq!(float_cast(b" 12.5abc"), 12.5);
        assert_eq!(int_cast(b"1e3"), 1000);
        assert_eq!(int_cast(b"abc"), 0);
        assert_eq!(int_cast(b"3.9"), 3);
    }
}
