//! The part of giggsey/libphonenumber-for-php 8.13 that `LocaleHelper::formatTelephoneNumberByISO`
//! runs: `PhoneNumberUtil::parse` and `format`, ported line by line with PHP's quirks, over PHP's
//! own metadata in `data/phone_metadata.json`.
//!
//! The phonenumber crate was tried first: even loaded with PHP's metadata, its parser drops or
//! changes digits PHP keeps (`+39 06 1234 5678` became `+39 612345678`), so it is not used.
//!
//! PHP mixes character offsets (`Matcher`, `mb_*`) with byte offsets (`substr`); where a
//! character offset cuts a multi-byte character PHP gets invalid UTF-8, which its `/u` regular
//! expressions reject, so those inputs fail to parse here too.

use std::collections::{BTreeMap, HashMap};
use std::sync::{LazyLock, OnceLock};

use regex::{Captures, Regex};
use serde::Deserialize;

/// PHP's `PhoneNumberFormat`.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PhoneNumberFormat {
    /// `+12025550191`.
    E164,
    /// `+1 202-555-0191`, PHP's default.
    International,
    /// `(202) 555-0191`.
    National,
    /// `tel:+1-202-555-0191`.
    Rfc3966,
}

const MIN_LENGTH_FOR_NSN: usize = 2;
const MAX_LENGTH_FOR_NSN: usize = 17;
const MAX_INPUT_STRING_LENGTH: usize = 250;
const MAX_LENGTH_COUNTRY_CODE: usize = 3;
const PLUS_CHARS: &str = "+＋";
const RFC3966_EXTN_PREFIX: &str = ";ext=";
const RFC3966_PREFIX: &str = "tel:";
const RFC3966_PHONE_CONTEXT: &str = ";phone-context=";
const RFC3966_ISDN_SUBADDRESS: &str = ";isub=";
const DEFAULT_EXTN_PREFIX: &str = " ext. ";
const VALID_PUNCTUATION: &str = "\\-x\u{2010}-\u{2015}\u{2212}\u{30FC}\u{FF0D}-\u{FF0F} \u{A0}\u{AD}\u{200B}\u{2060}\u{3000}()\u{FF08}\u{FF09}\u{FF3B}\u{FF3D}.\\[\\]/~\u{2053}\u{223C}";

/// A regular expression with PHP's `/ui` flags, as libphonenumber builds them.
fn ui(pattern: &str) -> Regex {
    Regex::new(&format!("(?i){pattern}")).expect("a libphonenumber pattern")
}

/// A regular expression without flags, as `Matcher`'s replacements and a few constants run.
fn plain(pattern: &str) -> Regex {
    Regex::new(pattern).expect("a libphonenumber pattern")
}

fn extn_digits(max: usize) -> String {
    format!("(\\p{{Nd}}{{1,{max}}})")
}

/// `PhoneNumberUtil::createExtnPattern(true)`.
static EXTN_PATTERNS_FOR_PARSING: LazyLock<String> = LazyLock::new(|| {
    let separators = "[ \u{A0}\\t,]*";
    let after_label = "[:\\.\u{FF0E}]?[ \u{A0}\\t,-]*";
    let explicit_labels = "(?:e?xt(?:ensi(?:o\u{301}?|\u{F3}))?n?|\u{FF45}?\u{FF58}\u{FF54}\u{FF4E}?|\u{434}\u{43E}\u{431}|anexo)";
    let ambiguous_labels = "(?:[x\u{FF58}#\u{FF03}~\u{FF5E}]|int|\u{FF49}\u{FF4E}\u{FF54})";
    let rfc = format!("{RFC3966_EXTN_PREFIX}{}", extn_digits(20));
    let explicit = format!(
        "{separators}{explicit_labels}{after_label}{}#?",
        extn_digits(20)
    );
    let ambiguous = format!(
        "{separators}{ambiguous_labels}{after_label}{}#?",
        extn_digits(9)
    );
    let american = format!("[- ]+{}#", extn_digits(6));
    let no_comma = "[ \u{A0}\\t]*";
    let auto_dialling = format!("{no_comma}(?:,{{2}}|;){after_label}{}#?", extn_digits(15));
    let only_commas = format!("{no_comma}(?:,)+{after_label}{}#?", extn_digits(9));
    format!("{rfc}|{explicit}|{ambiguous}|{american}|{auto_dialling}|{only_commas}")
});

