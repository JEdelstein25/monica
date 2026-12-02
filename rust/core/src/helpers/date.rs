//! PHP's `App\Helpers\DateHelper`: parsing, the locale's display formats, frequency arithmetic,
//! and the year, month, day and hour lists of date pickers.
//!
//! PHP reads the locale, the user's timezone and the clock from the request; here callers pass
//! the locale (`fr`, `pt-BR`, as in `users.locale`) and the user's timezone (`users.timezone`,
//! `None` for a guest), and the clock is `laravel::now()`. An unknown locale formats in English,
//! as PHP does.
//!
//! Every display format is one template per locale and format key in `data/date_locales.json`,
//! which `fixtures/generate.php` builds from `resources/lang/*/format.php` and Carbon's month,
//! weekday and meridiem names, choosing the same grammatical form (such as Russian's genitive
//! month after a day) that Carbon's `translatedFormat` chooses for that format.

use std::collections::HashMap;
use std::sync::LazyLock;

use laravel::time::civil::{self, Date, DateTime, Time};
use laravel::time::tz::{Offset, TimeZone};
use laravel::time::{ToSpan, ZonedDateTime};
use regex::{Captures, Regex};
use serde::{Deserialize, Serialize};

/// One `{id, name}` entry of a list PHP builds for a `<select>`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct ListItem<I, N = I> {
    pub id: I,
    pub name: N,
}

/// `DateHelper::parseDateTime` on a string: the moment `input` names, in UTC. A date or time
/// without a zone of its own is read in `timezone` (UTC when `None`). `None` when PHP's parser
/// rejects the string or `timezone` is not a timezone.
///
/// Reads the forms Monica receives: ISO 8601 (extended and basic, with or without a time,
/// fraction and offset), `Y/m/d`, `m/d/Y`, `d.m.Y`, `d-m-Y`, `March 29, 1981`, `29 March 1981`,
/// a trailing `UTC` or IANA zone, and `now`, `today`, `tomorrow` and `yesterday`. Like PHP, an
/// empty string is now, and a day past the end of its month runs into the next month
/// (`2017-02-30` is March 2). Other relative phrases of PHP's `strtotime` (`next monday`, a bare
/// year) are not read and give `None`.
pub fn parse_date_time(input: &str, timezone: Option<&str>) -> Option<ZonedDateTime> {
    parse_date_time_at(input, timezone, &laravel::now())
}

/// `DateHelper::parseDateTime` on a date PHP already holds: the same moment in UTC.
pub fn to_utc(date: &ZonedDateTime) -> ZonedDateTime {
    date.with_time_zone(TimeZone::UTC)
}

/// `DateHelper::parseDate` on a string: midnight of the date `input` names, in `timezone`, or
/// in the zone written in `input` (UTC when it has none), returned in UTC. Reads the same forms
/// as [`parse_date_time`]; `None` when PHP would return null or throw.
pub fn parse_date(input: &str, timezone: Option<&str>) -> Option<ZonedDateTime> {
    parse_date_at(input, timezone, &laravel::now())
}

/// `DateHelper::parseDate` on a date PHP already holds: midnight of its calendar date in
/// `timezone`, or in its own zone, returned in UTC.
pub fn date_at_midnight(date: &ZonedDateTime, timezone: Option<&str>) -> Option<ZonedDateTime> {
    let zone = match timezone {
        Some(name) => TimeZone::get(name).ok()?,
        None => date.time_zone().clone(),
    };
    let midnight = date.date().to_datetime(Time::midnight());
    Some(to_utc(&midnight.to_zoned_datetime(zone).ok()?))
}

/// `DateHelper::getTimestamp`: the API's timestamp, `2017-01-22T17:56:03Z`, of the date's wall
/// clock. Like PHP, it doesn't convert to UTC first.
pub fn timestamp(date: &ZonedDateTime) -> String {
    php_format(&date.datetime(), "Y-m-d\\TH:i:s\\Z")
}

/// `DateHelper::getDate`: the API's date, `2017-01-22`.
pub fn date(date: &ZonedDateTime) -> String {
    php_format(&date.datetime(), "Y-m-d")
}

/// `DateHelper::getShortDate`: "Oct 29, 1981" in English.
pub fn short_date(date: &ZonedDateTime, locale: &str) -> String {
    fill(&locale_data(locale).short_date_year, &date.datetime())
}

