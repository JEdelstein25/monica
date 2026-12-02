use serde_json::{Value, json};

use super::*;

fn fixture(json: &str) -> Value {
    serde_json::from_str(json).expect("a valid fixture")
}

/// A `Y-m-d H:i:s` wall clock in UTC, as the fixtures write them.
fn utc(datetime: &str) -> ZonedDateTime {
    let datetime: DateTime = datetime.replace(' ', "T").parse().expect("a fixture date");
    datetime
        .to_zoned_datetime(TimeZone::UTC)
        .expect("a UTC date")
}

/// PHP's `Y-m-d\TH:i:s` (and `.u` with `fraction`), then `+00:00`: every parsed date is in UTC.
fn php_utc(date: &ZonedDateTime, fraction: bool) -> String {
    let mut out = php_format(&date.datetime(), "Y-m-d\\TH:i:s");
    if fraction {
        out.push_str(&format!(".{:06}", date.subsec_nanosecond() / 1000));
    }
    out + "+00:00"
}

fn str_of(value: &Value) -> &str {
    value.as_str().expect("a string")
}

#[test]
fn display_formats_match_php_in_every_locale() {
    let fixture = fixture(include_str!("../fixtures/date_formats.json"));
    let mut mismatches = Vec::new();
    let mut checked = 0;
    for case in fixture["cases"].as_array().expect("cases") {
        let locale = str_of(&case["locale"]);
        let date = utc(str_of(&case["date"]));
        for (name, expected) in case["outputs"].as_object().expect("outputs") {
            let actual = match name.split_once(' ') {
                Some(("short_date_with_time", timezone)) => {
                    short_date_with_time(&date, locale, Some(timezone))
                }
                _ => match name.as_str() {
                    "short_date" => short_date(&date, locale),
                    "full_date" => full_date(&date, locale),
                    "short_month" => short_month(&date, locale),
                    "full_month_and_date" => full_month_and_date(&date, locale),
                    "short_day" => short_day(&date, locale),
                    "short_date_without_year" => short_date_without_year(&date, locale),
                    "short_date_with_time" => short_date_with_time(&date, locale, None),
                    other => panic!("unknown output {other}"),
                },
            };
            checked += 1;
            if actual != str_of(expected) {
                mismatches.push(format!(
                    "{locale} {name} {}: PHP {expected}, Rust {actual:?}",
                    case["date"]
                ));
            }
        }
    }
    assert!(checked > 5000, "only {checked} outputs checked");
    assert!(
        mismatches.is_empty(),
        "{} mismatches:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

#[test]
fn month_and_hour_lists_match_php_in_every_locale() {
    let fixture = fixture(include_str!("../fixtures/date_formats.json"));
    for (locale, lists) in fixture["lists"].as_object().expect("lists") {
        assert_eq!(
            json!(list_of_months(locale)),
            lists["months"],
            "months in {locale}"
        );
        assert_eq!(
            json!(list_of_hours(locale)),
            lists["hours"],
            "hours in {locale}"
        );
    }
}

#[test]
fn month_and_year_matches_php() {
    let fixture = fixture(include_str!("../fixtures/date_formats.json"));
    for case in fixture["month_and_year"].as_array().expect("cases") {
        let months = case["months"].as_i64().expect("months");
        let actual = month_and_year_at(
            months,
            str_of(&case["locale"]),
            None,
            &utc(str_of(&case["now"])),
        );
        assert_eq!(actual, str_of(&case["output"]), "{case}");
    }
}

/// Inputs PHP's `strtotime` reads that the Rust parser does not; it returns `None` for them.
const UNSUPPORTED: [&str; 1] = ["1981"];

#[test]
fn parsing_matches_php() {
    let fixture = fixture(include_str!("../fixtures/date_parse.json"));
    let now = utc(str_of(&fixture["now"]));
    let mut mismatches = Vec::new();
    for case in fixture["cases"].as_array().expect("cases") {
        let input = str_of(&case["input"]);
        let timezone = case["timezone"].as_str();
        let unsupported = UNSUPPORTED.contains(&input);

        let date_time = parse_date_time_at(input, timezone, &now).map(|d| php_utc(&d, true));
        let expected = if unsupported {
            None
        } else {
            case["date_time"].as_str()
        };
        if date_time.as_deref() != expected {
            mismatches.push(format!(
                "parse_date_time({input:?}, {timezone:?}): PHP {expected:?}, Rust {date_time:?}"
            ));
        }

        let date = parse_date_at(input, timezone, &now).map(|d| php_utc(&d, false));
        let expected = if unsupported {
            None
        } else {
            case["date"].as_str()
        };
        if date.as_deref() != expected {
            mismatches.push(format!(
                "parse_date({input:?}, {timezone:?}): PHP {expected:?}, Rust {date:?}"
            ));
        }
    }
    assert!(
        mismatches.is_empty(),
        "{} mismatches:\n{}",
        mismatches.len(),
        mismatches.join("\n")
    );
}

#[test]
fn frequency_arithmetic_matches_php() {
    let fixture = fixture(include_str!("../fixtures/date_arithmetic.json"));
    for case in fixture["cases"].as_array().expect("cases") {
        let date = utc(str_of(&case["start"]));
        let number = case["number"].as_i64().expect("number");
        let moved = add_time_according_to_frequency_type(&date, str_of(&case["frequency"]), number)
            .expect("a date");
        assert_eq!(
            moved.strftime("%Y-%m-%d %H:%M:%S").to_string(),
            str_of(&case["output"]),
            "{case}"
        );
    }
    for case in fixture["billing"].as_array().expect("billing") {
        let date = next_theoritical_billing_date_at(
            str_of(&case["interval"]),
            None,
            &utc(str_of(&case["now"])),
        )
        .expect("a date");
        assert_eq!(
            date.strftime("%Y-%m-%d %H:%M:%S").to_string(),
            str_of(&case["output"]),
            "{case}"
        );
    }
}

// Ported from tests/Unit/Helpers/DateHelperTest.php.

#[test]
fn php_unit_tests() {
    let date = utc("2017-01-22 17:56:03");
    // PHP's test uses `jp` as the unknown locale; Carbon knows `jp`, so here it is `xx`.
    for (locale, short, full, with_time, without_year, month, month_year, day) in [
        (
            "en",
            "Jan 22, 2017",
            "January 22, 2017",
            "Jan 22, 2017 17:56",
            "Jan 22",
            "Jan",
            "January 2017",
            "Sun",
        ),
        (
            "fr",
            "22 janv. 2017",
            "22 janvier 2017",
            "22 janv. 2017 17:56",
            "22 janv.",
            "janv.",
            "janvier 2017",
            "dim.",
        ),
        (
            "xx",
            "Jan 22, 2017",
            "January 22, 2017",
            "Jan 22, 2017 17:56",
            "Jan 22",
            "Jan",
            "January 2017",
            "Sun",
        ),
    ] {
        assert_eq!(short_date(&date, locale), short);
        assert_eq!(full_date(&date, locale), full);
        assert_eq!(short_date_with_time(&date, locale, None), with_time);
        assert_eq!(short_date_without_year(&date, locale), without_year);
        assert_eq!(short_month(&date, locale), month);
        assert_eq!(full_month_and_date(&date, locale), month_year);
        assert_eq!(short_day(&date, locale), day);
    }

    let now = utc("2017-01-01 00:00:00");
    let parse = |input, timezone| parse_date_time_at(input, timezone, &now);
    let parsed = parse("2017-01-22 17:56:03", None).expect("a date");
    for (frequency, expected) in [
        ("week", "2017-01-29"),
        ("month", "2017-02-22"),
        ("year", "2018-01-22"),
    ] {
        let moved = add_time_according_to_frequency_type(&parsed, frequency, 1).expect("a date");
        assert_eq!(super::date(&moved), expected);
    }

    assert_eq!(parse("xF 2017", None), None);
    assert_eq!(parse_date_at("xF 2017", None, &now), None);

    let parsed = parse("20190120T232144Z", None).expect("a date");
    assert_eq!(timestamp(&parsed), "2019-01-20T23:21:44Z");
    assert_eq!(parsed.time_zone(), &TimeZone::UTC);
    let parsed = parse("2017-01-22 17:56:03", Some("America/New_York")).expect("a date");
    assert_eq!(timestamp(&parsed), "2017-01-22T22:56:03Z");
    let parsed = parse("2019-01-01 00:56:03", Some("Europe/Paris")).expect("a date");
    assert_eq!(timestamp(&parsed), "2018-12-31T23:56:03Z");
    let paris = civil::date(2019, 1, 1)
        .at(0, 56, 3, 0)
        .in_tz("Europe/Paris")
        .expect("a date");
    assert_eq!(timestamp(&to_utc(&paris)), "2018-12-31T23:56:03Z");

    assert_eq!(month_and_year_at(6, "en", None, &now), "Jul 2017");
    let billing = |interval| {
        super::date(&next_theoritical_billing_date_at(interval, None, &now).expect("a date"))
    };
    assert_eq!(billing("monthly"), "2017-02-01");
    assert_eq!(billing("yearly"), "2018-01-01");

    let years = list_of_years_at(2, 0, None, &now);
    assert_eq!(
        years.iter().map(|item| item.id).collect::<Vec<_>>(),
        [2017, 2016, 2015]
    );
    let years = list_of_years_at(2, -2, None, &now);
    assert_eq!((years[0].name, years[2].name), (2019, 2017));

    assert_eq!(list_of_months("en").len(), 12);
    assert_eq!(list_of_months("en")[0].name, "January");
    assert_eq!(list_of_days().len(), 31);

    let hours = list_of_hours("en");
    assert_eq!(hours.len(), 24);
    assert_eq!(
        (hours[0].id.as_str(), hours[0].name.as_str()),
        ("01:00", "01.00 AM")
    );
    assert_eq!(
        (hours[13].id.as_str(), hours[13].name.as_str()),
        ("14:00", "02.00 PM")
    );
    let hours = list_of_hours("fr");
    assert_eq!(
        (hours[0].id.as_str(), hours[0].name.as_str()),
        ("01:00", "01:00")
    );
    assert_eq!(
        (hours[13].id.as_str(), hours[13].name.as_str()),
        ("14:00", "14:00")
    );
}