static EXTN_PATTERN: LazyLock<Regex> =
    LazyLock::new(|| ui(&format!("(?:{})$", *EXTN_PATTERNS_FOR_PARSING)));

static VALID_PHONE_NUMBER_PATTERN: LazyLock<Regex> = LazyLock::new(|| {
    let valid = format!(
        "[{PLUS_CHARS}]*(?:[{VALID_PUNCTUATION}*]*[\\p{{Nd}}]){{3,}}[{VALID_PUNCTUATION}*A-Za-z\\p{{Nd}}]*"
    );
    ui(&format!(
        "^[\\p{{Nd}}]{{{MIN_LENGTH_FOR_NSN}}}$|^{valid}(?:{})?$",
        *EXTN_PATTERNS_FOR_PARSING
    ))
});

static VALID_START_CHAR: LazyLock<Regex> =
    LazyLock::new(|| ui(&format!("[{PLUS_CHARS}\\p{{Nd}}]")));
static UNWANTED_END_CHAR: LazyLock<Regex> = LazyLock::new(|| ui("[^\\p{Nd}A-Za-z#]+$"));
static SECOND_NUMBER_START: LazyLock<Regex> = LazyLock::new(|| plain("[\\\\/] *x"));
static PLUS_CHARS_PATTERN: LazyLock<Regex> = LazyLock::new(|| ui(&format!("^[{PLUS_CHARS}]+")));
static VALID_ALPHA_PHONE: LazyLock<Regex> = LazyLock::new(|| ui("^(?:(?:.*?[A-Za-z]){3}.*)$"));
static CAPTURING_DIGIT: LazyLock<Regex> = LazyLock::new(|| ui("(\\p{Nd})"));
static FIRST_GROUP: LazyLock<Regex> = LazyLock::new(|| plain("(\\$\\d)"));
/// `SEPARATOR_PATTERN` as `Matcher::replaceAll` runs it, without `/u`: formatted numbers are
/// ASCII, and of the class only its ASCII characters can match them.
static SEPARATOR: LazyLock<Regex> = LazyLock::new(|| plain("[-x ().\\[\\]/~]+"));
static RFC3966_GLOBAL_NUMBER_DIGITS: LazyLock<Regex> = LazyLock::new(|| {
    let digit = "(\\p{Nd}|[\\-\\.\\(\\)]?)";
    ui(&format!("^\\+{digit}*\\p{{Nd}}{digit}*$"))
});
static RFC3966_DOMAINNAME: LazyLock<Regex> = LazyLock::new(|| {
    let alphanum = "A-Za-z\\p{Nd}";
    let label = format!("[{alphanum}]+((\\-)*[{alphanum}])*");
    let top = format!("[A-Za-z]+((\\-)*[{alphanum}])*");
    ui(&format!("^({label}\\.)*{top}\\.?$"))
});