/// `DateHelper::getFullDate`: "October 29, 1981" in English.
pub fn full_date(date: &ZonedDateTime, locale: &str) -> String {
    fill(&locale_data(locale).full_date_year, &date.datetime())
}

/// `DateHelper::getShortMonth`: "Oct" in English.
pub fn short_month(date: &ZonedDateTime, locale: &str) -> String {
    fill(&locale_data(locale).short_month, &date.datetime())
}

/// `DateHelper::getFullMonthAndDate`: "October 1981" in English.
pub fn full_month_and_date(date: &ZonedDateTime, locale: &str) -> String {
    fill(&locale_data(locale).full_month_year, &date.datetime())
}

/// `DateHelper::getShortDay`: "Thu" in English.
pub fn short_day(date: &ZonedDateTime, locale: &str) -> String {
    fill(&locale_data(locale).short_day, &date.datetime())
}

/// `DateHelper::getShortDateWithoutYear`: "Oct 29" in English.
pub fn short_date_without_year(date: &ZonedDateTime, locale: &str) -> String {
    fill(&locale_data(locale).short_date, &date.datetime())
}

/// `DateHelper::getShortDateWithTime`: "Oct 29, 1981 19:32" in English, on the wall clock of
/// the user's `timezone` (UTC for a guest or a name that isn't a timezone).
pub fn short_date_with_time(date: &ZonedDateTime, locale: &str, timezone: Option<&str>) -> String {
    let zone = timezone
        .and_then(|name| TimeZone::get(name).ok())
        .unwrap_or(TimeZone::UTC);
    fill(
        &locale_data(locale).short_date_year_time,
        &date.with_time_zone(zone).datetime(),
    )
}

/// `DateHelper::addTimeAccordingToFrequencyType`: `number` weeks, months (`month`) or years
/// (anything else) later. Like Carbon, a month or year that lacks the day runs into the next
/// month: January 31 plus one month is March 3 (March 2 in a leap year).
pub fn add_time_according_to_frequency_type(
    date: &ZonedDateTime,
    frequency: &str,
    number: i64,
) -> Option<ZonedDateTime> {
    let datetime = date.datetime();
    let moved = match frequency {
        "week" => datetime.checked_add((number * 7).days()).ok()?,
        "month" => add_months_overflowing(datetime, number)?,
        _ => add_months_overflowing(datetime, number.checked_mul(12)?)?,
    };
    moved.to_zoned_datetime(date.time_zone().clone()).ok()
}

/// `DateHelper::getMonthAndYear`: the short month and year ("Jul 2017" in English) `months`
/// from now in the user's `timezone`. Here a month that lacks the day ends at its last day.
pub fn month_and_year(months: i64, locale: &str, timezone: Option<&str>) -> String {
    month_and_year_at(months, locale, timezone, &laravel::now())
}

/// `DateHelper::getNextTheoriticalBillingDate`: one month (`monthly`) or one year (anything
/// else) from now in the user's `timezone`, running into the next month like
/// [`add_time_according_to_frequency_type`].
pub fn next_theoritical_billing_date(
    interval: &str,
    timezone: Option<&str>,
) -> Option<ZonedDateTime> {
    next_theoritical_billing_date_at(interval, timezone, &laravel::now())
}

/// `DateHelper::getListOfYears`: this year minus `min` down to this year minus `max`, in the
/// user's `timezone`. PHP's defaults are `max = 120` and `min = 0`.
pub fn list_of_years(max: i16, min: i16, timezone: Option<&str>) -> Vec<ListItem<i16>> {
    list_of_years_at(max, min, timezone, &laravel::now())
}

/// `DateHelper::getListOfMonths`: the twelve months, with the locale's full month names in
/// title case (`id` 1 is January).
pub fn list_of_months(locale: &str) -> Vec<ListItem<i8, String>> {
    (1..=12)
        .zip(locale_data(locale).month_names.iter())
        .map(|(id, name)| ListItem {
            id,
            name: name.clone(),
        })
        .collect()
}

/// `DateHelper::getListOfDays`: 1 to 31.
pub fn list_of_days() -> Vec<ListItem<i8>> {
    (1..=31)
        .map(|day| ListItem { id: day, name: day })
        .collect()
}

