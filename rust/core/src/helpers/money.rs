//! PHP's `App\Helpers\MoneyHelper` and the `App\Traits\AmountFormatter` trait: amounts in minor
//! units (cents) written for people, for inputs, and parsed back.
//!
//! PHP formats with moneyphp/money and ICU 76 through `NumberFormatter`. `data/money.json` holds
//! what that reads: moneyphp's subunit of each currency in Monica's `currencies` table (none
//! for the six moneyphp doesn't know: BYR, HRK, LTL, MRO, VEF, ZWD), ICU's fraction digits for
//! each, and per Monica locale ICU's digits, separators, grouping and the text around the number
//! for each currency and sign. The generator checks these tables against `MoneyHelper` for every
//! locale, currency and a range of amounts. A locale Monica doesn't have uses its language's
//! table, else ICU's root locale.
//!
//! PHP takes a `Currency` model or id and falls back to the signed-in user's currency; here
//! callers pass the ISO code they resolved, or `None` for no currency.

use std::collections::HashMap;
use std::fmt;
use std::sync::LazyLock;

use regex::Regex;
use serde::Deserialize;

use super::locale::lang;

/// Why an amount could not be formatted or parsed, where PHP throws.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MoneyError {
    /// moneyphp doesn't know the currency (`UnknownCurrencyException`), or it isn't in
    /// Monica's `currencies` table.
    UnknownCurrency(String),
    /// `DecimalMoneyParser` couldn't read the input (`ParserException`).
    Unparsable(String),
}

impl fmt::Display for MoneyError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            MoneyError::UnknownCurrency(code) => write!(f, "Cannot find ISO currency {code}"),
            MoneyError::Unparsable(input) => write!(f, "Cannot parse \"{input}\" to Money."),
        }
    }
}

impl std::error::Error for MoneyError {}

#[derive(Deserialize)]
struct Data {
    subunits: HashMap<String, Option<u32>>,
    fraction_digits: HashMap<String, u32>,
    locales: HashMap<String, LocaleData>,
}

#[derive(Deserialize)]
struct LocaleData {
    /// The locale's digits zero to nine.
    digits: String,
    decimal: DecimalStyle,
    currency: CurrencyStyle,
    pattern: PatternStyle,
}

/// `NumberFormatter::DECIMAL`, for whole numbers.
#[derive(Deserialize)]
struct DecimalStyle {
    group: String,
    min_grouping: usize,
    negative: (String, String),
}

/// `NumberFormatter::CURRENCY`.
#[derive(Deserialize)]
struct CurrencyStyle {
    separator: String,
    group: String,
    min_grouping: usize,
    /// Positive prefix and suffix, then negative prefix and suffix, by currency.
    affixes: HashMap<String, (String, String, String, String)>,
}

/// `NumberFormatter::PATTERN_DECIMAL` with its default pattern, `#`.
#[derive(Deserialize)]
struct PatternStyle {
    separator: String,
    negative: (String, String),
    /// Minimum and maximum fraction digits where they aren't the currency's: the locale's own
    /// currency (GBP in en-GB, BRL in pt-BR, TWD in zh-TW).
    fraction_digits: HashMap<String, (usize, usize)>,
}

static DATA: LazyLock<Data> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/money.json"))
        .expect("data/money.json is the PHP app's money data")
});

fn locale_data(locale: &str) -> &'static LocaleData {
    let locales = &DATA.locales;
    locales
        .get(locale)
        .or_else(|| locales.get(&lang(locale)))
        .unwrap_or(&locales["root"])
}

/// `! $currency || ! $currency->iso`.
fn iso(currency: Option<&str>) -> Option<&str> {
    currency.filter(|iso| !iso.is_empty())
}

/// moneyphp's `ISOCurrencies::subunitFor`.
fn subunit(code: &str) -> Result<usize, MoneyError> {
    match DATA.subunits.get(code) {
        Some(Some(subunit)) => Ok(*subunit as usize),
        _ => Err(MoneyError::UnknownCurrency(code.to_owned())),
    }
}

