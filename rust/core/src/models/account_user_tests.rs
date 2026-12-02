//! Ports of `tests/Unit/Models` (AccountTest, AuditLogTest, EmotionTest, SpecialDateTest,
//! TermTest, UserTest) for the models this module has, against the dev MySQL's `monica_test`
//! (loaded from `scripts/legacy/reference.sql`). Each test creates its own account and deletes
//! it, which cascades to the rows it owns.
//!
//! The `populate*` test compares a new account's default rows with `fixtures/populate.json`,
//! which `fixtures/generate.php` writes from what PHP gives a new account. It runs on
//! `monica_test`, and also on a database [`schema::load`](crate::schema::load) builds, when the
//! test user may create the `monica_core_models` database.

use laravel::db::{self, col};
use laravel::model::{create, joined, update};
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use laravel::time::{Timestamp, ToSpan};
use serde_json::{Value, json};

use super::instance::changelog;
use super::{
    Account, AuditLog, Contact, Emotion, Gender, Module, NAMES_ORDER, Place, PrimaryEmotion,
    RecoveryCode, SecondaryEmotion, SpecialDate, Term, TermUser, User,
};

const SCHEMA_DATABASE: &str = "monica_core_models";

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
    builder
        .with_env(
            "APP_KEY",
            "base64:BwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwcHBwc=",
        )
        .with_env("BCRYPT_ROUNDS", "4")
        .with_config(|config, env| {
            crate::db::configure_testing(config, env);
            let var = |key: &str, default: &str| {
                env.get::<String>(key).unwrap_or_else(|| default.to_owned())
            };
            let url = format!(
                "mysql://{}:{}@{}:{}/{SCHEMA_DATABASE}",
                var("DB_TEST_USERNAME", "monica"),
                var("DB_TEST_PASSWORD", "monica"),
                var("DB_TEST_HOST", "127.0.0.1"),
                var("DB_TEST_PORT", "3306"),
            );
            config
                .section_mut::<laravel::config::database::Database>()
                .add_connection(
                    "models_schema",
                    laravel::config::database::ConnectionConfig::new(url)
                        .initialize("SET SESSION sql_mode='NO_ENGINE_SUBSTITUTION'")
                        .time_precision(0),
                );
        })
        .create()
}

async fn new_account() -> laravel::Result<Account> {
    create!(Account {
        api_key: "core models test"
    })
    .await
}

async fn new_user(account: &Account, email: &str) -> laravel::Result<User> {
    // Emails are unique, so remove one an earlier failed run left behind.
    db::table("users")
        .filter(col("email").eq(email))
        .delete()
        .await?;
    create!(User {
        account_id: account.id,
        first_name: "John",
        last_name: "Doe",
        email: email,
        password: "password",
    })
    .await
}

async fn new_contact(account: &Account) -> laravel::Result<i64> {
    let id = db::table("contacts")
        .insert_get_id(
            db::values! { account_id: account.id, first_name: "Jane", default_avatar_color: "#fff" },
            "id",
        )
        .await?;
    Ok(id)
}

// ---------------------------------------------------------------------------------------------
// AccountTest
// ---------------------------------------------------------------------------------------------