#[derive(Deserialize)]
struct Data {
    country_codes: BTreeMap<u16, Vec<String>>,
    territories: Vec<Territory>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Territory {
    id: String,
    country_code: u16,
    international_prefix: Option<String>,
    national_prefix_for_parsing: Option<String>,
    national_prefix_transform_rule: Option<String>,
    preferred_extn_prefix: Option<String>,
    general_desc: GeneralDesc,
    number_format: Vec<NumberFormat>,
    intl_number_format: Vec<NumberFormat>,
    #[serde(skip)]
    compiled: OnceLock<Compiled>,
}

#[derive(Deserialize)]
#[serde(rename_all = "PascalCase")]
struct GeneralDesc {
    national_number_pattern: Option<String>,
    possible_length: Vec<i32>,
    possible_length_local_only: Vec<i32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct NumberFormat {
    pattern: String,
    format: String,
    leading_digits_patterns: Vec<String>,
    national_prefix_formatting_rule: Option<String>,
}

/// A territory's patterns, compiled on first use.
struct Compiled {
    international_prefix: Option<Matcher>,
    national_prefix_for_parsing: Option<Matcher>,
    general: Option<Matcher>,
    formats: Vec<CompiledFormat>,
    intl_formats: Vec<CompiledFormat>,
}

struct CompiledFormat {
    leading_digits: Option<Matcher>,
    pattern: Matcher,
}

/// libphonenumber's `Matcher` over one pattern: `lookingAt`, `matches`, and the replacements,
/// which PHP runs with `/x` only (no metadata pattern has whitespace or `#`).
struct Matcher {
    looking_at: Regex,
    matches: Regex,
    replace: Regex,
}

impl Matcher {
    fn new(pattern: &str) -> Self {
        // PHP adds `/ui`; metadata patterns are digits only, so `i` changes nothing.
        let build = |p: String| Regex::new(&p).expect("a libphonenumber metadata pattern");
        Matcher {
            looking_at: build(format!("^(?:{pattern})")),
            matches: build(format!("^(?:{pattern})$")),
            replace: build(pattern.to_owned()),
        }
    }

    fn looking_at<'s>(&self, subject: &'s str) -> Option<Captures<'s>> {
        self.looking_at.captures(subject)
    }

    fn matches(&self, subject: &str) -> bool {
        self.matches.is_match(subject)
    }
}

impl Territory {
    fn compiled(&self) -> &Compiled {
        self.compiled.get_or_init(|| {
            let formats = |formats: &[NumberFormat]| {
                formats
                    .iter()
                    .map(|f| CompiledFormat {
                        leading_digits: f.leading_digits_patterns.last().map(|p| Matcher::new(p)),
                        pattern: Matcher::new(&f.pattern),
                    })
                    .collect()
            };
            let non_empty =
                |p: &Option<String>| p.as_deref().filter(|p| !p.is_empty()).map(Matcher::new);
            Compiled {
                international_prefix: non_empty(&self.international_prefix),
                national_prefix_for_parsing: non_empty(&self.national_prefix_for_parsing),
                general: non_empty(&self.general_desc.national_number_pattern),
                formats: formats(&self.number_format),
                intl_formats: formats(&self.intl_number_format),
            }
        })
    }

    /// `RegexBasedMatcher::matchNationalNumber($number, $generalDesc, false)`.
    fn matches_general(&self, number: &str) -> bool {
        self.compiled()
            .general
            .as_ref()
            .is_some_and(|m| m.matches(number))
    }
}

struct Metadata {
    country_codes: BTreeMap<u16, Vec<String>>,
    regions: HashMap<String, Territory>,
    non_geo: HashMap<u16, Territory>,
}

static METADATA: LazyLock<Metadata> = LazyLock::new(|| {
    let data: Data = serde_json::from_str(include_str!("../data/phone_metadata.json"))
        .expect("data/phone_metadata.json is PHP's phone metadata");
    let mut regions = HashMap::new();
    let mut non_geo = HashMap::new();
    for territory in data.territories {
        if territory.id == "001" {
            non_geo.insert(territory.country_code, territory);
        } else {
            regions.insert(territory.id.clone(), territory);
        }
    }
    Metadata {
        country_codes: data.country_codes,
        regions,
        non_geo,
    }
});

impl Metadata {
    /// `getMetadataForRegion`, which only knows supported regions (not `001`).
    fn region(&self, region: Option<&str>) -> Option<&Territory> {
        self.regions.get(region?)
    }

