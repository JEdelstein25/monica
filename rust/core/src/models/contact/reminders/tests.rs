//! `tests/Unit/Models/ReminderRuleTest.php`, `ReminderOutboxTest.php` and
//! `ReminderTest.php:19-80`, against `monica_test`. The scheduling tests of `ReminderTest.php`
//! belong to the reminders section.

use laravel::db::{self, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil;

use crate::binding::{Bind, RouteBinding, testing::act_as_account};
use crate::db::{HasUuid, SoftDeletes};
use crate::hashing::IdHasher;
use crate::models::tests::{account, contact, delete_account};
use crate::models::{
    Account, Contact, Relationship, RelationshipType, RelationshipTypeGroup, Reminder,
    ReminderOutbox, ReminderRule, SpecialDate,
};
use crate::scoping::AccountScoped;

async fn show_reminder(Bind(reminder): Bind<Reminder>) -> String {
    reminder.title.clone().unwrap_or_default()
}

const SALT: &str = "reminders test salt";

/// `models::tests`' app, with a route that binds a reminder.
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
        .with_envs([("HASH_SALT", SALT), ("HASH_LENGTH", "18")])
        .with_config(|config, env| {
            config.discover("monica_core", env);
            crate::db::configure_testing(config, env);
        })
        .with_services(|app| {
            app.routing().web(|route| {
                route.get("/people/{contact}/reminders/{reminder}", show_reminder);
            });
        })
        .create()
}

async fn user(account_id: i64) -> laravel::Result<i64> {
    db::table("users")
        .insert_get_id(
            values! {
                first_name: "Peter",
                last_name: "Gregory",
                email: format!("reminders-{account_id}@example.com"),
                password: "secret",
                account_id: account_id,
            },
            "id",
        )
        .await
}

async fn reminder(account_id: i64, contact_id: i64) -> laravel::Result<Reminder> {
    create!(Reminder {
        account_id,
        contact_id,
        initial_date: civil::date(2017, 1, 1),
        title: "Fake name",
        description: "Fake description",
        frequency_type: "year",
        frequency_number: 1,
    })
    .await
}

#[laravel::test(app = app)]
async fn reminders_have_php_s_attributes_and_relations() -> laravel::Result<()> {
    let account_id = account().await?;
    let user_id = user(account_id).await?;
    let c = contact(account_id, "Peter").await?;
    let mut r = reminder(account_id, c.id).await?;

    // it_gets_the_title_attribute, it_gets_the_description_attribute, and the casts.
    let r2 = Reminder::find_or_fail(r.id).await?;
    assert_eq!(r2.title.as_deref(), Some("Fake name"));
    assert_eq!(r2.description.as_deref(), Some("Fake description"));
    assert_eq!(r2.initial_date, civil::date(2017, 1, 1));
    assert!(r2.delible);
    assert!(!r2.inactive);

    // it_has_many_reminder_outbox.
    for days in [7, 30, 0] {
        create!(ReminderOutbox {
            account_id,
            reminder_id: r.id,
            user_id,
            planned_date: civil::date(2017, 1, 1),
            notification_number_days_before: days,
        })
        .await?;
    }
    assert_eq!(r.reminder_outboxes().count().await?, 3);

    // it_belongs_to_an_account, it_belongs_to_a_contact, and Contact::reminders.
    let loaded = Reminder::query()
        .with((
            Reminder::account,
            Reminder::contact,
            Reminder::reminder_outboxes,
        ))
        .filter(Reminder::in_account(account_id))
        .find_or_fail(r.id)
        .await?;
    assert_eq!(loaded.account.id, account_id);
    assert_eq!(loaded.contact.id, c.id);
    assert_eq!(loaded.reminder_outboxes.len(), 3);
    let c = Contact::query()
        .with(Contact::reminders)
        .find_or_fail(c.id)
        .await?;
    assert_eq!(c.reminders.len(), 1);
    assert!(!r.is_birthday_reminder(&c));

    // scopeActive.
    create!(Reminder {
        account_id,
        contact_id: c.id,
        initial_date: civil::date(2017, 1, 1),
        frequency_type: "one_time",
        inactive: true,
    })
    .await?;
    let active = Reminder::query()
        .filter(Reminder::in_account(account_id) & Reminder::active())
        .get()
        .await?;
    assert_eq!(active.iter().map(|r| r.id).collect::<Vec<_>>(), [r.id]);

    // HasUuid.
    assert_eq!(r.uuid, None);
    let uuid = r.ensure_uuid().await?;
    assert_eq!(uuid.len(), 36);
    assert_eq!(Reminder::find_or_fail(r.id).await?.uuid, Some(uuid));

    // ReminderOutboxTest, and the outbox's defaults.
    let outbox = ReminderOutbox::query()
        .with((
            ReminderOutbox::account,
            ReminderOutbox::reminder,
            ReminderOutbox::user,
        ))
        .filter(ReminderOutbox::in_account(account_id))
        .first()
        .await?
        .expect("an outbox row");
    assert_eq!(outbox.account.id, account_id);
    assert_eq!(outbox.reminder.id, r.id);
    assert_eq!(outbox.user.id, user_id);
    assert_eq!(outbox.nature, "reminder");
    assert_eq!(outbox.planned_date, civil::date(2017, 1, 1));

    // Account's reminders, reminderOutboxes and reminderRules.
    create!(ReminderRule {
        account_id,
        number_of_days_before: 7,
    })
    .await?;
    let account = Account::query()
        .with((
            Account::reminders,
            Account::reminder_outboxes,
            Account::reminder_rules,
        ))
        .find_or_fail(account_id)
        .await?;
    assert_eq!(account.reminders.len(), 2);
    assert_eq!(account.reminder_outboxes.len(), 3);
    assert_eq!(account.reminder_rules.len(), 1);

    delete_account(account_id).await
}