#[laravel::test(app = app)]
async fn an_account_has_many_users_modules_special_dates_and_audit_logs() -> laravel::Result<()> {
    let account = new_account().await?;
    let user = new_user(&account, "core-models-has-many@example.com").await?;
    create!(Module {
        account_id: account.id,
        key: "notes",
        translation_key: "app.notes",
    })
    .await?;
    create!(AuditLog {
        account_id: account.id,
        author_id: user.id,
        author_name: "John",
        action: "contact_created",
        objects: "{}",
        audited_at: laravel::now().timestamp(),
    })
    .await?;
    let contact = new_contact(&account).await?;
    SpecialDate::create_from_date(account.id, contact, 2001, 5, 21).await?;

    account.populate_default_genders_table(trans("en")).await?;
    assert!(account.users().exists().await?);
    assert_eq!(account.genders().count().await?, 3);
    assert!(account.all_contacts().exists().await?);
    let loaded = Contact::query()
        .scope(Contact::with_defaults)
        .find_or_fail(contact)
        .await?;
    assert_eq!(loaded.account.id, account.id);
    assert!(account.modules().exists().await?);
    assert!(account.audit_logs().exists().await?);
    assert!(account.special_dates().exists().await?);

    account.delete().await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn an_account_is_subscribed_with_free_access_or_a_recurring_plan() -> laravel::Result<()> {
    let mut account = new_account().await?;
    assert!(!account.is_subscribed().await?);
    assert!(!account.has_invoices().await?);
    assert_eq!(account.subscribed_plan_id().await?, "");
    assert_eq!(account.subscribed_plan_name().await?, None);

    update!(account {
        has_access_to_paid_version_for_free: true
    })
    .await?;
    assert!(account.is_subscribed().await?);
    update!(account {
        has_access_to_paid_version_for_free: false
    })
    .await?;

    // A cancelled plan and one on trial don't count, but are invoices.
    let subscription = |name: &str, price: &str| {
        db::values! {
            account_id: account.id,
            name: name.to_owned(),
            stripe_id: "sub_C0R444pbxddhW7",
            stripe_status: "active",
            stripe_price: price.to_owned(),
        }
    };
    let cancelled = db::table("subscriptions")
        .insert_get_id(subscription("cancelled", "chandler_old"), "id")
        .await?;
    db::table("subscriptions")
        .filter(col("id").eq(cancelled))
        .update(db::values! { ends_at: laravel::now().timestamp() })
        .await?;
    let trial = db::table("subscriptions")
        .insert_get_id(subscription("trial", "chandler_trial"), "id")
        .await?;
    db::table("subscriptions")
        .filter(col("id").eq(trial))
        .update(db::values! { trial_ends_at: laravel::now().plus(1.day()).timestamp() })
        .await?;
    assert!(account.has_invoices().await?);
    assert!(!account.is_subscribed().await?);

    db::table("subscriptions")
        .insert(subscription("fakePlan", "chandler_5"))
        .await?;
    assert!(account.is_subscribed().await?);
    assert_eq!(account.subscribed_plan_id().await?, "chandler_5");
    assert_eq!(
        account.subscribed_plan_name().await?.as_deref(),
        Some("fakePlan")
    );

    // `subscriptions.account_id` has no foreign key, so nothing cascades.
    db::table("subscriptions")
        .filter(col("account_id").eq(account.id))
        .delete()
        .await?;
    account.delete().await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn it_gets_the_first_user_locale_and_the_reminder_time() -> laravel::Result<()> {
    let account = new_account().await?;
    assert_eq!(account.first_locale().await?, None);
    assert_eq!(account.default_time_reminder_is_sent, "12:00");

    let mut first = new_user(&account, "core-models-locale-1@example.com").await?;
    update!(first { locale: "fr" }).await?;
    let mut second = new_user(&account, "core-models-locale-2@example.com").await?;
    update!(second { locale: "en" }).await?;
    assert_eq!(account.first_locale().await?.as_deref(), Some("fr"));

    let other = create!(Account {
        api_key: "core models test",
        default_time_reminder_is_sent: "14:00",
    })
    .await?;
    assert_eq!(other.default_time_reminder_is_sent, "14:00");

    account.delete().await?;
    other.delete().await?;
    Ok(())
}

/// `rust/lang/<locale>.json`'s line for `group.item`, as `trans` reads it.
fn trans(locale: &str) -> impl Fn(&str) -> String {
    let lines: Value = serde_json::from_str(match locale {
        "fr" => include_str!("../../../lang/fr.json"),
        _ => include_str!("../../../lang/en.json"),
    })
    .expect("rust/lang is JSON");
    move |key| {
        let (group, item) = key.split_once('.').expect("a group key");
        lines[group][item]
            .as_str()
            .expect("the line exists")
            .to_owned()
    }
}

/// The JSON object of `columns` for each of the account's rows of `table`, in id order, as
/// `fixtures/generate.php` writes them.
async fn rows(table: &str, account_id: i64, columns: &str) -> laravel::Result<Vec<Value>> {
    let sql = format!(
        "SELECT CAST(JSON_OBJECT({columns}, 'has_timestamps', \
         JSON_EXTRACT(IF(t.created_at IS NOT NULL AND t.updated_at IS NOT NULL, 'true', 'false'), '$')) AS CHAR) \
         FROM {table} t WHERE t.account_id = {account_id} ORDER BY t.id"
    );
    db::default_connection()?
        .query(db::sqlx::AssertSqlSafe(sql))
        .select()
        .await?
        .iter()
        .map(|row| {
            let json: String = row.try_get(0)?;
            Ok(serde_json::from_str(&json)?)
        })
        .collect()
}

/// The rows the `populate*` functions gave the account, in `fixtures/populate.json`'s shape.
async fn populated(account_id: i64) -> laravel::Result<Value> {
    Ok(json!({
        "genders": rows("genders", account_id, "'uuid', uuid, 'name', name, 'type', type").await?,
        "reminder_rules": rows("reminder_rules", account_id, "'number_of_days_before', number_of_days_before, 'active', active").await?,
        "relationship_type_groups": rows("relationship_type_groups", account_id, "'name', name, 'delible', delible").await?,
        "relationship_types": rows("relationship_types", account_id,
            "'name', name, 'name_reverse_relationship', name_reverse_relationship, 'delible', delible, \
             'group', (SELECT g.name FROM relationship_type_groups g WHERE g.id = t.relationship_type_group_id)").await?,
        "activity_type_categories": rows("activity_type_categories", account_id,
            "'uuid', uuid, 'name', name, 'translation_key', translation_key").await?,
        "activity_types": rows("activity_types", account_id,
            "'uuid', uuid, 'name', name, 'translation_key', translation_key, 'location_type', location_type, \
             'category', (SELECT c.translation_key FROM activity_type_categories c WHERE c.id = t.activity_type_category_id)").await?,
    }))
}

async fn populate(account: &Account, locale: &str) -> laravel::Result<()> {
    account
        .populate_default_genders_table(trans(locale))
        .await?;
    account.populate_default_reminder_rules_table().await?;
    account
        .populate_relationship_type_groups_table(false)
        .await?;
    account.populate_relationship_types_table(false).await?;
    account.populate_activity_type_table().await
}

/// A new account gets the rows PHP gives one, on `monica_test` and on a `schema::load`
/// database. Then the `migrated` flags of PHP's AccountTest. One test, because it changes the
/// `default_*` tables the comparison reads.
#[laravel::test(app = app)]
async fn new_accounts_get_the_same_default_rows_as_in_php() -> laravel::Result<()> {
    let expected: Value = serde_json::from_str(include_str!("fixtures/populate.json"))?;

    let mut connections = vec![None];
    let created = async {
        db::default_connection()?
            .query(db::sqlx::AssertSqlSafe(format!(
                "DROP DATABASE IF EXISTS {SCHEMA_DATABASE}"
            )))
            .statement()
            .await?;
        db::default_connection()?
            .query(db::sqlx::AssertSqlSafe(format!(
                "CREATE DATABASE {SCHEMA_DATABASE} CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci"
            )))
            .statement()
            .await
    }
    .await;
    match created {
        Ok(_) => {
            let connection = db::connection("models_schema")?;
            crate::schema::load(&connection, &crate::schema::Seed::current("")).await?;
            connections.push(Some("models_schema"));
        }
        // CI's test user may only use its own databases.
        Err(error) => eprintln!("skipping the schema::load database: {error}"),
    }

    for connection in connections {
        let check = async {
            for locale in ["en", "fr"] {
                let account = new_account().await?;
                populate(&account, locale).await?;
                let actual = populated(account.id).await?;
                account.delete().await?;
                assert_eq!(actual, expected[locale], "{locale} on {connection:?}");
            }
            Ok::<_, laravel::Error>(())
        };
        match connection {
            Some(name) => db::using_connection(name, check).await?,
            None => check.await?,
        }
    }
    db::default_connection()?
        .query(db::sqlx::AssertSqlSafe(format!(
            "DROP DATABASE IF EXISTS {SCHEMA_DATABASE}"
        )))
        .statement()
        .await
        .ok();

    // it_populates_default_relationship_type_groups_table_if_tables_havent_been_migrated_yet and
    // the three tests after it.
    let group = "core_models_friend_and_family";
    let account = new_account().await?;
    let group_id = db::table("default_relationship_type_groups")
        .insert_get_id(db::values! { name: group, migrated: 1 }, "id")
        .await?;
    db::table("default_relationship_types")
        .insert(db::values! {
            name: "core_models_fuckfriend",
            name_reverse_relationship: "core_models_fuckfriend",
            relationship_type_group_id: group_id,
            migrated: 1,
        })
        .await?;
    let names = |table: &'static str| {
        db::table(table)
            .filter(col("account_id").eq(account.id))
            .pluck::<String>("name")
    };

    account
        .populate_relationship_type_groups_table(true)
        .await?;
    assert!(
        !names("relationship_type_groups")
            .await?
            .contains(&group.to_owned())
    );
    account.populate_relationship_types_table(true).await?;
    assert!(
        !names("relationship_types")
            .await?
            .contains(&"core_models_fuckfriend".to_owned())
    );

    account
        .populate_relationship_type_groups_table(false)
        .await?;
    assert!(
        names("relationship_type_groups")
            .await?
            .contains(&group.to_owned())
    );
    account.populate_relationship_types_table(false).await?;
    assert!(
        names("relationship_types")
            .await?
            .contains(&"core_models_fuckfriend".to_owned())
    );

    db::table("default_relationship_types")
        .filter(col("relationship_type_group_id").eq(group_id))
        .delete()
        .await?;
    db::table("default_relationship_type_groups")
        .filter(col("id").eq(group_id))
        .delete()
        .await?;
    account.delete().await?;
    Ok(())
}

/// GenderTest's and PlaceTest's tests that need Account, which #60 left out.
#[laravel::test(app = app)]
async fn genders_and_places_belong_to_an_account() -> laravel::Result<()> {
    let mut account = new_account().await?;
    let gender = create!(Gender {
        account_id: account.id,
        name: "Woman",
    })
    .await?;
    let place = create!(Place {
        account_id: account.id,
        city: "beverly hills",
    })
    .await?;

    assert_eq!(gender.account().first_or_fail().await?.id, account.id);
    assert_eq!(place.account().first_or_fail().await?.id, account.id);

    // it_gets_the_default_gender
    assert!(!gender.is_default().await?);
    update!(account {
        default_gender_id: gender.id
    })
    .await?;
    assert!(gender.is_default().await?);
    let loaded = Gender::query()
        .with(Gender::account)
        .find_or_fail(gender.id)
        .await?;
    assert!(loaded.is_default().await?);

    account.delete().await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// AuditLogTest
// ---------------------------------------------------------------------------------------------

#[laravel::test(app = app)]
async fn an_audit_log_belongs_to_an_account_and_an_author() -> laravel::Result<()> {
    let account = new_account().await?;
    let user = new_user(&account, "core-models-audit@example.com").await?;
    let contact = new_contact(&account).await?;
    let log = create!(AuditLog {
        account_id: account.id,
        author_id: user.id,
        about_contact_id: contact,
        author_name: "John",
        action: "contact_created",
        objects: r#"{"user":1}"#,
        audited_at: laravel::now().timestamp(),
    })
    .await?;

    let log = AuditLog::query()
        .with((AuditLog::account, AuditLog::author, AuditLog::contact))
        .find_or_fail(log.id)
        .await?;
    assert_eq!(log.account.id, account.id);
    assert_eq!(log.author.as_ref().map(|author| author.id), Some(user.id));
    assert_eq!(
        log.contact.as_ref().map(|contact| contact.id),
        Some(contact)
    );
    assert_eq!(log.object()?["user"], 1);
    assert!(!log.should_appear_on_dashboard);

    account.delete().await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// EmotionTest, on the emotions the migrations seed
// ---------------------------------------------------------------------------------------------

#[laravel::test(app = app)]
async fn emotions_belong_to_their_primary_and_secondary_emotions() -> laravel::Result<()> {
    let emotion = Emotion::query()
        .with((Emotion::primary, Emotion::secondary))
        .filter(Emotion::name.eq("adoration"))
        .first_or_fail()
        .await?;
    assert_eq!(emotion.primary.name, "love");
    assert_eq!(emotion.secondary.name, "affection");

    let secondary = SecondaryEmotion::query()
        .with((SecondaryEmotion::primary, SecondaryEmotion::emotions))
        .find_or_fail(emotion.emotion_secondary_id)
        .await?;
    assert_eq!(secondary.primary.id, emotion.emotion_primary_id);
    assert!(
        secondary
            .emotions
            .iter()
            .any(|other| other.id == emotion.id)
    );

    let primary = PrimaryEmotion::find_or_fail(emotion.emotion_primary_id).await?;
    assert!(primary.secondaries().exists().await?);
    assert!(primary.emotions().exists().await?);
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// SpecialDateTest
// ---------------------------------------------------------------------------------------------

#[laravel::test(app = app)]
async fn special_dates_from_dates_and_ages(app: Application) -> laravel::Result<()> {
    let account = new_account().await?;
    let contact = new_contact(&account).await?;

    app.travel_to("2020-02-17T17:00:00Z".parse::<Timestamp>()?);

    let exact = SpecialDate::create_from_date(account.id, contact, 2019, 10, 10).await?;
    assert_eq!(exact.date, date(2019, 10, 10));
    assert!(!exact.is_year_unknown);
    assert_eq!(exact.account_id, account.id);
    assert_eq!(exact.contact_id, contact);
    let loaded = SpecialDate::query()
        .with((SpecialDate::account, SpecialDate::contact))
        .find_or_fail(exact.id)
        .await?;
    assert_eq!(loaded.account.id, account.id);
    assert_eq!(loaded.contact.id, contact);

    let approximate = SpecialDate::create_from_date(account.id, contact, 0, 10, 10).await?;
    assert_eq!(approximate.date, date(2020, 10, 10));
    assert!(approximate.is_year_unknown);
    assert_eq!(approximate.age(), None);

    let from_age = SpecialDate::create_from_age(account.id, contact, 100, None).await?;
    assert!(from_age.is_age_based);
    assert_eq!(from_age.date, date(1920, 1, 1));

    // get_age_returns_age
    let five = SpecialDate::create_from_date(account.id, contact, 2015, 2, 17).await?;
    assert_eq!(five.age(), Some(5));
    let not_yet = SpecialDate::create_from_date(account.id, contact, 2015, 2, 18).await?;
    assert_eq!(not_yet.age(), Some(4));

    let mut may = SpecialDate::create_from_date(account.id, contact, 2001, 5, 21).await?;
    assert_eq!(may.to_short_string("en"), "May 21, 2001");
    update!(may {
        is_year_unknown: true
    })
    .await?;
    assert_eq!(may.to_short_string("en"), "May 21");

    // PHP's `$touches = ['contact']`.
    app.travel(1.hour());
    update!(may {
        is_year_unknown: false
    })
    .await?;
    let touched = db::table("contacts")
        .filter(col("id").eq(contact))
        .value::<Timestamp>("updated_at")
        .await?;
    assert_eq!(touched, Some(laravel::now().timestamp()));

    account.delete().await?;
    Ok(())
}

// ---------------------------------------------------------------------------------------------
// TermTest and UserTest
// ---------------------------------------------------------------------------------------------

/// TermTest's belongs-to-many, UserTest's, and `policy_compliant`, in one test because the
/// latest term is shared.
#[laravel::test(app = app)]
async fn terms_and_users_belong_to_many_each_other(app: Application) -> laravel::Result<()> {
    let account = new_account().await?;
    let user = new_user(&account, "core-models-terms@example.com").await?;
    app.travel(1.hour());
    let term = create!(Term {
        term_version: "core-models",
        term_content: "",
        privacy_version: "core-models",
        privacy_content: "",
    })
    .await?;
    assert!(!user.policy_compliant().await?);

    user.terms()
        .attach((
            &term,
            joined!(TermUser {
                account_id: account.id,
                ip_address: "127.0.0.1"
            }),
        ))
        .await?;
    assert!(term.users().query().exists().await?);
    let user = User::query()
        .with(User::terms)
        .find_or_fail(user.id)
        .await?;
    assert_eq!(user.terms.len(), 1);
    assert_eq!(user.terms[0].join.ip_address.as_deref(), Some("127.0.0.1"));
    assert!(user.policy_compliant().await?);

    term.delete().await?;
    account.delete().await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn a_user_belongs_to_an_account_and_hides_its_secrets() -> laravel::Result<()> {
    let account = new_account().await?;
    let mut user = new_user(&account, "core-models-user@example.com").await?;

    let contact = new_contact(&account).await?;
    update!(user {
        me_contact_id: contact
    })
    .await?;
    let loaded = User::query()
        .scope(User::with_defaults)
        .with(User::me)
        .find_or_fail(user.id)
        .await?;
    assert_eq!(loaded.account.id, account.id);
    assert_eq!(loaded.me.as_ref().map(|me| me.id), Some(contact));
    assert_eq!(loaded.locale, "en");
    assert_eq!(loaded.preferred_locale(), "en");
    assert_eq!(loaded.name_order, "firstname_lastname_nickname");

    user.set_google2fa_secret(Some("pass1234")).await?;
    let json = serde_json::to_value(&user)?;
    for hidden in ["password", "remember_token", "google2fa_secret"] {
        assert!(json.get(hidden).is_none(), "{hidden} is hidden");
    }
    let reloaded = User::find_or_fail(user.id).await?;
    assert_ne!(reloaded.google2fa_secret.as_deref(), Some("pass1234"));
    assert_eq!(
        reloaded.google2fa_secret_value()?.as_deref(),
        Some("pass1234")
    );
    user.set_google2fa_secret(None).await?;
    assert_eq!(
        User::find_or_fail(user.id)
            .await?
            .google2fa_secret_value()?,
        None
    );

    account.delete().await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn a_user_s_name_layout_and_reminder_time(app: Application) -> laravel::Result<()> {
    let mut account = new_account().await?;
    let mut user = new_user(&account, "core-models-name@example.com").await?;

    user.name_order = "firstname_lastname".into();
    assert_eq!(user.name(), "John Doe");
    user.name_order = "lastname_firstname".into();
    assert_eq!(user.name(), "Doe John");
    assert!(NAMES_ORDER.contains(&"nickname_bracketed_firstname_lastname"));

    // PHP's `boolean` cast: the string "false" is true.
    for (value, layout) in [
        ("true", "container-fluid"),
        ("false", "container-fluid"),
        ("1", "container-fluid"),
        ("0", "container"),
        ("", "container"),
    ] {
        user.fluid_container = value.into();
        assert_eq!(user.fluid_layout(), layout, "{value:?}");
    }

    app.travel_to("2017-01-01T07:32:12Z".parse::<Timestamp>()?);
    update!(account {
        default_time_reminder_is_sent: "07:00"
    })
    .await?;
    assert!(user.is_the_right_time_to_be_reminded(Some(date(2017, 1, 1)), &account));
    assert!(!user.is_the_right_time_to_be_reminded(Some(date(2018, 2, 1)), &account));
    assert!(!user.is_the_right_time_to_be_reminded(None, &account));
    user.timezone = Some("Europe/Paris".into());
    assert!(!user.is_the_right_time_to_be_reminded(Some(date(2017, 1, 1)), &account));
    user.timezone = None;
    update!(account {
        default_time_reminder_is_sent: "08:00"
    })
    .await?;
    assert!(!user.is_the_right_time_to_be_reminded(Some(date(2017, 1, 1)), &account));

    account.delete().await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn recovery_codes_work_once() -> laravel::Result<()> {
    let account = new_account().await?;
    let user = new_user(&account, "core-models-recovery@example.com").await?;
    for code in ["abc-123", "def-456"] {
        create!(RecoveryCode {
            account_id: account.id,
            user_id: user.id,
            recovery: code
        })
        .await?;
    }

    assert!(!user.recovery_challenge("ABC-123").await?);
    assert!(user.recovery_challenge("abc-123").await?);
    assert!(!user.recovery_challenge("abc-123").await?);
    let unused = RecoveryCode::query()
        .filter(RecoveryCode::user_id.eq(user.id))
        .filter(RecoveryCode::is_unused())
        .pluck(RecoveryCode::recovery)
        .await?;
    assert_eq!(unused, ["def-456"]);

    account.delete().await?;
    Ok(())
}

#[test]
fn the_changelog_has_php_s_entries() {
    let all = changelog::entries(None);
    assert!(all.len() > 3);
    assert_eq!(all[0].date, "Jan 11, 2022");
    assert_eq!(all[0].title, "Preview feature: export data as json");
    assert_eq!(changelog::entries(Some(3)), &all[..3]);
    assert_eq!(changelog::entries(Some(0)).len(), all.len());
}