    /// `getRegionCodeForCountryCode`.
    fn region_for_code(&self, code: u16) -> &str {
        self.country_codes
            .get(&code)
            .map_or("ZZ", |r| r[0].as_str())
    }

    /// `getMetadataForRegionOrCallingCode`.
    fn for_region_or_code(&self, code: u16, region: &str) -> Option<&Territory> {
        if region == "001" {
            self.non_geo.get(&code)
        } else {
            self.regions.get(region)
        }
    }
}

/// A parsed number: PHP's `PhoneNumber`, with the fields formatting reads.
struct PhoneNumber {
    country_code: u16,
    national_number: String,
    extension: String,
    italian_leading_zero: bool,
    number_of_leading_zeros: usize,
}

/// Any `NumberParseException`: the caller only needs to know parsing failed.
struct ParseError;

/// `PhoneNumberUtil::parse($tel, $region)`; `region` is upper case.
fn parse(number: &str, region: Option<&str>) -> Result<PhoneNumber, ParseError> {
    let meta = &*METADATA;
    let number = number.trim_matches([' ', '\t', '\n', '\r', '\0', '\u{B}']);
    if number.chars().count() > MAX_INPUT_STRING_LENGTH {
        return Err(ParseError);
    }
    let mut national = build_national_number_for_parsing(number)?;
    if !is_viable_phone_number(&national) {
        return Err(ParseError);
    }
    // checkRegionForParsing.
    let valid_region = region.filter(|r| meta.regions.contains_key(*r));
    if valid_region.is_none() && !PLUS_CHARS_PATTERN.is_match(&national) {
        return Err(ParseError);
    }
    let extension = maybe_strip_extension(&mut national);

    let mut region_meta = meta.region(valid_region);
    let mut normalized = String::new();
    let mut country_code = match maybe_extract_country_code(&national, region_meta, &mut normalized)
    {
        Ok(code) => code,
        Err(CountryCodeError::InvalidCountryCode) if PLUS_CHARS_PATTERN.is_match(&national) => {
            let end = PLUS_CHARS_PATTERN
                .find(&national)
                .map_or(0, |m| m.as_str().chars().count());
            // PHP cuts the plus signs with the character count as a byte count.
            let rest = national.get(end..).ok_or(ParseError)?;
            let code = maybe_extract_country_code(rest, region_meta, &mut normalized)
                .map_err(|_| ParseError)?;
            if code == 0 {
                return Err(ParseError);
            }
            code
        }
        Err(_) => return Err(ParseError),
    };
    if country_code != 0 {
        let number_region = meta.region_for_code(country_code);
        if Some(number_region) != region {
            region_meta = meta.for_region_or_code(country_code, number_region);
        }
    } else {
        normalized.push_str(&normalize(&national));
        if region.is_some() {
            // An invalid region only gets here with a plus sign, which sets the code.
            country_code = region_meta.ok_or(ParseError)?.country_code;
        }
    }
    if normalized.chars().count() < MIN_LENGTH_FOR_NSN {
        return Err(ParseError);
    }
    if let Some(territory) = region_meta {
        let mut potential = normalized.clone();
        maybe_strip_national_prefix(&mut potential, territory);
        if !matches!(
            test_number_length(&potential, territory),
            Length::TooShort | Length::PossibleLocalOnly | Length::Invalid
        ) {
            normalized = potential;
        }
    }
    let length = normalized.chars().count();
    if !(MIN_LENGTH_FOR_NSN..=MAX_LENGTH_FOR_NSN).contains(&length) {
        return Err(ParseError);
    }
    let mut phone = PhoneNumber {
        country_code,
        national_number: String::new(),
        extension,
        italian_leading_zero: false,
        number_of_leading_zeros: 1,
    };
    // setItalianLeadingZerosForPhoneNumber.
    let bytes = normalized.as_bytes();
    if bytes.len() > 1 && bytes[0] == b'0' {
        phone.italian_leading_zero = true;
        let mut zeros = 1;
        while zeros < bytes.len() - 1 && bytes[zeros] == b'0' {
            zeros += 1;
        }
        phone.number_of_leading_zeros = zeros;
    }
    let trimmed = normalized.trim_start_matches('0');
    phone.national_number = if trimmed.is_empty() {
        "0".to_owned()
    } else {
        trimmed.to_owned()
    };
    Ok(phone)
}

