//! PHP's `App\Helpers\TimezoneHelper`: the timezone list of the settings page, and the
//! replacements for deprecated timezone names.
//!
//! The identifiers and their location comments are PHP's (`DateTimeZone::listIdentifiers()` and
//! `getLocation()`), in `data/timezones.json`; the offsets come from the timezone database
//! Laravel bundles, at the current time.

use std::collections::BTreeMap;
use std::sync::LazyLock;

use laravel::time::Timestamp;
use laravel::time::tz::TimeZone;
use serde::Serialize;

use super::collection::sort_by_collator;

/// One timezone of [`list_of_timezones`].
#[derive(Debug, Clone, PartialEq, Eq, Serialize)]
pub struct TimezoneItem {
    /// The UTC offset as a number: `-330` for `-03:30`.
    pub id: i32,
    pub timezone: &'static str,
    /// "(UTC +01:00) France (Paris)".
    pub name: String,
}

/// `TimezoneHelper::getListOfTimezones`: every timezone with its offset now, by offset and then
/// by name in the `locale`'s collation.
pub fn list_of_timezones(locale: &str) -> Vec<TimezoneItem> {
    list_of_timezones_at(laravel::now().timestamp(), locale)
}

/// `TimezoneHelper::adjustEquivalentTimezone`: the current name of a deprecated timezone
/// Monica's users have, or `timezone` itself.
pub fn adjust_equivalent_timezone(timezone: &str) -> &str {
    match timezone {
        "Australia/Canberra" => "Australia/Sydney",
        "Asia/Calcutta" => "Asia/Kolkata",
        "Asia/Chongqing" => "Asia/Shanghai",
        "Asia/Katmandu" => "Asia/Kathmandu",
        "Asia/Rangoon" => "Asia/Yangon",
        "Asia/Ulan_Bator" => "Asia/Ulaanbaatar",
        "Canada/Atlantic" => "America/Halifax",
        "Canada/Newfoundland" => "America/St_Johns",
        "Canada/Saskatchewan" => "America/Regina",
        // Not an equivalent, but the same zone.
        "Etc/Greenwich" => "UTC",
        "Pacific/Samoa" => "Pacific/Pago_Pago",
        "US/Alaska" => "America/Anchorage",
        "US/Arizona" => "America/Phoenix",
        "US/Central" => "America/Chicago",
        "US/East-Indiana" => "America/Indiana/Indianapolis",
        "US/Eastern" => "America/New_York",
        "US/Mountain" => "America/Denver",
        other => other,
    }
}

/// PHP's identifiers and their `zone.tab` comments, in PHP's order.
static ZONES: LazyLock<Vec<(&'static str, &'static str)>> = LazyLock::new(|| {
    let zones: serde_json::Map<String, serde_json::Value> =
        serde_json::from_str(include_str!("data/timezones.json"))
            .expect("data/timezones.json is valid");
    zones
        .into_iter()
        .map(|(name, comment)| {
            let comment = comment.as_str().unwrap_or_default().to_owned();
            (&*name.leak(), &*comment.leak())
        })
        .collect()
});

fn list_of_timezones_at(now: Timestamp, locale: &str) -> Vec<TimezoneItem> {
    let mut by_offset: BTreeMap<i32, Vec<TimezoneItem>> = BTreeMap::new();
    for &(timezone, comment) in ZONES.iter() {
        let Ok(zone) = TimeZone::get(timezone) else {
            continue;
        };
        let item = format_timezone(timezone, comment, zone.to_offset(now).seconds());
        by_offset.entry(item.id).or_default().push(item);
    }
    by_offset
        .into_values()
        .flat_map(|mut items| {
            sort_by_collator(&mut items, locale, |item| &item.name);
            items
        })
        .collect()
}

fn format_timezone(timezone: &'static str, comment: &str, offset_seconds: i32) -> TimezoneItem {
    let minutes = offset_seconds.abs() / 60;
    let sign = if offset_seconds < 0 { '-' } else { '+' };
    let offset = format!("{sign}{:02}:{:02}", minutes / 60, minutes % 60);
    let name = if timezone == "UTC" {
        "(UTC) Universal Time Coordinated".to_owned()
    } else {
        let city = match timezone.find('/') {
            Some(i) if i > 0 => &timezone[i + 1..],
            _ => timezone,
        };
        let city = city
            .replace("St_", "St. ")
            .replace('/', ", ")
            .replace('_', " ");
        if comment.is_empty() {
            format!("(UTC {offset}) {city}")
        } else {
            format!("(UTC {offset}) {comment} ({city})")
        }
    };
    let id = (minutes / 60 * 100 + minutes % 60) * offset_seconds.signum();
    TimezoneItem { id, timezone, name }
}

#[cfg(test)]
mod tests {
    use serde_json::{Value, json};

    use super::*;

