//! `tests/Unit/Models/IdHasherTest.php`, and the fixture of ids that the PHP app encoded
//! (`fixtures/id_hasher.json`, written by `App\Services\Instance\IdHasher` with hashids 4.1.0).

use serde_json::Value;

use super::{DecodeIdError, IdHasher};

fn fixture() -> Value {
    serde_json::from_str(include_str!("fixtures/id_hasher.json")).expect("fixture is JSON")
}

fn fixture_hasher(fixture: &Value) -> IdHasher {
    let salt = fixture["salt"].as_str().expect("salt");
    let length = fixture["length"].as_u64().expect("length");
    IdHasher::new(salt, usize::try_from(length).expect("length fits"))
}

#[test]
fn it_prepends_the_id_with_the_letter_h() {
    let hasher = IdHasher::new("your-salt-string", 18);

    assert!(hasher.encode_id(2_147_483_647).starts_with('h'));
}

#[test]
fn it_returns_the_id_back() {
    let hasher = IdHasher::new("your-salt-string", 18);

    for id in [0, 1, 7_319, 1_804_289_383, u64::MAX] {
        assert_eq!(hasher.decode_id(&hasher.encode_id(id)), Ok(id));
    }
}

#[test]
fn it_gets_an_exception_when_the_id_is_not_valid() {
    let hasher = IdHasher::new("your-salt-string", 18);

    assert_eq!(
        hasher.decode_id("1804289383"),
        Err(DecodeIdError::WrongId("1804289383".to_owned()))
    );
}

#[test]
fn a_hash_is_never_shorter_than_the_length() {
    for length in [0, 1, 5, 18, 40] {
        let hasher = IdHasher::new("your-salt-string", length);
        for id in [0, 1, 99, u64::MAX] {
            let hash = hasher.encode_id(id);
            assert!(hash.len() - 2 >= length, "{hash} for {id} at {length}");
            assert_eq!(hasher.decode_id(&hash), Ok(id));
        }
    }
}

#[test]
fn ids_the_php_app_encoded_decode_and_encode_identically() {
    let fixture = fixture();
    let hasher = fixture_hasher(&fixture);
    let encoded = fixture["encoded"].as_array().expect("encoded");
    assert_eq!(encoded.len(), 1_000);

    for entry in encoded {
        let id = entry["id"].as_u64().expect("id");
        let hash = entry["hash"].as_str().expect("hash");
        assert_eq!(hasher.encode_id(id), hash, "encoding {id}");
        assert_eq!(hasher.decode_id(hash), Ok(id), "decoding {hash}");
    }
}

#[test]
fn strings_decode_as_the_php_app_decodes_them() {
    let fixture = fixture();
    let hasher = fixture_hasher(&fixture);

    for entry in fixture["decoded"].as_array().expect("decoded") {
        let input = entry["input"].as_str().expect("input");
        // PHP decodes an id past u64::MAX into a numeric string, and the lookup then finds no
        // row: a 404, not PHP's WrongIdException.
        let expected = match entry["id"].as_str() {
            None => Err(DecodeIdError::WrongId(input.to_owned())),
            Some(id) => {
                let id: u128 = id.parse().expect("id is a number");
                u64::try_from(id).map_err(|_| DecodeIdError::NoSuchId(id))
            }
        };
        assert_eq!(hasher.decode_id(input), expected, "decoding {input:?}");
    }
}

#[test]
fn another_salt_gives_other_hashes() {
    let fixture = fixture();
    let other = IdHasher::new("another salt entirely", 18);

    let entry = &fixture["encoded"][1];
    let hash = entry["hash"].as_str().expect("hash");
    assert_ne!(other.encode_id(entry["id"].as_u64().expect("id")), hash);
    assert!(other.decode_id(hash).is_err());
}