/// `buildNationalNumberForParsing`.
fn build_national_number_for_parsing(number: &str) -> Result<String, ParseError> {
    let mut national = String::new();
    if let Some(index) = number.find(RFC3966_PHONE_CONTEXT) {
        let start = index + RFC3966_PHONE_CONTEXT.len();
        // extractPhoneContext compares a byte offset with mb_strlen.
        let context = if start >= number.chars().count() {
            ""
        } else {
            let rest = number.get(start..).ok_or(ParseError)?;
            rest.split(';').next().unwrap_or_default()
        };
        if context.is_empty()
            || !(RFC3966_GLOBAL_NUMBER_DIGITS.is_match(context)
                || RFC3966_DOMAINNAME.is_match(context))
        {
            return Err(ParseError);
        }
        if context.starts_with('+') {
            national.push_str(context);
        }
        let from = number
            .find(RFC3966_PREFIX)
            .map_or(0, |i| i + RFC3966_PREFIX.len());
        // PHP's substr with a negative length when the prefix comes after the context.
        national.push_str(php_substr(number, from, index as isize - from as isize));
    } else {
        national.push_str(&extract_possible_number(number)?);
    }
    if let Some(index) = national.find(RFC3966_ISDN_SUBADDRESS).filter(|i| *i > 0) {
        national.truncate(index);
    }
    Ok(national)
}

/// PHP's `substr($s, $start, $length)` on bytes, for the offsets this port passes.
fn php_substr(s: &str, start: usize, length: isize) -> &str {
    let end = if length >= 0 {
        (start + length as usize).min(s.len())
    } else {
        (s.len() as isize + length).max(start as isize) as usize
    };
    s.get(start.min(s.len())..end).unwrap_or_default()
}

/// `extractPossibleNumber`.
fn extract_possible_number(number: &str) -> Result<String, ParseError> {
    let Some(start) = VALID_START_CHAR.find(number) else {
        return Ok(String::new());
    };
    let mut number = &number[start.start()..];
    if let Some(trailing) = UNWANTED_END_CHAR.find(number) {
        // Matcher::start() counts characters; substr() cuts bytes.
        let chars = number[..trailing.start()].chars().count();
        if chars > 0 {
            number = number.get(..chars).ok_or(ParseError)?;
        }
    }
    if let Some(second) = SECOND_NUMBER_START.find(number) {
        number = &number[..second.start()];
    }
    Ok(number.to_owned())
}

/// `isViablePhoneNumber`.
fn is_viable_phone_number(number: &str) -> bool {
    number.chars().count() >= MIN_LENGTH_FOR_NSN && VALID_PHONE_NUMBER_PATTERN.is_match(number)
}

/// `maybeStripExtension`: removes the extension from `number` and returns it, or "".
fn maybe_strip_extension(number: &mut String) -> String {
    let Some(captures) = EXTN_PATTERN.captures(number) else {
        return String::new();
    };
    let start = captures.get_match().start();
    if !is_viable_phone_number(&number[..start]) {
        return String::new();
    }
    let Some(extension) = captures
        .iter()
        .skip(1)
        .flatten()
        .map(|m| m.as_str().to_owned())
        .find(|m| !m.is_empty())
    else {
        return String::new();
    };
    number.truncate(start);
    extension
}

enum CountryCodeError {
    InvalidCountryCode,
    Other,
}

