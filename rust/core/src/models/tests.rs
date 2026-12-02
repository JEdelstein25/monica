//! Tests of the ported models against the dev MySQL's `monica_test` database (`DB_TEST_*`).
//! Each test creates its own account and deletes it at the end; every table here cascades from
//! `accounts`. Expected values come from PHP (`tests/Unit/Models` and the PHP app's output).

use laravel::db::{self, col, values};
use laravel::model::{create, joined, update};
use laravel::storage;
use laravel::testing::prelude::*;
use laravel::time::ToSpan;

use crate::binding::{Bind, RouteBinding, testing::act_as_account};
use crate::db::{Prunable, SoftDeletes, prune};
use crate::hashing::IdHasher;
use crate::models::{
    Address, Company, Contact, ContactField, ContactFieldType, ContactTag, Gender, Occupation,
    Place, Tag,
};
use crate::scoping::AccountScoped;

const SALT: &str = "models test salt";

async fn show_contact(Bind(contact): Bind<Contact>) -> String {
    contact.first_name.clone()
}

pub(super) fn app() -> Application {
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
    builder
        .with_envs([("HASH_SALT", SALT), ("HASH_LENGTH", "18")])
        .with_config(|config, env| {
            config.discover("monica_core", env);
            crate::db::configure_testing(config, env);
        })
        .with_services(|app| {
            app.routing().web(|route| {
                route.get("/people/{contact}", show_contact);
            });
        })
        .create()
}

pub(super) async fn account() -> laravel::Result<i64> {
    db::table("accounts")
        .insert_get_id(values! { api_key: "models-test" }, "id")
        .await
}

pub(super) async fn delete_account(id: i64) -> laravel::Result<()> {
    db::table("accounts")
        .filter(col("id").eq(id))
        .delete()
        .await?;
    Ok(())
}

pub(super) async fn contact(account_id: i64, first_name: &str) -> laravel::Result<Contact> {
    create!(Contact {
        account_id,
        first_name,
        default_avatar_color: "#fdb660",
    })
    .await
}

#[laravel::test(app = app)]
async fn names_follow_the_name_order() -> laravel::Result<()> {
    let account_id = account().await?;
    let mut c = contact(account_id, "Peter").await?;
    c.middle_name = Some("H".into());
    c.last_name = Some("Gregory".into());
    c.nickname = Some("Rambo".into());

    // ContactTest::name_attribute_returns_name_in_the_right_order.
    for (order, name) in [
        ("firstname_lastname", "Peter H Gregory"),
        ("lastname_firstname", "Gregory H Peter"),
        ("firstname_lastname_nickname", "Peter H Gregory (Rambo)"),
        ("firstname_nickname_lastname", "Peter H (Rambo) Gregory"),
        ("lastname_firstname_nickname", "Gregory Peter H (Rambo)"),
        ("lastname_nickname_firstname", "Gregory (Rambo) Peter H"),
        ("nickname_firstname_lastname", "Rambo (Peter H Gregory)"),
        ("nickname_lastname_firstname", "Rambo (Gregory Peter H)"),
        (
            "nickname_bracketed_firstname_lastname",
            "Rambo (Peter H) Gregory",
        ),
        ("nickname", "Rambo"),
    ] {
        assert_eq!(c.name(order), name, "{order}");
    }

    c.last_name = None;
    assert_eq!(c.name("nickname_firstname_lastname"), "Rambo (Peter H)");
    assert_eq!(c.name("nickname_lastname_firstname"), "Rambo (Peter H)");
    assert_eq!(
        c.name("nickname_bracketed_firstname_lastname"),
        "Rambo (Peter H)"
    );

    c.middle_name = None;
    c.last_name = Some("Gregory".into());
    c.nickname = None;
    assert_eq!(c.name("nickname"), "Peter Gregory");
    assert_eq!(c.initials("lastname_firstname", "en"), "GP");
    assert_eq!(c.incomplete_name("firstname_lastname"), "Peter G");

    c.is_dead = true;
    c.middle_name = Some("H".into());
    assert_eq!(c.name("firstname_lastname"), "Peter H Gregory ⚰");
    assert_eq!(c.initials("firstname_lastname", "en"), "PHG");

    // get_initials_with_special_chars, and letters Str::ascii drops or transliterates.
    c.first_name = "Änders".into();
    c.middle_name = None;
    c.last_name = Some("Ürgen".into());
    assert_eq!(c.initials("lastname_firstname", "de"), "UA");
    c.is_dead = false;
    c.first_name = "王小明".into();
    c.last_name = None;
    assert_eq!(c.initials("firstname_lastname", "zh"), "WXM");
    c.first_name = "Ωμέγα".into();
    c.last_name = Some("すし".into());
    assert_eq!(c.initials("firstname_lastname", "ja"), "Os");

    assert!(!c.set_name("", None, None));
    assert!(c.set_name("John", Some("Doe"), None));
    c.set_avatar_color(None);
    assert!(Contact::AVATAR_COLORS.contains(&c.default_avatar_color.as_str()));

    delete_account(account_id).await
}