/// `DateHelper::getListOfHours`: `01:00` to `24:00` as ids (`24:00` is `00:00`), named in the
/// locale's hour format ("01.00 AM" in English).
pub fn list_of_hours(locale: &str) -> Vec<ListItem<String>> {
    let template = &locale_data(locale).full_hour;
    let start = civil::date(2000, 1, 1).to_datetime(Time::midnight());
    (1..=24i64)
        .filter_map(|hour| {
            let datetime = start.checked_add(hour.hours()).ok()?;
            Some(ListItem {
                id: format!("{:02}:00", hour % 24),
                name: fill(template, &datetime),
            })
        })
        .collect()
}

fn parse_date_time_at(
    input: &str,
    timezone: Option<&str>,
    now: &ZonedDateTime,
) -> Option<ZonedDateTime> {
    let default_zone = match timezone {
        Some(name) => TimeZone::get(name).ok()?,
        None => TimeZone::UTC,
    };
    Some(to_utc(&parse(input, default_zone, now)?))
}

fn parse_date_at(
    input: &str,
    timezone: Option<&str>,
    now: &ZonedDateTime,
) -> Option<ZonedDateTime> {
    // PHP parses without the timezone, then takes midnight in it.
    date_at_midnight(&parse(input, TimeZone::UTC, now)?, timezone)
}

fn month_and_year_at(
    months: i64,
    locale: &str,
    timezone: Option<&str>,
    now: &ZonedDateTime,
) -> String {
    let date = user_now(now, timezone).date();
    let moved = date.checked_add(months.months()).unwrap_or(date);
    fill(
        &locale_data(locale).short_month_year,
        &moved.to_datetime(Time::midnight()),
    )
}

fn next_theoritical_billing_date_at(
    interval: &str,
    timezone: Option<&str>,
    now: &ZonedDateTime,
) -> Option<ZonedDateTime> {
    let now = user_now(now, timezone);
    let months = if interval == "monthly" { 1 } else { 12 };
    add_months_overflowing(now.datetime(), months)?
        .to_zoned_datetime(now.time_zone().clone())
        .ok()
}

fn list_of_years_at(
    max: i16,
    min: i16,
    timezone: Option<&str>,
    now: &ZonedDateTime,
) -> Vec<ListItem<i16>> {
    let year = user_now(now, timezone).year();
    ((year - max)..=(year - min))
        .rev()
        .map(|year| ListItem {
            id: year,
            name: year,
        })
        .collect()
}

/// PHP's `now($timezone)`: the clock in the user's timezone, UTC for a guest.
fn user_now(now: &ZonedDateTime, timezone: Option<&str>) -> ZonedDateTime {
    let zone = timezone
        .and_then(|name| TimeZone::get(name).ok())
        .unwrap_or(TimeZone::UTC);
    now.with_time_zone(zone)
}

/// Carbon's `addMonths`: move the month and keep the day, running into the next month when the
/// month is shorter.
fn add_months_overflowing(datetime: DateTime, months: i64) -> Option<DateTime> {
    let date = month_day_overflowing(
        i64::from(datetime.year()),
        i64::from(datetime.month()) + months,
        datetime.day(),
    )?;
    Some(date.to_datetime(datetime.time()))
}

/// The date `day` days into `month` of `year`, where a month outside 1..=12 counts from `year`
/// and a day of 0 or past the month's end runs into the month before or after, as PHP does.
fn month_day_overflowing(year: i64, month: i64, day: i8) -> Option<Date> {
    let months = year * 12 + month - 1;
    let first = Date::new(
        i16::try_from(months.div_euclid(12)).ok()?,
        i8::try_from(months.rem_euclid(12) + 1).ok()?,
        1,
    )
    .ok()?;
    first.checked_add((i64::from(day) - 1).days()).ok()
}

// ---------------------------------------------------------------------------------------------
// Parsing
// ---------------------------------------------------------------------------------------------

static DATE_FORMS: LazyLock<Vec<Regex>> = LazyLock::new(|| {
    [
        r"^(?<y>\d{4})(?<m>\d{2})(?<d>\d{2})(?:t(?<H>\d{2})(?<i>\d{2})(?<s>\d{2})?)?",
        r"^(?<y>\d{4})-(?<m>\d{1,2})-(?<d>\d{1,2})",
        r"^(?<y>\d{4})/(?<m>\d{1,2})/(?<d>\d{1,2})",
        r"^(?<m>\d{1,2})/(?<d>\d{1,2})/(?<y>\d{4})",
        r"^(?<d>\d{1,2})[.-](?<m>\d{1,2})[.-](?<y>\d{4})",
        r"^(?<mon>[a-z]+)\.? +(?<d>\d{1,2})(?:st|nd|rd|th)?,? +(?<y>\d{4})",
        r"^(?<d>\d{1,2})(?:st|nd|rd|th)?[ -](?<mon>[a-z]+)\.?,?[ -](?<y>\d{4})",
    ]
    .iter()
    .map(|pattern| Regex::new(pattern).expect("a valid date pattern"))
    .collect()
});