/// `maybeExtractCountryCode`: the country code `number` starts with (or 0), appending the rest
/// of the number, normalized, to `national`.
fn maybe_extract_country_code(
    number: &str,
    default: Option<&Territory>,
    national: &mut String,
) -> Result<u16, CountryCodeError> {
    if number.is_empty() {
        return Ok(0);
    }
    let (full, from_default) = maybe_strip_international_prefix_and_normalize(number, default);
    if !from_default {
        if full.chars().count() <= MIN_LENGTH_FOR_NSN {
            return Err(CountryCodeError::Other);
        }
        return match extract_country_code(&full, national) {
            0 => Err(CountryCodeError::InvalidCountryCode),
            code => Ok(code),
        };
    }
    if let Some(territory) = default {
        let code = territory.country_code.to_string();
        if let Some(potential) = full.strip_prefix(&code) {
            let mut potential = potential.to_owned();
            maybe_strip_national_prefix(&mut potential, territory);
            if (!territory.matches_general(&full) && territory.matches_general(&potential))
                || test_number_length(&full, territory) == Length::TooLong
            {
                national.push_str(&potential);
                return Ok(territory.country_code);
            }
        }
    }
    Ok(0)
}

/// `maybeStripInternationalPrefixAndNormalize`: the normalized number without its plus sign or
/// international prefix, and whether it had neither.
fn maybe_strip_international_prefix_and_normalize(
    number: &str,
    default: Option<&Territory>,
) -> (String, bool) {
    if let Some(plus) = PLUS_CHARS_PATTERN.find(number) {
        return (normalize(&number[plus.end()..]), false);
    }
    let number = normalize(number);
    // PHP matches the default 'NonMatch' when there's no region, which digits never match.
    let idd = default.and_then(|t| t.compiled().international_prefix.as_ref());
    if let Some(idd) = idd
        && let Some(found) = idd.looking_at(&number)
    {
        let end = found.get_match().end();
        let rest = &number[end..];
        let zero_after = CAPTURING_DIGIT
            .captures(rest)
            .is_some_and(|c| normalize_digits_only(&c[1]) == "0");
        if !zero_after {
            return (rest.to_owned(), false);
        }
    }
    (number, true)
}

/// `extractCountryCode`.
fn extract_country_code(full: &str, national: &mut String) -> u16 {
    if full.is_empty() || full.starts_with('0') {
        return 0;
    }
    for i in 1..=MAX_LENGTH_COUNTRY_CODE.min(full.len()) {
        let Ok(code) = full[..i].parse::<u16>() else {
            continue;
        };
        if METADATA.country_codes.contains_key(&code) {
            national.push_str(&full[i..]);
            return code;
        }
    }
    0
}

/// `normalize`: letters to their keypad digits when the number has three or more, else digits
/// only.
fn normalize(number: &str) -> String {
    if VALID_ALPHA_PHONE.is_match(number) {
        number
            .chars()
            .filter_map(|c| {
                let upper: String = c.to_uppercase().collect();
                let mut chars = upper.chars();
                match (chars.next(), chars.next()) {
                    (Some(c @ '0'..='9'), None) => Some(c),
                    (Some(c @ 'A'..='Z'), None) => Some(keypad_digit(c)),
                    _ => None,
                }
            })
            .collect()
    } else {
        normalize_digits_only(number)
    }
}

fn keypad_digit(letter: char) -> char {
    match letter {
        'A'..='C' => '2',
        'D'..='F' => '3',
        'G'..='I' => '4',
        'J'..='L' => '5',
        'M'..='O' => '6',
        'P'..='S' => '7',
        'T'..='V' => '8',
        _ => '9',
    }
}

/// `normalizeDigitsOnly`: ASCII digits, and the full-width, Arabic-Indic, extended
/// Arabic-Indic and Mongolian digits libphonenumber maps; everything else goes.
fn normalize_digits_only(number: &str) -> String {
    number
        .chars()
        .filter_map(|c| {
            let zero = match c {
                '0'..='9' => '0',
                '\u{FF10}'..='\u{FF19}' => '\u{FF10}',
                '\u{660}'..='\u{669}' => '\u{660}',
                '\u{6F0}'..='\u{6F9}' => '\u{6F0}',
                '\u{1810}'..='\u{1819}' => '\u{1810}',
                _ => return None,
            };
            char::from_digit(c as u32 - zero as u32, 10)
        })
        .collect()
}

