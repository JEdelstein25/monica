//! PHP's `App\Helpers\SearchHelper`: the contacts a search box finds.

use laravel::db::{Builder, col};

use crate::models::{Contact, ContactField, ContactFieldType};

/// `SearchHelper::searchContacts`: the account's contacts that `needle` finds, sorted by
/// `order_by_column` in `direction`, in the address book `address_book_id` (`None` for the
/// default one; see [`Contact::in_address_book`]).
///
/// A needle such as `email:ada@` looks for contacts with a field of the type named `email`
/// (matched with `LIKE`, so case-insensitively) whose value starts with `ada@`; an unknown
/// type finds nothing. Any other needle goes to [`Contact::search`].
///
/// # Errors
///
/// Fails when looking the field type up fails.
pub async fn search_contacts(
    needle: &str,
    account_id: i64,
    order_by_column: &str,
    direction: &str,
    address_book_id: Option<i64>,
) -> laravel::Result<Builder<Contact>> {
    let Some((field, term)) = field_search(needle) else {
        return Ok(Contact::search(
            Contact::query(),
            needle,
            account_id,
            order_by_column,
            direction,
            None,
        )
        .filter(Contact::in_address_book(address_book_id)));
    };
    let field_id = ContactFieldType::query()
        .filter(ContactFieldType::account_id.eq(account_id))
        .filter(ContactFieldType::name.like(field))
        .first()
        .await?
        .map_or(0, |field| field.id);
    let order = col(order_by_column);
    Ok(Contact::query()
        .has_where(
            Contact::contact_fields,
            ContactField::account_id.eq(account_id)
                & ContactField::data.like(format!("{term}%"))
                & ContactField::contact_field_type_id.eq(field_id),
        )
        .filter(col("contacts.deleted_at").is_null())
        .filter(Contact::in_address_book(address_book_id))
        .order_by(if direction.eq_ignore_ascii_case("desc") {
            order.desc()
        } else {
            order.asc()
        }))
}

/// PHP's `preg_match('/(.{1,})[:](.{1,})/', $needle)`: the field and the term of a `field:term`
/// needle. The field runs to the last colon that has text on both sides, and neither part
/// crosses a line break; the first line with such a colon counts.
fn field_search(needle: &str) -> Option<(&str, &str)> {
    needle.split('\n').find_map(|line| {
        line.char_indices()
            .rev()
            .filter(|&(i, c)| c == ':' && i > 0 && i + 1 < line.len())
            .map(|(i, _)| (&line[..i], &line[i + 1..]))
            .next()
    })
}

#[cfg(test)]
mod tests {
    use laravel::db::{self, values};
    use laravel::model::create;
    use laravel::testing::prelude::*;

    use super::*;

    #[test]
    fn splits_field_searches_like_php() {
        for (needle, expected) in [
            ("email:ada@", Some(("email", "ada@"))),
            ("a:b:c", Some(("a:b", "c"))),
            ("a:b:", Some(("a", "b:"))),
            (":ab", None),
            ("ab:", None),
            ("ab", None),
            ("x\na:b", Some(("a", "b"))),
            ("a\n:b", None),
            ("é:ü", Some(("é", "ü"))),
        ] {
            assert_eq!(field_search(needle), expected, "{needle:?}");
        }
    }

    fn app() -> Application {
        let mut builder = Application::configure().for_testing(env!("CARGO_MANIFEST_DIR"));
        for (key, default) in [
            ("DB_TEST_HOST", "127.0.0.1"),
            ("DB_TEST_PORT", "3306"),
            ("DB_TEST_DATABASE", "monica_test"),
            ("DB_TEST_USERNAME", "monica"),
            ("DB_TEST_PASSWORD", "monica"),
        ] {
            if std::env::var_os(key).is_none() {
                builder = builder.with_env(key, default);
            }
        }
        builder.with_config(crate::db::configure_testing).create()
    }

    /// tests/Unit/Helpers/SearchHelperTest.php, plus a field search that finds a contact.
    #[laravel::test(app = app)]
    async fn searches_contacts_like_php() -> laravel::Result<()> {
        let account_id = db::table("accounts")
            .insert_get_id(values! { api_key: "search-helper-test" }, "id")
            .await?;
        let result = async {
            let ada = create!(Contact {
                account_id,
                first_name: "Adalberta",
                default_avatar_color: "#fdb660",
            })
            .await?;
            let ids = |contacts: Vec<Contact>| contacts.iter().map(|c| c.id).collect::<Vec<_>>();

            let found = search_contacts("Adalberta", account_id, "created_at", "asc", None).await?;
            assert_eq!(ids(found.get().await?), [ada.id]);
            let wrong =
                search_contacts("wrongsearchfield:1", account_id, "created_at", "asc", None)
                    .await?;
            assert_eq!(ids(wrong.get().await?), Vec::<i64>::new());

            let email = create!(ContactFieldType {
                account_id,
                name: "Email"
            })
            .await?;
            create!(ContactField {
                account_id,
                contact_id: ada.id,
                contact_field_type_id: email.id,
                data: "ada@example.test",
            })
            .await?;
            let by_field = search_contacts("email:ada@", account_id, "id", "asc", None).await?;
            assert_eq!(ids(by_field.get().await?), [ada.id]);
            let not_prefix =
                search_contacts("email:example", account_id, "id", "asc", None).await?;
            assert_eq!(ids(not_prefix.get().await?), Vec::<i64>::new());
            let other_book =
                search_contacts("email:ada@", account_id, "id", "asc", Some(1)).await?;
            assert_eq!(ids(other_book.get().await?), Vec::<i64>::new());
            laravel::Result::Ok(())
        }
        .await;
        db::query!("DELETE FROM contact_fields WHERE account_id = {account_id}")
            .update()
            .await?;
        db::query!("DELETE FROM contact_field_types WHERE account_id = {account_id}")
            .update()
            .await?;
        db::query!("DELETE FROM contacts WHERE account_id = {account_id}")
            .update()
            .await?;
        db::query!("DELETE FROM accounts WHERE id = {account_id}")
            .update()
            .await?;
        result
    }
}