static TIME: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^(?:t| +)(?<H>\d{1,2}):(?<i>\d{2})(?::(?<s>\d{2})(?:[.,](?<f>\d{1,9}))?)?")
        .expect("a valid time pattern")
});

static ZONE: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^ *(?:(?<utc>z|utc|gmt)|(?<sign>[+-])(?<oh>\d{2}):?(?<om>\d{2})?|(?<name>[a-z]+(?:/[a-z0-9_+-]+)+))")
        .expect("a valid zone pattern")
});

const MONTHS: [&str; 12] = [
    "january",
    "february",
    "march",
    "april",
    "may",
    "june",
    "july",
    "august",
    "september",
    "october",
    "november",
    "december",
];

/// PHP's `Carbon::parse($input, $zone)` for the forms Monica receives, in the zone the input
/// names or else `default_zone`.
fn parse(input: &str, default_zone: TimeZone, now: &ZonedDateTime) -> Option<ZonedDateTime> {
    let text = input.trim().to_lowercase();
    let now = now.with_time_zone(default_zone.clone());
    let today = || {
        now.date()
            .to_datetime(Time::midnight())
            .to_zoned_datetime(default_zone.clone())
            .ok()
    };
    match text.as_str() {
        "" | "now" => return Some(now),
        "today" | "midnight" => return today(),
        "tomorrow" => return today()?.checked_add(1.day()).ok(),
        "yesterday" => return today()?.checked_sub(1.day()).ok(),
        _ => {}
    }

    let (captures, rest) = DATE_FORMS.iter().find_map(|form| {
        let captures = form.captures(&text)?;
        let end = captures.get(0)?.end();
        Some((captures, &text[end..]))
    })?;
    let year = number(&captures, "y")?;
    let month = match captures.name("mon") {
        Some(name) => month_number(name.as_str())?,
        None => number(&captures, "m")?,
    };
    let day = number(&captures, "d")?;
    if !(0..=12).contains(&month) || !(0..=31).contains(&day) {
        return None;
    }

    let (mut hour, mut minute, mut second, mut nanosecond) = (0, 0, 0, 0);
    let mut rest = rest;
    if captures.name("H").is_some() {
        (hour, minute, second) = (
            number(&captures, "H")?,
            number(&captures, "i")?,
            number(&captures, "s").unwrap_or(0),
        );
    } else if let Some(time) = TIME.captures(rest) {
        hour = number(&time, "H")?;
        minute = number(&time, "i")?;
        second = number(&time, "s").unwrap_or(0);
        if let Some(fraction) = time.name("f") {
            nanosecond = format!("{:0<9}", fraction.as_str()).parse().ok()?;
        }
        rest = &rest[time.get(0)?.end()..];
    }
    if hour > 24 || minute > 59 || second > 60 {
        return None;
    }

    let mut zone = default_zone;
    if let Some(found) = ZONE.captures(rest) {
        zone = if found.name("utc").is_some() {
            TimeZone::UTC
        } else if let Some(sign) = found.name("sign") {
            let seconds = (number(&found, "oh")? * 60 + number(&found, "om").unwrap_or(0)) * 60;
            let seconds = if sign.as_str() == "-" {
                -seconds
            } else {
                seconds
            };
            TimeZone::fixed(Offset::from_seconds(i32::try_from(seconds).ok()?).ok()?)
        } else {
            // IANA names are matched case-insensitively.
            TimeZone::get(found.name("name")?.as_str()).ok()?
        };
        rest = &rest[found.get(0)?.end()..];
    }
    if !rest.trim().is_empty() {
        return None;
    }

    let date = month_day_overflowing(year, month, i8::try_from(day).ok()?)?;
    let datetime = date
        .to_datetime(Time::midnight())
        .checked_add(
            hour.hours()
                .minutes(minute)
                .seconds(second)
                .nanoseconds(nanosecond),
        )
        .ok()?;
    datetime.to_zoned_datetime(zone).ok()
}