/// `maybeStripNationalPrefixAndCarrierCode`, without the carrier code nothing here reads.
fn maybe_strip_national_prefix(number: &mut String, territory: &Territory) {
    if number.is_empty() {
        return;
    }
    let Some(prefix) = &territory.compiled().national_prefix_for_parsing else {
        return;
    };
    let Some(found) = prefix.looking_at(number) else {
        return;
    };
    let viable_original = territory.matches_general(number);
    // PHP's Matcher keeps the groups up to the last one that took part; groupCount() is the
    // index of that one, and PHP tests group(groupCount() - 1) where Java tests the last.
    let group_count = (0..found.len())
        .rev()
        .find(|i| found.get(*i).is_some())
        .unwrap_or(0);
    let transform = territory
        .national_prefix_transform_rule
        .as_deref()
        .filter(|rule| !rule.is_empty());
    let end = found.get_match().end();
    match transform {
        Some(rule) if group_count >= 1 => {
            let transformed = php_replace(&prefix.replace, number, rule, Some(1));
            if viable_original && !territory.matches_general(&transformed) {
                return;
            }
            *number = transformed;
        }
        _ => {
            if viable_original && !territory.matches_general(&number[end..]) {
                return;
            }
            number.drain(..end);
        }
    }
}

#[derive(PartialEq, Eq)]
enum Length {
    Possible,
    PossibleLocalOnly,
    TooShort,
    TooLong,
    Invalid,
}

/// `testNumberLength` for `PhoneNumberType::UNKNOWN`, which reads the general description.
fn test_number_length(number: &str, territory: &Territory) -> Length {
    let desc = &territory.general_desc;
    let lengths = &desc.possible_length;
    let Some(&min) = lengths.first() else {
        return Length::Invalid;
    };
    if min == -1 {
        return Length::Invalid;
    }
    let actual = number.chars().count() as i32;
    if desc.possible_length_local_only.contains(&actual) {
        return Length::PossibleLocalOnly;
    }
    if min == actual {
        return Length::Possible;
    }
    if min > actual {
        return Length::TooShort;
    }
    if lengths.last().is_some_and(|&max| max < actual) {
        return Length::TooLong;
    }
    if lengths[1..].contains(&actual) {
        Length::Possible
    } else {
        Length::Invalid
    }
}

/// PHP's `preg_replace($pattern, $replacement, $subject, $limit)`: `$n`, `${n}` and `\n` refer
/// to groups (up to two digits), and groups that didn't take part are empty.
fn php_replace(pattern: &Regex, subject: &str, replacement: &str, limit: Option<usize>) -> String {
    let mut out = String::new();
    let mut last = 0;
    for (count, captures) in pattern.captures_iter(subject).enumerate() {
        if limit.is_some_and(|limit| count >= limit) {
            break;
        }
        let whole = captures.get_match();
        out.push_str(&subject[last..whole.start()]);
        expand(&captures, replacement, &mut out);
        last = whole.end();
    }
    out.push_str(&subject[last..]);
    out
}

fn expand(captures: &Captures<'_>, replacement: &str, out: &mut String) {
    let bytes = replacement.as_bytes();
    let mut i = 0;
    while i < bytes.len() {
        let c = bytes[i];
        if c == b'$' || c == b'\\' {
            let braced = c == b'$' && bytes.get(i + 1) == Some(&b'{');
            let start = i + 1 + usize::from(braced);
            let digits = bytes[start..]
                .iter()
                .take(2)
                .take_while(|b| b.is_ascii_digit())
                .count();
            let closed = !braced || bytes.get(start + digits) == Some(&b'}');
            if digits > 0 && closed {
                let group: usize = replacement[start..start + digits]
                    .parse()
                    .unwrap_or_default();
                out.push_str(captures.get(group).map_or("", |m| m.as_str()));
                i = start + digits + usize::from(braced);
                continue;
            }
            if c == b'\\' && bytes.get(i + 1) == Some(&b'\\') {
                out.push('\\');
                i += 2;
                continue;
            }
        }
        let len = replacement[i..].chars().next().map_or(1, char::len_utf8);
        out.push_str(&replacement[i..i + len]);
        i += len;
    }
}