#[laravel::test(app = app)]
async fn a_birthday_reminder_is_the_contact_s() -> laravel::Result<()> {
    let account_id = account().await?;
    let mut c = contact(account_id, "Peter").await?;
    let r = reminder(account_id, c.id).await?;
    c.birthday_reminder_id = Some(r.id);
    assert!(r.is_birthday_reminder(&c));

    let other = contact(account_id, "Other").await?;
    assert!(!r.is_birthday_reminder(&Contact {
        birthday_reminder_id: Some(r.id),
        ..other
    }));

    delete_account(account_id).await
}

#[laravel::test(app = app)]
async fn reminder_rules_cast_their_columns() -> laravel::Result<()> {
    let account_id = account().await?;

    // ReminderRuleTest: it_belongs_to_an_account and it_gets_number_of_days_before_attribute.
    let rule = create!(ReminderRule {
        account_id,
        number_of_days_before: 14,
    })
    .await?;
    let rule = ReminderRule::query()
        .with(ReminderRule::account)
        .filter(ReminderRule::in_account(account_id))
        .find_or_fail(rule.id)
        .await?;
    assert_eq!(rule.account.id, account_id);
    assert_eq!(rule.number_of_days_before, 14);
    assert!(rule.active);

    delete_account(account_id).await
}

#[laravel::test(app = app)]
async fn reminders_bind_by_hash_within_their_contact(app: Application) -> laravel::Result<()> {
    let account_id = account().await?;
    let c = contact(account_id, "Peter").await?;
    let other = contact(account_id, "Other").await?;
    let r = reminder(account_id, c.id).await?;
    act_as_account(&app, account_id);

    let hasher = IdHasher::new(SALT, 18);
    let (contact_hash, other_hash) = (
        hasher.encode_id(c.id as u64),
        hasher.encode_id(other.id as u64),
    );
    let reminder_hash = r.hash_id();
    assert_eq!(reminder_hash, hasher.encode_id(r.id as u64));
    app.get(format!("/people/{contact_hash}/reminders/{reminder_hash}"))
        .await
        .assert_ok()
        .assert_see("Fake name");
    app.get(format!("/people/{other_hash}/reminders/{reminder_hash}"))
        .await
        .assert_not_found();

    delete_account(account_id).await
}

/// Give `contact` a birthday special date and a birthday reminder, as PHP's test does.
async fn with_birthday(account_id: i64, contact: &Contact) -> laravel::Result<Reminder> {
    let special_date = SpecialDate::create_from_date(account_id, contact.id, 1990, 5, 1).await?;
    let r = reminder(account_id, contact.id).await?;
    db::table("contacts")
        .filter(Contact::id.eq(contact.id))
        .update(values! {
            birthday_special_date_id: special_date.id,
            birthday_reminder_id: r.id,
        })
        .await?;
    Ok(r)
}

#[laravel::test(app = app)]
async fn birthday_reminders_about_related_contacts() -> laravel::Result<()> {
    // ContactTest: it_gets_the_birthday_reminders_about_related_contacts, plus related contacts
    // that are skipped.
    let account_id = account().await?;
    let group = create!(RelationshipTypeGroup {
        account_id,
        name: "family",
    })
    .await?;
    let kind = create!(RelationshipType {
        account_id,
        relationship_type_group_id: group.id,
        name: "brother",
        name_reverse_relationship: "brother",
    })
    .await?;
    let a = contact(account_id, "A").await?;
    let relate = async |of: &Contact| {
        create!(Relationship {
            account_id,
            relationship_type_id: kind.id,
            contact_is: a.id,
            of_contact: of.id,
        })
        .await
    };

    with_birthday(account_id, &a).await?;
    let c = contact(account_id, "C").await?;
    let c_reminder = with_birthday(account_id, &c).await?;
    let b = contact(account_id, "B").await?;
    let b_reminder = with_birthday(account_id, &b).await?;
    // A related contact with a reminder but no birthday special date.
    let no_date = contact(account_id, "NoDate").await?;
    let r = reminder(account_id, no_date.id).await?;
    db::table("contacts")
        .filter(Contact::id.eq(no_date.id))
        .update(values! { birthday_reminder_id: r.id })
        .await?;
    // A trashed related contact, and an unrelated one, both with birthdays.
    let mut trashed = contact(account_id, "Trashed").await?;
    with_birthday(account_id, &trashed).await?;
    let unrelated = contact(account_id, "Unrelated").await?;
    with_birthday(account_id, &unrelated).await?;

    relate(&c).await?;
    relate(&no_date).await?;
    relate(&trashed).await?;
    relate(&b).await?;
    trashed.soft_delete().await?;

    let reminders = a.birthday_reminders_about_related_contacts().await?;
    assert_eq!(
        reminders.iter().map(|r| r.id).collect::<Vec<_>>(),
        [c_reminder.id, b_reminder.id]
    );

    delete_account(account_id).await
}
