use laravel::model::{BelongsTo, Column, model};
use laravel::time::Timestamp;

use crate::helpers::countries;
use crate::models::Account;
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Account\Place`: a postal address, which an
/// [`Address`](crate::models::Address) or an activity points to.
///
/// Not yet ported: `account` (`Account`) and `weathers` (`Weather`).
#[model(table = "places")]
pub struct Place {
    pub id: i64,
    pub account_id: i64,
    pub street: Option<String>,
    pub city: Option<String>,
    pub province: Option<String>,
    pub postal_code: Option<String>,
    /// The ISO 3166-1 alpha-2 or alpha-3 code.
    pub country: Option<String>,
    pub latitude: Option<f64>,
    pub longitude: Option<f64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

impl AccountScoped for Place {
    const ACCOUNT_ID: Column<Self, i64> = Place::account_id;
}

impl Place {
    /// PHP's `getAddressAsString()`: street, city, province, postal code and country name joined
    /// by spaces, with runs of whitespace collapsed, or `None` when every part is missing.
    ///
    /// The country name is in `locale`, the signed-in user's locale, as PHP's
    /// `CountriesHelper::get` gives it (`""` for an unknown code).
    ///
    /// As in PHP, a missing street leaves a leading space (`" Paris"`), and an empty `country`
    /// adds a space without a name.
    pub fn address_as_string(&self, locale: &str) -> Option<String> {
        // PHP starts with the street and prefixes every later part with a space.
        let mut address = String::new();
        if let Some(street) = &self.street {
            address.push_str(street);
        }
        for part in [&self.city, &self.province, &self.postal_code]
            .into_iter()
            .flatten()
        {
            address.push(' ');
            address.push_str(part);
        }
        if self.country.is_some() {
            address.push(' ');
            address.push_str(&self.country_name(locale).unwrap_or_default());
        }

        // PHP's `empty()` is also true for "0".
        if address.is_empty() || address == "0" {
            return None;
        }

        Some(collapse_whitespace(&address))
    }

    /// PHP's `getCountryName()`: the name of the `country` code in `locale`
    /// ([`countries::get`]), or `None` when `country` is `NULL` or empty.
    pub fn country_name(&self, locale: &str) -> Option<String> {
        self.country
            .as_deref()
            .filter(|country| !country.is_empty() && *country != "0")
            .map(|country| countries::get(country, locale))
    }

    /// PHP's `getGoogleMapAddress()`: a Google Maps link that searches for
    /// [`address_as_string`](Self::address_as_string).
    pub fn google_map_address(&self, locale: &str) -> String {
        let place = self.address_as_string(locale).unwrap_or_default();
        format!("https://www.google.com/maps/place/{}", urlencode(&place))
    }

    /// PHP's `getGoogleMapsAddressWithLatitude()`: a Google Maps link to the coordinates. As in
    /// PHP, a missing latitude is empty and a missing longitude is `0`.
    pub fn google_maps_address_with_latitude(&self) -> String {
        format!(
            "http://maps.google.com/maps?q={},{}",
            self.latitude.map(php_float).unwrap_or_default(),
            php_float(self.longitude.unwrap_or(0.0)),
        )
    }
}

/// PHP's `preg_replace('/\s+/', ' ', ..)`: `\s` without the `u` flag is ASCII whitespace,
/// including the vertical tab.
fn collapse_whitespace(text: &str) -> String {
    let mut collapsed = String::with_capacity(text.len());
    let mut in_space = false;
    for c in text.chars() {
        if matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r') {
            if !in_space {
                collapsed.push(' ');
            }
            in_space = true;
        } else {
            collapsed.push(c);
            in_space = false;
        }
    }
    collapsed
}

/// PHP's `urlencode`: letters, digits, `-`, `_` and `.` stay, a space becomes `+`, and every other
/// byte is `%XX`.
fn urlencode(text: &str) -> String {
    let mut encoded = String::with_capacity(text.len());
    for byte in text.bytes() {
        match byte {
            b'A'..=b'Z' | b'a'..=b'z' | b'0'..=b'9' | b'-' | b'_' | b'.' => {
                encoded.push(char::from(byte));
            }
            b' ' => encoded.push('+'),
            _ => encoded.push_str(&format!("%{byte:02X}")),
        }
    }
    encoded
}

/// A float as PHP converts it to a string with the default `precision` of 14: at most 14
/// significant digits, without trailing zeros, and `1.0E+25` notation outside `1e-5..1e15`.
fn php_float(value: f64) -> String {
    const PRECISION: i32 = 14;

    if value == 0.0 {
        return if value.is_sign_negative() { "-0" } else { "0" }.to_owned();
    }
    if value.is_nan() {
        return "NAN".to_owned();
    }
    if value.is_infinite() {
        return if value < 0.0 { "-INF" } else { "INF" }.to_owned();
    }

    // Round to 14 significant digits first, so the exponent is that of the rounded value.
    let scientific = format!("{:.*e}", (PRECISION - 1) as usize, value);
    let (mantissa, exponent) = scientific
        .split_once('e')
        .expect("`{:e}` always writes an exponent");
    let exponent: i32 = exponent.parse().expect("the exponent is a number");

    if !(-4..PRECISION).contains(&exponent) {
        let (sign, digits) = match mantissa.strip_prefix('-') {
            Some(digits) => ("-", digits),
            None => ("", mantissa),
        };
        let (first, rest) = digits.split_once('.').unwrap_or((digits, ""));
        let rest = rest.trim_end_matches('0');
        let rest = if rest.is_empty() { "0" } else { rest };
        let exponent_sign = if exponent < 0 { '-' } else { '+' };
        return format!("{sign}{first}.{rest}E{exponent_sign}{}", exponent.abs());
    }

    let decimals = usize::try_from(PRECISION - 1 - exponent).unwrap_or(0);
    let fixed = format!("{value:.decimals$}");
    if fixed.contains('.') {
        fixed.trim_end_matches('0').trim_end_matches('.').to_owned()
    } else {
        fixed
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Expected values from PHP 8.2's `(string)` cast.
    #[test]
    fn floats_convert_to_strings_as_in_php() {
        for (value, php) in [
            (24.197611, "24.197611"),
            (120.780512, "120.780512"),
            (120.0, "120"),
            (-33.5, "-33.5"),
            (0.1 + 0.2, "0.3"),
            (1.0 / 3.0, "0.33333333333333"),
            (0.0001, "0.0001"),
            (0.00001, "1.0E-5"),
            (123_456_789_012_345.0, "1.2345678901234E+14"),
            (99_999_999_999_999.0, "99999999999999"),
            (1e25, "1.0E+25"),
            (-0.0, "-0"),
        ] {
            assert_eq!(php_float(value), php, "{value:?}");
        }
    }

    #[test]
    fn urlencode_matches_php() {
        assert_eq!(
            urlencode("12 beverly hills 90210 United States"),
            "12+beverly+hills+90210+United+States"
        );
        assert_eq!(urlencode("a-b_c.d~é/&"), "a-b_c.d%7E%C3%A9%2F%26");
    }
}