/// `MoneyHelper::format`: the amount with its currency in `locale`'s way (`€5,038.29`,
/// `5 038,29 €`), or without a currency the amount itself, in minor units, as a grouped whole
/// number (`5,000` for 5000).
pub fn format(
    amount: Option<i64>,
    currency: Option<&str>,
    locale: &str,
) -> Result<String, MoneyError> {
    let amount = amount.unwrap_or(0);
    let data = locale_data(locale);
    let Some(code) = iso(currency) else {
        let style = &data.decimal;
        let number = group(
            &amount.unsigned_abs().to_string(),
            &style.group,
            style.min_grouping,
        );
        let number = glyphs(&number, &data.digits);
        return Ok(if amount < 0 {
            format!("{}{number}{}", style.negative.0, style.negative.1)
        } else {
            number
        });
    };
    let decimal = decimal_string(amount, subunit(code)?);
    let style = &data.currency;
    let (Some(affixes), Some(&digits)) = (style.affixes.get(code), DATA.fraction_digits.get(code))
    else {
        return Err(MoneyError::UnknownCurrency(code.to_owned()));
    };
    let (int, frac) = round_half_even(&decimal, digits as usize);
    let mut number = group(&int, &style.group, style.min_grouping);
    if !frac.is_empty() {
        number.push_str(&style.separator);
        number.push_str(&frac);
    }
    let number = glyphs(&number, &data.digits);
    let (prefix, suffix) = if amount < 0 {
        (&affixes.2, &affixes.3)
    } else {
        (&affixes.0, &affixes.1)
    };
    Ok(format!("{prefix}{number}{suffix}"))
}

/// `MoneyHelper::getValue`: the amount without currency for display, in `locale`'s digits and
/// decimal separator, without grouping (`5038,29`); without a currency, PHP's
/// `(string) ($amount / 100)`.
pub fn value(
    amount: Option<i64>,
    currency: Option<&str>,
    locale: &str,
) -> Result<String, MoneyError> {
    let Some(code) = iso(currency) else {
        return Ok(php_hundredth(amount.unwrap_or(0)));
    };
    let amount = amount.unwrap_or(0);
    let decimal = decimal_string(amount, subunit(code)?);
    let data = locale_data(locale);
    let style = &data.pattern;
    let Some(&digits) = DATA.fraction_digits.get(code) else {
        return Err(MoneyError::UnknownCurrency(code.to_owned()));
    };
    let digits = digits as usize;
    let (min, max) = style
        .fraction_digits
        .get(code)
        .copied()
        .unwrap_or((digits, digits));
    let (int, frac) = round_half_even(&decimal, max);
    let frac = format!("{}{}", &frac[..min], frac[min..].trim_end_matches('0'));
    let mut number = int;
    if !frac.is_empty() {
        number.push_str(&style.separator);
        number.push_str(&frac);
    }
    let number = glyphs(&number, &data.digits);
    Ok(if amount < 0 {
        format!("{}{number}{}", style.negative.0, style.negative.1)
    } else {
        number
    })
}

/// `MoneyHelper::exchangeValue`: the amount as an input shows it, `5038.29`; without a
/// currency, PHP's `(string) ($amount / 100)`.
pub fn exchange_value(amount: Option<i64>, currency: Option<&str>) -> Result<String, MoneyError> {
    match iso(currency) {
        Some(code) => Ok(decimal_string(amount.unwrap_or(0), subunit(code)?)),
        None => Ok(php_hundredth(amount.unwrap_or(0))),
    }
}

/// `MoneyHelper::parseInput`: an input such as `5038.29` in minor units. With a currency, as
/// moneyphp's `DecimalMoneyParser` reads it (rounding extra digits half up); without, PHP's
/// `(int) ((float) $exchange * 100)`, which truncates (`5038.29` gives 503828) and reads any
/// leading number.
pub fn parse_input(exchange: &str, currency: Option<&str>) -> Result<i64, MoneyError> {
    match iso(currency) {
        Some(code) => parse_decimal(exchange, code),
        None => Ok(php_float_to_int(php_float(exchange) * 100.0)),
    }
}

/// The `AmountFormatter` trait of the Debt and Gift models: an `amount` column in minor units
/// and a currency. The model's `currency_iso` is its currency, else the signed-in user's, as
/// PHP's `MoneyHelper::getCurrency` falls back.
pub trait AmountFormatter {
    /// The `amount` column.
    fn raw_amount(&self) -> Option<i64>;

    /// The ISO code of the amount's currency, or `None`.
    fn currency_iso(&self) -> Option<&str>;

    /// `getAmountAttribute`: the exchange value, `None` for no or a zero amount.
    fn amount(&self) -> Result<Option<String>, MoneyError> {
        match self.raw_amount() {
            None | Some(0) => Ok(None),
            amount => exchange_value(amount, self.currency_iso()).map(Some),
        }
    }

    /// `getValueAttribute`: the value without currency, "" for no or a zero amount.
    fn value(&self, locale: &str) -> Result<String, MoneyError> {
        match self.raw_amount() {
            None | Some(0) => Ok(String::new()),
            amount => value(amount, self.currency_iso(), locale),
        }
    }

    /// `getDisplayValueAttribute`: the amount with currency, "" for no or a zero amount.
    fn display_value(&self, locale: &str) -> Result<String, MoneyError> {
        match self.raw_amount() {
            None | Some(0) => Ok(String::new()),
            amount => format(amount, self.currency_iso(), locale),
        }
    }

