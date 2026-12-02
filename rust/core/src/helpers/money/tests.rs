use std::collections::BTreeMap;

use serde::Deserialize;

use super::*;

#[derive(Deserialize)]
struct Fixture {
    cases: Vec<Case>,
    plain: Vec<PlainCase>,
    parse: Vec<ParseCase>,
}

#[derive(Deserialize)]
struct Case {
    locale: String,
    iso: Option<String>,
    amount: i64,
    /// `None` where PHP throws.
    outputs: Option<BTreeMap<String, String>>,
}

#[derive(Deserialize)]
struct PlainCase {
    iso: Option<String>,
    amount: Option<i64>,
    exchange: Option<String>,
    value: Option<String>,
    format: Option<String>,
}

#[derive(Deserialize)]
struct ParseCase {
    iso: Option<String>,
    input: String,
    output: Option<i64>,
}

fn fixture() -> Fixture {
    serde_json::from_str(include_str!("../fixtures/money.json")).expect("fixtures/money.json")
}

#[test]
fn formats_like_php() {
    let mut failures = Vec::new();
    let cases = fixture().cases;
    for case in &cases {
        let (l, iso, amount) = (case.locale.as_str(), case.iso.as_deref(), Some(case.amount));
        let mut actual = BTreeMap::new();
        let result = format(amount, iso, l).and_then(|formatted| {
            actual.insert("format".to_owned(), formatted);
            if iso.is_some() {
                actual.insert("value".to_owned(), value(amount, iso, l)?);
            }
            Ok(())
        });
        let actual = result.ok().map(|()| actual);
        if actual != case.outputs {
            failures.push(format!(
                "{l} {iso:?} {amount:?}: PHP {:?}, Rust {actual:?}",
                case.outputs
            ));
        }
    }
    assert!(
        failures.is_empty(),
        "{} of {} differ:\n{}",
        failures.len(),
        cases.len(),
        failures.join("\n")
    );
}

#[test]
fn exchange_values_and_parsing_match_php() {
    let fixture = fixture();
    for case in &fixture.plain {
        let iso = case.iso.as_deref();
        assert_eq!(
            exchange_value(case.amount, iso).ok(),
            case.exchange,
            "exchangeValue({:?}, {iso:?})",
            case.amount
        );
        if iso.is_none() {
            assert_eq!(
                value(case.amount, None, "en").ok(),
                case.value,
                "getValue({:?})",
                case.amount
            );
            assert_eq!(
                format(case.amount, None, "en").ok(),
                case.format,
                "format({:?})",
                case.amount
            );
        }
    }
    for case in &fixture.parse {
        let iso = case.iso.as_deref();
        assert_eq!(
            parse_input(&case.input, iso).ok(),
            case.output,
            "parseInput({:?}, {iso:?})",
            case.input
        );
    }
}

/// tests/Unit/Helpers/MoneyHelperTest.php.
#[test]
fn php_unit_test_cases() {
    let eur = Some("EUR");
    assert_eq!(format(Some(50000), eur, "en"), Ok("€500.00".to_owned()));
    assert_eq!(format(Some(503829), eur, "en"), Ok("€5,038.29".to_owned()));
    assert_eq!(value(Some(503829), eur, "en"), Ok("5038.29".to_owned()));
    assert_eq!(exchange_value(Some(503829), eur), Ok("5038.29".to_owned()));
    assert_eq!(
        format(Some(50000), eur, "fr"),
        Ok("500,00\u{a0}€".to_owned())
    );
    assert_eq!(
        format(Some(503829), eur, "fr"),
        Ok("5\u{202f}038,29\u{a0}€".to_owned())
    );
    assert_eq!(value(Some(503829), eur, "fr"), Ok("5038,29".to_owned()));
    assert_eq!(
        format(Some(5038), Some("JPY"), "en"),
        Ok("¥5,038".to_owned())
    );
    assert_eq!(value(Some(5038), Some("JPY"), "en"), Ok("5038".to_owned()));
    assert_eq!(
        exchange_value(Some(5038), Some("JPY")),
        Ok("5038".to_owned())
    );
    assert_eq!(
        format(Some(273412), Some("GBP"), "en"),
        Ok("£2,734.12".to_owned())
    );
    assert_eq!(
        format(Some(1234567), Some("BRL"), "en"),
        Ok("R$12,345.67".to_owned())
    );
    assert_eq!(format(Some(500), None, "en"), Ok("500".to_owned()));
    assert_eq!(format(Some(5000), None, "en"), Ok("5,000".to_owned()));
    assert_eq!(format(None, None, "en"), Ok("0".to_owned()));
    assert_eq!(parse_input("500.00", eur), Ok(50000));
    assert_eq!(parse_input("5038.29", eur), Ok(503829));
    assert_eq!(
        format(Some(1), Some("BYR"), "en"),
        Err(MoneyError::UnknownCurrency("BYR".to_owned()))
    );
}

struct Debt(Option<i64>, Option<&'static str>);

impl AmountFormatter for Debt {
    fn raw_amount(&self) -> Option<i64> {
        self.0
    }
    fn currency_iso(&self) -> Option<&str> {
        self.1
    }
}

#[test]
fn amount_formatter_treats_zero_as_no_amount() {
    let debt = Debt(Some(503829), Some("EUR"));
    assert_eq!(debt.amount(), Ok(Some("5038.29".to_owned())));
    assert_eq!(debt.value("fr"), Ok("5038,29".to_owned()));
    assert_eq!(debt.display_value("en"), Ok("€5,038.29".to_owned()));
    assert_eq!(debt.parse_amount("12.5"), Ok(1250));
    for debt in [Debt(Some(0), Some("EUR")), Debt(None, None)] {
        assert_eq!(debt.amount(), Ok(None));
        assert_eq!(debt.value("en"), Ok("".to_owned()));
        assert_eq!(debt.display_value("en"), Ok("".to_owned()));
    }
}