#[laravel::test(app = app)]
async fn saving_trims_names_as_php_s_mutators_do() -> laravel::Result<()> {
    let account_id = account().await?;
    let created = create!(Contact {
        account_id,
        first_name: "  Peter ",
        last_name: " Gregory ",
        nickname: "",
        default_avatar_color: "#fdb660",
    })
    .await?;
    let mut row = Contact::find_or_fail(created.id).await?;
    assert_eq!(row.first_name, "Peter");
    assert_eq!(row.last_name.as_deref(), Some("Gregory"));
    assert_eq!(row.nickname, None);

    update!(row {
        nickname: " Rambo ",
        last_name: "0"
    })
    .await?;
    let row = Contact::find_or_fail(created.id).await?;
    assert_eq!(row.nickname.as_deref(), Some("Rambo"));
    assert_eq!(row.last_name, None);

    delete_account(account_id).await
}

#[laravel::test(app = app)]
async fn search_builds_php_s_where_clause() -> laravel::Result<()> {
    let account_id = account().await?;
    let other = account().await?;
    let peter = create!(Contact {
        account_id,
        first_name: "Peter",
        last_name: "Gregory",
        default_avatar_color: "#fdb660",
    })
    .await?;
    let bob = create!(Contact {
        account_id,
        first_name: "Bob",
        job: "smith",
        is_starred: true,
        default_avatar_color: "#fdb660",
    })
    .await?;
    let mut gone = contact(account_id, "Peterson").await?;
    gone.soft_delete().await?;
    contact(other, "Peter").await?;

    let query = Contact::search(Contact::query(), "pet smi", account_id, "id", "asc", None);
    let sql = query.to_sql()?;
    let likes = Contact::SEARCHABLE_COLUMNS
        .map(|column| format!("`contacts`.`{column}` like ?"))
        .join(" or ");
    assert_eq!(
        sql.text(),
        format!(
            "select * from `contacts` where `contacts`.`account_id` = ? and ({likes} or {likes}) \
             and `contacts`.`deleted_at` is null order by `id` asc"
        )
    );
    assert_eq!(sql.bindings().len(), 13);

    let ids = |contacts: Vec<Contact>| contacts.iter().map(|c| c.id).collect::<Vec<_>>();
    assert_eq!(ids(query.get().await?), [peter.id, bob.id]);
    let starred = Contact::search(
        Contact::query(),
        "",
        account_id,
        "is_starred",
        "desc",
        Some("firstnameAZ"),
    );
    assert_eq!(ids(starred.get().await?), [bob.id, peter.id]);
    // `_` stays a wildcard, as in PHP.
    let wildcard = Contact::search(Contact::query(), "sm_th", account_id, "id", "asc", None);
    assert_eq!(ids(wildcard.get().await?), [bob.id]);

    delete_account(account_id).await?;
    delete_account(other).await
}

