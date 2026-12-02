use serde::Deserialize;

use super::*;

#[derive(Deserialize)]
struct PhoneCase {
    tel: String,
    iso: Option<String>,
    outputs: std::collections::BTreeMap<String, String>,
}

#[test]
fn formats_phone_numbers_like_php() {
    let cases: Vec<PhoneCase> =
        serde_json::from_str(include_str!("../fixtures/phone.json")).expect("fixtures/phone.json");
    let mut failures = Vec::new();
    for case in &cases {
        for (name, expected) in &case.outputs {
            let format = match name.as_str() {
                "E164" => PhoneNumberFormat::E164,
                "INTERNATIONAL" => PhoneNumberFormat::International,
                "NATIONAL" => PhoneNumberFormat::National,
                "RFC3966" => PhoneNumberFormat::Rfc3966,
                other => panic!("unknown format {other}"),
            };
            let actual = format_telephone_number_by_iso(&case.tel, case.iso.as_deref(), format);
            if &actual != expected {
                failures.push(format!(
                    "{:?} {:?} {name}: PHP {expected:?}, Rust {actual:?}",
                    case.tel, case.iso
                ));
            }
        }
    }
    let total = cases.len() * 4;
    assert!(
        failures.is_empty(),
        "{} of {total} differ:\n{}",
        failures.len(),
        failures.join("\n")
    );
}