/// `PhoneNumberUtil::format`.
fn format(number: &PhoneNumber, format: PhoneNumberFormat) -> String {
    let meta = &*METADATA;
    let code = number.country_code;
    let mut nsn = String::new();
    if number.italian_leading_zero {
        nsn.push_str(&"0".repeat(number.number_of_leading_zeros));
    }
    nsn.push_str(&number.national_number);
    if format == PhoneNumberFormat::E164 {
        return format!("+{code}{nsn}");
    }
    if !meta.country_codes.contains_key(&code) {
        return nsn;
    }
    let region = meta.region_for_code(code);
    let territory = meta.for_region_or_code(code, region);
    let mut formatted = match territory {
        Some(territory) => format_nsn(&nsn, territory, format),
        None => nsn,
    };
    if !number.extension.is_empty() {
        let prefix = if format == PhoneNumberFormat::Rfc3966 {
            RFC3966_EXTN_PREFIX
        } else {
            territory
                .and_then(|t| t.preferred_extn_prefix.as_deref())
                .unwrap_or(DEFAULT_EXTN_PREFIX)
        };
        formatted.push_str(prefix);
        formatted.push_str(&number.extension);
    }
    match format {
        PhoneNumberFormat::International => format!("+{code} {formatted}"),
        PhoneNumberFormat::Rfc3966 => format!("{RFC3966_PREFIX}+{code}-{formatted}"),
        _ => formatted,
    }
}

/// `formatNsn`, `chooseFormattingPatternForNumber` and `formatNsnUsingPattern`.
fn format_nsn(nsn: &str, territory: &Territory, format: PhoneNumberFormat) -> String {
    let compiled = territory.compiled();
    let (formats, compiled_formats) =
        if territory.intl_number_format.is_empty() || format == PhoneNumberFormat::National {
            (&territory.number_format, &compiled.formats)
        } else {
            (&territory.intl_number_format, &compiled.intl_formats)
        };
    let chosen = formats.iter().zip(compiled_formats).find(|(_, c)| {
        c.leading_digits
            .as_ref()
            .is_none_or(|m| m.looking_at(nsn).is_some())
            && c.pattern.matches(nsn)
    });
    let Some((number_format, compiled_format)) = chosen else {
        return nsn.to_owned();
    };
    let mut rule = number_format.format.clone();
    if format == PhoneNumberFormat::National
        && let Some(prefix_rule) = number_format
            .national_prefix_formatting_rule
            .as_deref()
            .filter(|r| !r.is_empty())
    {
        rule = php_replace(&FIRST_GROUP, &rule, prefix_rule, Some(1));
    }
    let mut formatted = php_replace(&compiled_format.pattern.replace, nsn, &rule, None);
    if format == PhoneNumberFormat::Rfc3966 {
        if let Some(leading) = SEPARATOR.find(&formatted).filter(|m| m.start() == 0) {
            formatted.drain(..leading.end());
        }
        formatted = SEPARATOR.replace_all(&formatted, "-").into_owned();
    }
    formatted
}

/// `LocaleHelper::formatTelephoneNumberByISO` once `iso` is known to be set.
pub(super) fn format_by_iso(tel: &str, iso: &str, format: PhoneNumberFormat) -> Option<String> {
    let region = iso.to_uppercase();
    parse(tel, Some(&region))
        .ok()
        .map(|number| self::format(&number, format))
}
