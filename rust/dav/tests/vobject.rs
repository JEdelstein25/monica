//! Golden tests: for every fixture, parsing and serializing in Rust gives sabre/vobject's
//! bytes. The expected files come from `tests/fixtures/vobject/generate.php`.

use std::fs;
use std::path::{Path, PathBuf};

use monica_dav::vobject::{self, Document, Error, Splitter};

fn fixtures() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/vobject")
}

fn outcome(result: Result<Vec<u8>, Error>) -> Vec<u8> {
    match result {
        Ok(bytes) => bytes,
        Err(e) if e.is_parse_exception() => b"!error parse\n".to_vec(),
        Err(Error::InvalidData(_)) => b"!error invalid-data\n".to_vec(),
        Err(_) => b"!error php\n".to_vec(),
    }
}

fn split(data: &[u8]) -> Vec<u8> {
    let mut out = Vec::new();
    let mut splitter = Splitter::new(data);
    loop {
        match splitter.next_vcard() {
            Ok(Some(doc)) => out.extend(doc.serialize()),
            Ok(None) => break,
            Err(e) => {
                out.extend(outcome(Err(e)));
                break;
            }
        }
    }
    out
}

fn check(name: &str, actual: &[u8], failures: &mut Vec<String>) {
    let expected = fs::read(fixtures().join("expected").join(name)).unwrap_or_default();
    if actual != expected.as_slice() {
        failures.push(format!(
            "{name}\n--- expected\n{}\n--- actual\n{}",
            String::from_utf8_lossy(&expected),
            String::from_utf8_lossy(actual)
        ));
    }
}

#[test]
fn vobject_parse_then_serialize_matches_sabre() {
    let mut failures = Vec::new();
    let mut inputs: Vec<_> = fs::read_dir(fixtures().join("input"))
        .map(|dir| dir.filter_map(Result::ok).map(|e| e.path()).collect())
        .unwrap_or_default();
    inputs.sort();
    assert!(inputs.len() > 100, "fixtures missing: {}", inputs.len());
    for path in inputs {
        let name = path
            .file_name()
            .map(|n| n.to_string_lossy().into_owned())
            .unwrap_or_default();
        let data = fs::read(&path).unwrap_or_default();
        check(
            &name,
            &outcome(vobject::read(&data).map(|d| d.serialize())),
            &mut failures,
        );
        if name.ends_with(".vcf") || name.ends_with(".vcard") {
            check(&format!("{name}.split"), &split(&data), &mut failures);
        }
    }
    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
}