#[laravel::test(app = app)]
async fn relations_load(app: Application) -> laravel::Result<()> {
    let account_id = account().await?;
    let gender = create!(Gender {
        account_id,
        name: "Woman",
        r#type: Gender::FEMALE
    })
    .await?;
    let c = create!(Contact {
        account_id,
        first_name: "Peter",
        gender_id: gender.id,
        default_avatar_color: "#fdb660",
    })
    .await?;
    let tag = create!(Tag {
        account_id,
        name: "friend",
        name_slug: "friend"
    })
    .await?;
    c.tags()
        .attach((&tag, joined!(ContactTag { account_id })))
        .await?;

    let place = create!(Place {
        account_id,
        street: "12",
        city: "beverly hills",
        postal_code: "90210",
        country: "US",
    })
    .await?;
    create!(Address {
        account_id,
        contact_id: c.id,
        place_id: place.id,
        name: "Home"
    })
    .await?;
    let company = create!(Company {
        account_id,
        name: "Acme"
    })
    .await?;
    create!(Occupation {
        account_id,
        contact_id: c.id,
        company_id: company.id,
        title: "CEO"
    })
    .await?;
    let email = create!(ContactFieldType {
        account_id,
        name: "Email",
        r#type: ContactFieldType::EMAIL,
    })
    .await?;
    let phone = create!(ContactFieldType {
        account_id,
        name: "Phone",
        r#type: ContactFieldType::PHONE,
    })
    .await?;

    // ContactField's $touches: saving a field sets the contact's updated_at.
    app.freeze_second();
    app.travel(1.hour());
    create!(ContactField {
        account_id,
        contact_id: c.id,
        contact_field_type_id: email.id,
        data: "a@b.c"
    })
    .await?;
    create!(ContactField {
        account_id,
        contact_id: c.id,
        contact_field_type_id: phone.id,
        data: "123"
    })
    .await?;
    let touched = Contact::find_or_fail(c.id).await?;
    assert_eq!(touched.updated_at, Some(laravel::now().timestamp()));
    assert_ne!(touched.updated_at, c.updated_at);

    let loaded = Contact::query()
        .scope(Contact::with_defaults)
        .with((
            Contact::tags,
            Contact::addresses,
            Contact::occupations,
            Contact::contact_fields,
        ))
        .filter(Contact::in_account(account_id) & Contact::not_trashed())
        .find_or_fail(c.id)
        .await?;
    assert_eq!(
        loaded.gender.as_ref().map(|g| g.name.as_str()),
        Some("Woman")
    );
    assert_eq!(loaded.tags.len(), 1);
    assert_eq!(loaded.tags[0].join.account_id, account_id);
    assert_eq!(loaded.addresses.len(), 1);
    assert_eq!(loaded.occupations[0].title, "CEO");
    assert_eq!(loaded.contact_fields.len(), 2);

    let address = Address::query()
        .filter(Address::in_account(account_id))
        .with((Address::contact, Address::place))
        .first()
        .await?;
    let address = address.expect("an address");
    assert_eq!(address.contact.id, c.id);
    assert_eq!(address.place.as_ref().map(|p| p.id), Some(place.id));

    let occupation = Occupation::query()
        .filter(Occupation::in_account(account_id))
        .with((Occupation::contact, Occupation::company))
        .first()
        .await?
        .expect("an occupation");
    assert_eq!(occupation.company.name, "Acme");
    assert_eq!(occupation.contact.id, c.id);
    assert!(
        Company::query()
            .has(Company::occupations)
            .filter(Company::id.eq(company.id))
            .exists()
            .await?
    );
    assert!(
        Gender::query()
            .has(Gender::contacts)
            .filter(Gender::id.eq(gender.id))
            .exists()
            .await?
    );
    assert!(
        Tag::query()
            .has(Tag::contacts)
            .filter(Tag::id.eq(tag.id))
            .exists()
            .await?
    );

    let emails = ContactField::query()
        .filter(ContactField::in_account(account_id) & ContactField::email())
        .get()
        .await?;
    assert_eq!(
        emails.iter().map(|f| f.data.as_str()).collect::<Vec<_>>(),
        ["a@b.c"]
    );

    let counts = Tag::contacts_count(account_id, "en").await?;
    assert_eq!(counts.len(), 1);
    assert_eq!((counts[0].id, counts[0].contact_count), (tag.id, 1));

    assert_eq!(
        Contact::query()
            .filter(Contact::without_tags() & Contact::in_account(account_id))
            .count()
            .await?,
        0
    );
    let all = Contact::with_all_tags(&[tag.id]).expect("a tag");
    assert_eq!(Contact::query().filter(all).count().await?, 1);

    // PlaceTest.
    let country = "en";
    assert_eq!(
        place.address_as_string(country).as_deref(),
        Some("12 beverly hills 90210 United States")
    );
    assert_eq!(
        place.country_name(country).as_deref(),
        Some("United States")
    );
    assert_eq!(
        place.google_map_address(country),
        "https://www.google.com/maps/place/12+beverly+hills+90210+United+States"
    );
    let mut place = place;
    place.latitude = Some(24.197611);
    place.longitude = Some(120.780512);
    assert_eq!(
        place.google_maps_address_with_latitude(),
        "http://maps.google.com/maps?q=24.197611,120.780512"
    );

    delete_account(account_id).await
}

