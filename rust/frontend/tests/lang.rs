//! The translator gives what Monica 4.x's PHP gives; every expected value here was captured by
//! running the PHP app (scripts/legacy/tinker.sh).

use monica_frontend::lang::{trans, trans_choice};
use serde_json::Value;

#[test]
fn trans_choice_matches_php_for_the_release_notice() {
    let fixture: Value =
        serde_json::from_str(include_str!("fixtures/trans_choice.json")).expect("fixture");
    let key = fixture["key"].as_str().expect("key");
    let expected = fixture["expected"].as_object().expect("expected");

    for locale in ["en", "fr", "ru", "ar"] {
        assert!(expected.contains_key(locale), "fixture lacks {locale}");
    }
    for (locale, by_count) in expected {
        for (count, want) in by_count.as_object().expect("counts") {
            let number: i64 = count.parse().expect("count");
            let got = trans_choice(key, number, &[("number", count)], locale);
            assert_eq!(got, want.as_str().expect("string"), "{locale} with {count}");
        }
    }
}

#[test]
fn inline_conditions_win_over_plural_rules() {
    let line = "{0} none|{1} one :count|[2,4] few :count|[5,*] many :count";
    assert_eq!(trans_choice(line, 0, &[], "en"), "none");
    assert_eq!(trans_choice(line, 3, &[], "en"), "few 3");
    assert_eq!(trans_choice(line, 7, &[], "en"), "many 7");
    assert_eq!(trans_choice("{0}  none  |a|b", 0, &[], "en"), "none");
    assert_eq!(trans_choice("{0} none|a|b", 2, &[], "en"), "a");
    // PHP reads a leading {count} as a condition that never holds and strips it.
    assert_eq!(
        trans_choice(
            "settings.personalization_genders_list_contact_number",
            5,
            &[("count", "5")],
            "en"
        ),
        " contacts"
    );
}

#[test]
fn trans_replaces_and_falls_back_like_php() {
    assert_eq!(
        trans(
            "validation.required",
            &[("attribute", "email address")],
            "fr"
        ),
        "Le champ email address est obligatoire."
    );
    assert_eq!(
        trans("validation.required", &[("ATTRIBUTE", "x")], "en"),
        "The :attribute field is required."
    );
    assert_eq!(
        trans(
            ":name :Name :NAME :names",
            &[("name", "bob"), ("names", "many")],
            "en"
        ),
        "bob Bob BOB many"
    );
    assert_eq!(trans("app.does_not_exist", &[], "fr"), "app.does_not_exist");
    assert_eq!(trans("app.main_nav_dashboard", &[], "xx"), "Dashboard");
    assert_eq!(
        trans("app.main_nav_dashboard", &[], "fr"),
        "Tableau de bord"
    );
    // No package registers the confirmation namespace, so PHP returns the key.
    assert_eq!(
        trans("confirmation::confirmation.resend", &[], "fr"),
        "confirmation::confirmation.resend"
    );
    assert_eq!(
        trans(
            "The :attribute must contain at least one letter.",
            &[("attribute", "pw")],
            "fr"
        ),
        "Le champ pw doit avoir au moins une lettre."
    );
}