/// The same steps as `$builds` in generate.php, which follow ExportVCard, ExportTask and
/// ExportVCalendar.
#[test]
fn vobject_built_documents_match_sabre() -> Result<(), Error> {
    let mut failures = Vec::new();

    let mut vcard = Document::vcard(&[
        ("UID", "1d3f0c9e-5b7a-4c2e-9f10-3a2b4c5d6e7f"),
        ("SOURCE", "https://monica.test/people/h:Mzy4n9x"),
        ("VERSION", "4.0"),
    ]);
    for name in ["FN", "N", "NICKNAME"] {
        vcard.remove(name);
    }
    let p = vcard.create_property("FN", &["Zoë O'Brien-Łukasiewicz"]);
    vcard.add(p);
    let p = vcard.create_property("N", &["O'Brien-Łukasiewicz", "Zoë", "Maria"]);
    vcard.add(p);
    let p = vcard.create_property("NICKNAME", &["Zo, the; first"]);
    vcard.add(p);
    vcard.remove("GENDER");
    let p = vcard.create_property("GENDER", &["F"]);
    vcard.add(p);
    vcard.remove("PHOTO");
    let photo = format!(
        "data:image/png;base64,{}",
        "iVBORw0KGgoAAAANSUhEUg".repeat(8)
    );
    let p = vcard.create_property("PHOTO", &[photo]);
    vcard.add(p);
    let p = vcard.create_property("ORG", &["ACME; Inc, Ltd"]);
    vcard.add(p);
    let p = vcard.create_property(
        "TITLE",
        &["Head of Ünicode «ÿ» 日本語テキスト and a long tail to fold over the limit"],
    );
    vcard.add(p);
    let p = vcard.create_property("BDAY", &["--0510"]);
    vcard.add(p);
    let p = vcard.create_property_with(
        "ADR",
        &[
            "",
            "",
            "12 Rue de l'Église",
            "Paris",
            "Île-de-France",
            "75001",
            "France",
        ],
        &[("TYPE", &["home"])],
    )?;
    vcard.add(p);
    let p = vcard.create_property_with(
        "TEL",
        &["+33 1 23 45 67 89"],
        &[("TYPE", &["cell", "work"])],
    )?;
    vcard.add(p);
    let p = vcard.create_property_with(
        "EMAIL",
        &["zoe@example.com"],
        &[("TYPE", &["internet", "pref:\"1\""])],
    )?;
    vcard.add(p);
    let p = vcard.create_property_with(
        "socialProfile",
        &["https://twitter.com/zoe"],
        &[("type", &["twitter"])],
    )?;
    vcard.add(p);
    let p = vcard.create_property("URL", &["https://example.com/a,b"]);
    vcard.add(p);
    let p = vcard.create_property("NOTE", &["Line one\nLine two \\ with a backslash"]);
    vcard.add(p);
    vcard.remove("REV");
    let p = vcard.create_property("REV", &["20260101T120000Z"]);
    vcard.set(p);
    let p = vcard.create_property("CATEGORIES", &["friends", "family, extended"]);
    vcard.set(p);
    check("build-export-vcard.vcf", &vcard.serialize(), &mut failures);

    let mut vcal = Document::vcalendar(&[]);
    let mut vtodo = vcal.create_component("VTODO", &[]);
    for (name, value) in [
        ("UID", "7f6e5d4c-3b2a-4190-8f7e-6d5c4b3a2910"),
        ("SUMMARY", "Call Zoë about the trip; bring maps, tickets"),
        ("DTSTAMP", "20260102T030405Z"),
        ("CREATED", "20260102T030405Z"),
        (
            "DESCRIPTION",
            "First line\nSecond line, which is long enough that sabre has to fold it at seventy-five octets",
        ),
        ("ATTACH", "https://monica.test/people/h:Mzy4n9x"),
        ("STATUS", "COMPLETED"),
        ("COMPLETED", "20260103T000000Z"),
    ] {
        vtodo.set(vcal.create_property(name, &[value]));
    }
    vcal.add(vtodo);
    let tz = vcal.create_component("VTIMEZONE", &[("TZID", "Europe/Paris")]);
    vcal.add(tz);
    check("build-export-task.ics", &vcal.serialize(), &mut failures);

    let mut vcal = Document::vcalendar(&[]);
    let mut vevent = vcal.create_component("VEVENT", &[]);
    for (name, value, date) in [
        ("UID", "0a1b2c3d-4e5f-4a6b-8c7d-8e9f0a1b2c3d", false),
        ("DTSTART", "19600510", true),
        ("DTEND", "19600511", true),
        ("RRULE", "FREQ=YEARLY", false),
        ("DTSTAMP", "20260101T000000Z", false),
        ("CREATED", "20260101T000000Z", false),
        ("SUMMARY", "Birthday of Bono", false),
        ("ATTACH", "https://monica.test/people/h:Mzy4n9x", false),
        (
            "DESCRIPTION",
            "See Bono’s profile: https://monica.test/people/h:Mzy4n9x",
            false,
        ),
    ] {
        let mut p = vcal.create_property(name, &[value]);
        if date {
            p.set_parameter("VALUE", vec![b"DATE".to_vec()]);
        }
        vevent.set(p);
    }
    vcal.add(vevent);
    let tz = vcal.create_component("VTIMEZONE", &[("TZID", "UTC")]);
    vcal.add(tz);
    check(
        "build-export-birthday.ics",
        &vcal.serialize(),
        &mut failures,
    );

    assert!(
        failures.is_empty(),
        "{} mismatches:\n{}",
        failures.len(),
        failures.join("\n\n")
    );
    Ok(())
}

#[test]
fn vobject_new_documents_get_sabre_defaults() {
    let vcard = Document::vcard(&[]).serialize();
    let text = String::from_utf8_lossy(&vcard);
    assert!(text.starts_with("BEGIN:VCARD\r\nVERSION:4.0\r\nPRODID:-//Sabre//Sabre VObject 4.5.4//EN\r\nUID:sabre-vobject-"));
    let vcal = Document::vcalendar(&[]).serialize();
    assert_eq!(
        vcal,
        b"BEGIN:VCALENDAR\r\nVERSION:2.0\r\nPRODID:-//Sabre//Sabre VObject 4.5.4//EN\r\nCALSCALE:GREGORIAN\r\nEND:VCALENDAR\r\n"
    );
}