    /// `setAmountAttribute`: the `amount` column for an input value.
    fn parse_amount(&self, input: &str) -> Result<i64, MoneyError> {
        parse_input(input, self.currency_iso())
    }
}

/// moneyphp's `DecimalMoneyFormatter`: `amount` minor units with `subunit` fraction digits.
fn decimal_string(amount: i64, subunit: usize) -> String {
    let base = amount.unsigned_abs().to_string();
    let formatted = if base.len() > subunit {
        let (int, frac) = base.split_at(base.len() - subunit);
        if frac.is_empty() {
            int.to_owned()
        } else {
            format!("{int}.{frac}")
        }
    } else {
        format!("0.{base:0>subunit$}")
    };
    if amount < 0 {
        format!("-{formatted}")
    } else {
        formatted
    }
}

/// ICU's rounding of a decimal string to `digits` fraction digits, half to even: the integer
/// digits and the fraction digits, without the sign.
fn round_half_even(decimal: &str, digits: usize) -> (String, String) {
    let decimal = decimal.trim_start_matches('-');
    let (int, frac) = decimal.split_once('.').unwrap_or((decimal, ""));
    let frac = format!("{frac:0<digits$}");
    let (kept_frac, rest) = frac.split_at(digits);
    let mut kept: Vec<u8> = format!("{int}{kept_frac}").into_bytes();
    let rest = rest.as_bytes();
    let last_odd = kept.last().is_some_and(|d| (d - b'0') % 2 == 1);
    let round_up = match rest.first() {
        Some(b'6'..=b'9') => true,
        Some(b'5') => rest[1..].iter().any(|d| *d != b'0') || last_odd,
        _ => false,
    };
    if round_up {
        let mut i = kept.len();
        loop {
            if i == 0 {
                kept.insert(0, b'1');
                break;
            }
            i -= 1;
            if kept[i] == b'9' {
                kept[i] = b'0';
            } else {
                kept[i] += 1;
                break;
            }
        }
    }
    let kept = String::from_utf8(kept).unwrap_or_default();
    let (int, frac) = kept.split_at(kept.len() - digits);
    let int = if int.is_empty() { "0" } else { int };
    (int.to_owned(), frac.to_owned())
}

/// Group integer digits by three from the right, when there are at least `3 + min_grouping`
/// of them; 0 means never.
fn group(int: &str, separator: &str, min_grouping: usize) -> String {
    if min_grouping == 0 || int.len() < 3 + min_grouping {
        return int.to_owned();
    }
    let mut out = String::new();
    for (i, digit) in int.chars().enumerate() {
        if i > 0 && (int.len() - i).is_multiple_of(3) {
            out.push_str(separator);
        }
        out.push(digit);
    }
    out
}

/// Replace ASCII digits with the locale's.
fn glyphs(number: &str, digits: &str) -> String {
    let digits: Vec<char> = digits.chars().collect();
    number
        .chars()
        .map(|c| c.to_digit(10).map_or(c, |d| digits[d as usize]))
        .collect()
}

/// PHP's `(string) ($amount / 100)`: an integer when it divides, else a float written with
/// PHP's default `precision` of 14 significant digits.
fn php_hundredth(amount: i64) -> String {
    if amount % 100 == 0 {
        return (amount / 100).to_string();
    }
    php_float_string(amount as f64 / 100.0)
}

/// PHP's `(string) $float` at `precision` 14 (`%.14G`).
fn php_float_string(value: f64) -> String {
    let scientific = format!("{value:.13e}");
    let (mantissa, exponent) = scientific.split_once('e').unwrap_or((&scientific, "0"));
    let exponent: i32 = exponent.parse().unwrap_or(0);
    let negative = mantissa.starts_with('-');
    let digits: String = mantissa.chars().filter(char::is_ascii_digit).collect();
    let digits = digits.trim_end_matches('0');
    let digits = if digits.is_empty() { "0" } else { digits };
    let sign = if negative { "-" } else { "" };
    if !(-4..14).contains(&exponent) {
        let (first, rest) = digits.split_at(1);
        let dot = if rest.is_empty() { "" } else { "." };
        let exp_sign = if exponent < 0 { '-' } else { '+' };
        return format!("{sign}{first}{dot}{rest}E{exp_sign}{}", exponent.abs());
    }
    let point = exponent + 1;
    if point <= 0 {
        format!("{sign}0.{}{digits}", "0".repeat((-point) as usize))
    } else if point as usize >= digits.len() {
        format!(
            "{sign}{digits}{}",
            "0".repeat(point as usize - digits.len())
        )
    } else {
        let (int, frac) = digits.split_at(point as usize);
        format!("{sign}{int}.{frac}")
    }
}