fn number(captures: &Captures<'_>, name: &str) -> Option<i64> {
    captures.name(name)?.as_str().parse().ok()
}

fn month_number(name: &str) -> Option<i64> {
    let name = if name == "sept" { "sep" } else { name };
    MONTHS
        .iter()
        .position(|month| {
            name.len() >= 3
                && month.starts_with(name)
                && (name.len() == 3 || name.len() == month.len())
        })
        .and_then(|index| i64::try_from(index + 1).ok())
}

// ---------------------------------------------------------------------------------------------
// Formatting
// ---------------------------------------------------------------------------------------------

/// One piece of a locale's format: literal text, a PHP `date()` code, or the names the locale
/// uses at that place in the format.
#[derive(Debug, Deserialize)]
#[serde(rename_all = "lowercase")]
enum Segment {
    Lit(String),
    Num(char),
    Month(Vec<String>),
    /// Sunday first.
    Weekday(Vec<String>),
    /// `(first minute of the day, name)`, in order.
    Meridiem(Vec<(u16, String)>),
}

#[derive(Debug, Deserialize)]
struct DateLocale {
    short_date_year_time: Vec<Segment>,
    short_date_year: Vec<Segment>,
    short_date: Vec<Segment>,
    short_month: Vec<Segment>,
    short_month_year: Vec<Segment>,
    short_day: Vec<Segment>,
    full_date_year: Vec<Segment>,
    full_month_year: Vec<Segment>,
    full_hour: Vec<Segment>,
    /// `getListOfMonths`' names.
    month_names: Vec<String>,
}

static LOCALES: LazyLock<HashMap<String, DateLocale>> = LazyLock::new(|| {
    serde_json::from_str(include_str!("data/date_locales.json"))
        .expect("data/date_locales.json is valid")
});

fn locale_data(locale: &str) -> &'static DateLocale {
    LOCALES.get(locale).unwrap_or_else(|| &LOCALES["en"])
}

fn fill(template: &[Segment], datetime: &DateTime) -> String {
    let mut out = String::new();
    for segment in template {
        match segment {
            Segment::Lit(text) => out.push_str(text),
            Segment::Num(code) => out.push_str(&php_code(*code, datetime)),
            Segment::Month(names) => {
                out.push_str(&names[usize::try_from(datetime.month() - 1).unwrap_or(0)])
            }
            Segment::Weekday(names) => {
                out.push_str(
                    &names
                        [usize::try_from(datetime.weekday().to_sunday_zero_offset()).unwrap_or(0)],
                );
            }
            Segment::Meridiem(ranges) => {
                let minute =
                    u16::try_from(i32::from(datetime.hour()) * 60 + i32::from(datetime.minute()))
                        .unwrap_or(0);
                if let Some((_, name)) = ranges.iter().rev().find(|(start, _)| *start <= minute) {
                    out.push_str(name);
                }
            }
        }
    }
    out
}

/// PHP's `date($format)` for the numeric codes and `\` escapes; other characters are literal.
fn php_format(datetime: &DateTime, format: &str) -> String {
    let mut out = String::new();
    let mut chars = format.chars();
    while let Some(c) = chars.next() {
        if c == '\\' {
            out.extend(chars.next());
        } else {
            out.push_str(&php_code(c, datetime));
        }
    }
    out
}

fn php_code(code: char, datetime: &DateTime) -> String {
    let hour12 = (datetime.hour() + 11) % 12 + 1;
    match code {
        'd' => format!("{:02}", datetime.day()),
        'j' => datetime.day().to_string(),
        'm' => format!("{:02}", datetime.month()),
        'n' => datetime.month().to_string(),
        'Y' if datetime.year() < 0 => format!("-{:04}", -i32::from(datetime.year())),
        'Y' => format!("{:04}", datetime.year()),
        'y' => format!("{:02}", i32::from(datetime.year()).rem_euclid(100)),
        'H' => format!("{:02}", datetime.hour()),
        'G' => datetime.hour().to_string(),
        'h' => format!("{hour12:02}"),
        'g' => hour12.to_string(),
        'i' => format!("{:02}", datetime.minute()),
        's' => format!("{:02}", datetime.second()),
        other => other.to_string(),
    }
}

#[cfg(test)]
mod tests;