    #[test]
    fn the_list_matches_php() {
        let fixture: Value =
            serde_json::from_str(include_str!("fixtures/timezones.json")).expect("a valid fixture");
        for case in fixture.as_array().expect("cases") {
            let now: Timestamp =
                format!("{}Z", case["now"].as_str().expect("now").replace(' ', "T"))
                    .parse()
                    .expect("now");
            let expected = case["list"].as_array().expect("list");
            let actual = list_of_timezones_at(now, "en");
            let actual: Vec<Value> = actual.iter().map(|item| json!(item)).collect();
            let differences: Vec<String> = expected
                .iter()
                .zip(&actual)
                .filter(|(php, rust)| php != rust)
                .map(|(php, rust)| format!("PHP {php}\nRust {rust}"))
                .collect();
            assert!(
                differences.is_empty(),
                "at {}:\n{}",
                case["now"],
                differences.join("\n")
            );
            assert_eq!(actual.len(), expected.len());
        }
    }

    // Ported from DateHelperTest::test_old_timezones_exists.
    #[test]
    fn every_timezone_monica_has_used_is_listed() {
        let old = [
            "US/Eastern",
            "US/Central",
            "America/Los_Angeles",
            "Pacific/Midway",
            "Pacific/Samoa",
            "Pacific/Honolulu",
            "US/Alaska",
            "America/Tijuana",
            "US/Arizona",
            "America/Chihuahua",
            "America/Mazatlan",
            "US/Mountain",
            "America/Managua",
            "America/Mexico_City",
            "America/Monterrey",
            "Canada/Saskatchewan",
            "America/Bogota",
            "US/East-Indiana",
            "America/Lima",
            "Canada/Atlantic",
            "America/Caracas",
            "America/La_Paz",
            "America/Santiago",
            "Canada/Newfoundland",
            "America/Sao_Paulo",
            "America/Argentina/Buenos_Aires",
            "America/Noronha",
            "Atlantic/Azores",
            "Atlantic/Cape_Verde",
            "Africa/Casablanca",
            "Europe/London",
            "Etc/Greenwich",
            "Europe/Lisbon",
            "Africa/Monrovia",
            "UTC",
            "Europe/Amsterdam",
            "Europe/Belgrade",
            "Europe/Berlin",
            "Europe/Bratislava",
            "Europe/Brussels",
            "Europe/Budapest",
            "Europe/Copenhagen",
            "Europe/Ljubljana",
            "Europe/Madrid",
            "Europe/Paris",
            "Europe/Prague",
            "Europe/Rome",
            "Europe/Sarajevo",
            "Europe/Skopje",
            "Europe/Stockholm",
            "Europe/Vienna",
            "Europe/Warsaw",
            "Africa/Lagos",
            "Europe/Zagreb",
            "Europe/Zurich",
            "Europe/Athens",
            "Europe/Bucharest",
            "Africa/Cairo",
            "Africa/Harare",
            "Europe/Helsinki",
            "Europe/Istanbul",
            "Asia/Jerusalem",
            "Africa/Johannesburg",
            "Europe/Riga",
            "Europe/Sofia",
            "Europe/Tallinn",
            "Europe/Vilnius",
            "Asia/Baghdad",
            "Asia/Kuwait",
            "Europe/Minsk",
            "Africa/Nairobi",
            "Asia/Riyadh",
            "Europe/Volgograd",
            "Asia/Tehran",
            "Asia/Muscat",
            "Asia/Baku",
            "Europe/Moscow",
            "Asia/Tbilisi",
            "Asia/Yerevan",
            "Asia/Kabul",
            "Asia/Karachi",
            "Asia/Tashkent",
            "Asia/Calcutta",
            "Asia/Kolkata",
            "Asia/Katmandu",
            "Asia/Almaty",
            "Asia/Dhaka",
            "Asia/Yekaterinburg",
            "Asia/Rangoon",
            "Asia/Bangkok",
            "Asia/Jakarta",
            "Asia/Novosibirsk",
            "Asia/Hong_Kong",
            "Asia/Chongqing",
            "Asia/Krasnoyarsk",
            "Asia/Kuala_Lumpur",
            "Australia/Perth",
            "Asia/Singapore",
            "Asia/Taipei",
            "Asia/Ulan_Bator",
            "Asia/Urumqi",
            "Asia/Irkutsk",
            "Asia/Tokyo",
            "Asia/Seoul",
            "Australia/Adelaide",
            "Australia/Darwin",
            "Australia/Brisbane",
            "Australia/Canberra",
            "Pacific/Guam",
            "Australia/Hobart",
            "Australia/Melbourne",
            "Pacific/Port_Moresby",
            "Australia/Sydney",
            "Asia/Yakutsk",
            "Asia/Vladivostok",
            "Pacific/Auckland",
            "Pacific/Fiji",
            "Pacific/Kwajalein",
            "Asia/Kamchatka",
            "Asia/Magadan",
            "Pacific/Tongatapu",
        ];
        let list = list_of_timezones_at(Timestamp::UNIX_EPOCH, "en");
        let missed: Vec<&str> = old
            .iter()
            .map(|timezone| adjust_equivalent_timezone(timezone))
            .filter(|timezone| !list.iter().any(|item| item.timezone == *timezone))
            .collect();
        assert!(missed.is_empty(), "missed timezones: {missed:?}");
    }
}