static LEADING_NUMBER: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^[ \t\n\r\x0B\x0C]*([+-]?(?:[0-9]+(?:\.[0-9]*)?|\.[0-9]+)(?:[eE][+-]?[0-9]+)?)")
        .expect("a valid pattern")
});

/// PHP's `(float) $string`: its leading number, or 0.
fn php_float(input: &str) -> f64 {
    LEADING_NUMBER
        .captures(input)
        .and_then(|c| c[1].parse().ok())
        .unwrap_or(0.0)
}

/// PHP's `(int) $float`: truncated, 0 when not finite, and modulo 2⁶⁴ when out of range.
fn php_float_to_int(value: f64) -> i64 {
    if !value.is_finite() {
        return 0;
    }
    const TWO_POW_63: f64 = 9_223_372_036_854_775_808.0;
    if (-TWO_POW_63..TWO_POW_63).contains(&value) {
        return value as i64;
    }
    let two_pow_64 = 2.0 * TWO_POW_63;
    let mut modulo = value % two_pow_64;
    if modulo < 0.0 {
        modulo += two_pow_64;
    }
    if modulo >= TWO_POW_63 {
        modulo -= two_pow_64;
    }
    modulo as i64
}

static DECIMAL_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?P<sign>-)?(?P<digits>[0-9]+)?\.?(?P<fraction>[0-9]+)?$")
        .expect("a valid pattern")
});

/// moneyphp's `DecimalMoneyParser::parse`, then PHP's `(int)` of the amount.
fn parse_decimal(input: &str, code: &str) -> Result<i64, MoneyError> {
    let decimal = input.trim_matches([' ', '\t', '\n', '\r', '\0', '\u{B}']);
    if decimal.is_empty() {
        return Ok(0);
    }
    let unparsable = || MoneyError::Unparsable(decimal.to_owned());
    let captures = DECIMAL_PATTERN.captures(decimal).ok_or_else(unparsable)?;
    // PHP sets a group that didn't take part to "" when a later one did.
    let fraction = captures.name("fraction").map(|m| m.as_str());
    let digits = captures
        .name("digits")
        .map(|m| m.as_str())
        .or(fraction.map(|_| ""))
        .ok_or_else(unparsable)?;
    let negative = captures.name("sign").is_some();
    let mut value = format!("{}{digits}", if negative { "-" } else { "" });
    let subunit = subunit(code)?;
    if let Some(fraction) = fraction {
        let fraction_digits = fraction.len();
        value.push_str(fraction);
        value = round_money_value(value, subunit, fraction_digits);
        if fraction_digits > subunit {
            // substr($decimal, 0, $subunit - $fractionDigits)
            let end = value.len().saturating_sub(fraction_digits - subunit);
            value.truncate(end);
        } else {
            value.push_str(&"0".repeat(subunit - fraction_digits));
        }
    } else {
        value.push_str(&"0".repeat(subunit));
    }
    let value = match value.strip_prefix('-') {
        Some(rest) if negative => format!("-{}", rest.trim_start_matches('0')),
        _ => value.trim_start_matches('0').to_owned(),
    };
    if value.is_empty() || value == "-" {
        return Ok(0);
    }
    // (int) of a numeric string saturates.
    Ok(value.parse::<i64>().unwrap_or(if value.starts_with('-') {
        i64::MIN
    } else {
        i64::MAX
    }))
}

/// moneyphp's `Number::roundMoneyValue`, digit by digit as PHP does it.
fn round_money_value(value: String, target_digits: usize, having_digits: usize) -> String {
    let mut bytes = value.into_bytes();
    let length = bytes.len();
    let should_round = target_digits < having_digits && length + target_digits > having_digits;
    if should_round && bytes[length - having_digits + target_digits] >= b'5' {
        let mut position = length - having_digits + target_digits;
        let mut addend = 1u8;
        while position > 0 {
            let current = bytes[position - 1];
            let new_value = if current.is_ascii_digit() {
                current - b'0'
            } else {
                0
            } + addend;
            if new_value >= 10 {
                bytes[position - 1] = b'0' + new_value % 10;
                addend = new_value / 10;
                position -= 1;
                if position == 0 {
                    bytes.insert(0, b'0' + addend);
                }
            } else {
                if current == b'-' {
                    bytes[position - 1] = b'0' + new_value;
                    bytes.insert(0, b'-');
                } else {
                    bytes[position - 1] = b'0' + new_value;
                }
                break;
            }
        }
    }
    String::from_utf8(bytes).unwrap_or_default()
}

#[cfg(test)]
mod tests;
