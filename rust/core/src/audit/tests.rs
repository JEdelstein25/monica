//! A port of `tests/Unit/Helpers/AuditLogHelperTest.php`, plus checks of what each line shows,
//! against the dev MySQL's `monica_test`. Each test creates its own account and deletes it, which
//! cascades to its users, contacts and audit logs. Expected sentences come from
//! `resources/lang/en/logs.php`.

use laravel::db::{self, col};
use laravel::model::create;
use laravel::testing::prelude::*;
use serde_json::{Value, json};

use super::{AuditEntry, NewAuditLog, get_collection_of_audits, log_account_action};
use crate::db::SoftDeletes;
use crate::models::{Account, AuditLog, Contact, User};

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

/// PHP's `trans()` on the English lines: the key itself when the line is missing.
fn trans(key: &str, replace: &[(&str, &str)]) -> String {
    let lines: Value = serde_json::from_str(include_str!("../../../lang/en.json"))
        .expect("rust/lang/en.json is JSON");
    let (group, item) = key.split_once('.').expect("a group key");
    let mut line = lines[group][item].as_str().unwrap_or(key).to_owned();
    for (name, value) in replace {
        line = line.replace(&format!(":{name}"), value);
    }
    line
}

fn link(contact: &Contact) -> String {
    format!("/people/{}", contact.id)
}

async fn account_and_user(email: &str) -> laravel::Result<(Account, User)> {
    db::table("users")
        .filter(col("email").eq(email))
        .delete()
        .await?;
    let account = create!(Account {
        api_key: "audit test"
    })
    .await?;
    let user = create!(User {
        account_id: account.id,
        first_name: "John",
        last_name: "Doe",
        email: email,
        password: "password",
    })
    .await?;
    Ok((account, user))
}

fn entry(user: &User, about_contact_id: Option<i64>, action: &str, objects: Value) -> NewAuditLog {
    NewAuditLog {
        account_id: user.account_id,
        author_id: user.id,
        about_contact_id,
        author_name: "Stored Name".into(),
        audited_at: laravel::now().timestamp(),
        action: action.into(),
        should_appear_on_dashboard: true,
        objects,
    }
}

async fn logs_of(account: &Account) -> laravel::Result<Vec<AuditLog>> {
    AuditLog::query()
        .filter(AuditLog::account_id.eq(account.id))
        .order_by(AuditLog::id.asc())
        .get()
        .await
}

#[laravel::test(app = app)]
async fn it_prepares_a_collection_of_audit_logs_for_the_settings_page() -> laravel::Result<()> {
    let (account, user) = account_and_user("audit-helper-links@example.com").await?;
    let mut contact = create!(Contact {
        account_id: account.id,
        first_name: "roger",
        last_name: "moore",
        default_avatar_color: "#fdb660",
    })
    .await?;
    let objects = json!({ "contact_name": "stored roger", "contact_id": contact.id });
    for _ in 0..2 {
        log_account_action(entry(
            &user,
            Some(contact.id),
            "contact_created",
            objects.clone(),
        ))
        .await?;
    }

    let logs = logs_of(&account).await?;
    let collection = get_collection_of_audits(&logs, trans, "lastname_firstname", link).await?;

    assert_eq!(collection.len(), 2);
    // The contact still exists: its current name in the reader's name order, and a link.
    assert_eq!(
        collection[0],
        AuditEntry {
            author_name: "John Doe".into(),
            description: "Added moore roger as a contact.".into(),
            link: Some(format!("/people/{}", contact.id)),
            object: Some("moore roger".into()),
            audited_at: logs[0].audited_at,
        }
    );
    assert!(logs[0].should_appear_on_dashboard);
    assert_eq!(logs[0].about_contact_id, Some(contact.id));
    assert_eq!(logs[0].object()?, objects);

    // Once soft-deleted, the contact is gone for the logs page too.
    contact.soft_delete().await?;
    let collection = get_collection_of_audits(&logs, trans, "lastname_firstname", link).await?;
    assert_eq!(
        collection[0].description,
        "Added stored roger as a contact."
    );
    assert_eq!(collection[0].link, None);

    account.delete().await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn it_prepares_a_collection_of_audit_logs_without_links_for_the_settings_page()
-> laravel::Result<()> {
    let (account, user) = account_and_user("audit-helper-nolinks@example.com").await?;
    for _ in 0..2 {
        log_account_action(entry(
            &user,
            None,
            "account_created",
            json!({ "contact_name": "roger moore", "contact_id": 123_456_789 }),
        ))
        .await?;
    }

    let logs = logs_of(&account).await?;
    let collection = get_collection_of_audits(&logs, trans, "firstname_lastname", link).await?;

    assert_eq!(collection.len(), 2);
    // No such line in logs.php, so trans() gives the key back, as the PHP test expects.
    assert_eq!(
        collection[0].description,
        "logs.settings_log_account_created_with_name"
    );
    assert_eq!(collection[0].object.as_deref(), Some("roger moore"));
    assert_eq!(collection[0].link, None);

    account.delete().await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn logs_not_about_a_contact_use_name_and_keep_a_deleted_authors_name() -> laravel::Result<()>
{
    let (account, user) = account_and_user("audit-helper-company@example.com").await?;
    // A contact in another account must not be shown, even with a matching contact_id.
    let (other_account, _) = account_and_user("audit-helper-other@example.com").await?;
    let foreign = create!(Contact {
        account_id: other_account.id,
        first_name: "Foreign",
        default_avatar_color: "#fdb660",
    })
    .await?;
    log_account_action(entry(
        &user,
        None,
        "company_created",
        json!({ "name": "Acme" }),
    ))
    .await?;
    log_account_action(entry(
        &user,
        None,
        "contact_created",
        json!({ "contact_name": "Kept", "contact_id": foreign.id.to_string() }),
    ))
    .await?;
    user.delete().await?;

    let logs = logs_of(&account).await?;
    let collection = get_collection_of_audits(&logs, trans, "firstname_lastname", link).await?;

    assert_eq!(collection[0].author_name, "Stored Name");
    assert_eq!(collection[0].description, "Created a company called Acme.");
    assert_eq!(collection[0].object, None);
    assert_eq!(collection[1].description, "Added Kept as a contact.");
    assert_eq!(collection[1].link, None);

    account.delete().await?;
    other_account.delete().await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn the_writer_refuses_names_longer_than_255_characters() -> laravel::Result<()> {
    let (account, user) = account_and_user("audit-helper-long@example.com").await?;
    let mut long = entry(&user, None, "company_created", json!({ "name": "Acme" }));
    long.author_name = "é".repeat(256);
    assert!(log_account_action(long.clone()).await.is_err());
    long.author_name = "é".repeat(255);
    assert_eq!(
        log_account_action(long).await?.author_name.chars().count(),
        255
    );

    account.delete().await?;
    Ok(())
}