#[laravel::test(app = app)]
async fn route_binding_skips_trashed_contacts(app: Application) -> laravel::Result<()> {
    let account_id = account().await?;
    let peter = contact(account_id, "Peter").await?;
    let mut gone = contact(account_id, "Gone").await?;
    gone.soft_delete().await?;
    act_as_account(&app, account_id);

    let hasher = IdHasher::new(SALT, 18);
    app.get(format!("/people/{}", hasher.encode_id(peter.id as u64)))
        .await
        .assert_ok()
        .assert_see("Peter");
    app.get(format!("/people/{}", hasher.encode_id(gone.id as u64)))
        .await
        .assert_not_found();
    assert_eq!(peter.hash_id(), hasher.encode_id(peter.id as u64));

    delete_account(account_id).await
}

#[laravel::test(app = app)]
async fn prune_deletes_contacts_trashed_a_week_ago(app: Application) -> laravel::Result<()> {
    let disk = storage::fake("local")?;
    let account_id = account().await?;
    let mut old = create!(Contact {
        account_id,
        first_name: "Old",
        has_avatar: true,
        avatar_file_name: "avatars/abc.jpg",
        default_avatar_color: "#fdb660",
    })
    .await?;
    let mut recent = contact(account_id, "Recent").await?;
    let kept = contact(account_id, "Kept").await?;
    for path in [
        "avatars/abc.jpg",
        "avatars/abc_110.jpg",
        "avatars/abc_174.jpg",
    ] {
        disk.put(path, "x").await?;
    }

    old.soft_delete().await?;
    app.travel(6.days());
    recent.soft_delete().await?;
    app.travel(1.day());

    let prunable = Contact::prunable()
        .filter(Contact::in_account(account_id))
        .count()
        .await?;
    assert_eq!(prunable, 1);
    assert!(prune::<Contact>().await? >= 1);

    let left = Contact::query()
        .filter(Contact::in_account(account_id))
        .order_by(Contact::id.asc())
        .get()
        .await?;
    assert_eq!(
        left.iter().map(|c| c.id).collect::<Vec<_>>(),
        [recent.id, kept.id]
    );
    for path in [
        "avatars/abc.jpg",
        "avatars/abc_110.jpg",
        "avatars/abc_174.jpg",
    ] {
        disk.assert_missing(path).await;
    }

    delete_account(account_id).await
}
