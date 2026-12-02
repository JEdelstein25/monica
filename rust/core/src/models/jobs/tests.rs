//! Ports of `tests/Unit/Models/ImportJobTest`'s relation tests, and checks of the other job
//! models, against the dev MySQL's `monica_test` (`DB_TEST_*`). Each test creates its own account
//! and deletes it, which cascades to every row here. The vCard import tests of ImportJobTest go
//! with the import feature.

use laravel::db::{self, col, values};
use laravel::model::create;
use laravel::testing::prelude::*;
use laravel::time::civil::date;
use laravel::time::{Timestamp, ToSpan};

use crate::db::HasUuid;
use crate::models::{Account, ExportJob, ImportJob, ImportJobReport, Invitation, User};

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

async fn account_and_user() -> laravel::Result<(Account, User)> {
    let account = create!(Account {
        api_key: "jobs test api key"
    })
    .await?;
    let user = create!(User {
        account_id: account.id,
        first_name: "John",
        last_name: "Doe",
        email: format!("jobs-{}@example.com", account.id),
        password: "password",
    })
    .await?;
    Ok((account, user))
}

async fn delete_account(account: Account) -> laravel::Result<()> {
    db::table("accounts")
        .filter(col("id").eq(account.id))
        .delete()
        .await?;
    Ok(())
}

#[laravel::test(app = app)]
async fn an_import_job_belongs_to_a_user_and_an_account_and_has_many_reports() -> laravel::Result<()>
{
    let (account, user) = account_and_user().await?;
    let job = create!(ImportJob {
        account_id: account.id,
        user_id: user.id,
    })
    .await?;
    assert_eq!(job.r#type, "vcard");
    assert!(!job.failed);

    for skipped in [ImportJob::VCARD_IMPORTED, ImportJob::VCARD_SKIPPED] {
        create!(ImportJobReport {
            account_id: account.id,
            user_id: user.id,
            import_job_id: job.id,
            contact_information: "Bono",
            skipped,
        })
        .await?;
    }

    assert_eq!(job.user().first_or_fail().await?.id, user.id);
    assert_eq!(job.account().first_or_fail().await?.id, account.id);
    let reports = job.import_job_reports().get().await?;
    assert_eq!(
        reports.iter().map(|r| r.skipped).collect::<Vec<_>>(),
        [false, true]
    );
    let report = &reports[0];
    assert_eq!(report.import_job().first_or_fail().await?.id, job.id);
    assert_eq!(report.user().first_or_fail().await?.id, user.id);
    assert_eq!(report.account().first_or_fail().await?.id, account.id);

    assert_eq!(account.import_jobs().get().await?.len(), 1);
    assert_eq!(account.import_job_reports().get().await?.len(), 2);

    delete_account(account).await
}

#[laravel::test(app = app)]
async fn an_invitation_belongs_to_an_account_and_the_user_who_sent_it() -> laravel::Result<()> {
    let (account, user) = account_and_user().await?;
    // Another user of the account, so `invited_by` can't pass by reading `user_id` or `id`.
    let (_, other) = (
        (),
        create!(User {
            account_id: account.id,
            first_name: "Jane",
            last_name: "Doe",
            email: format!("jobs-other-{}@example.com", account.id),
            password: "password",
        })
        .await?,
    );
    let invitation = create!(Invitation {
        account_id: account.id,
        invited_by_user_id: other.id,
        email: "friend@example.com",
        invitation_key: "a".repeat(100),
    })
    .await?;

    assert_eq!(invitation.invited_by().first_or_fail().await?.id, other.id);
    assert_ne!(other.id, user.id);
    assert_eq!(invitation.account().first_or_fail().await?.id, account.id);
    let invitations = account.invitations().get().await?;
    assert_eq!(
        invitations.iter().map(|i| i.id).collect::<Vec<_>>(),
        [invitation.id]
    );

    delete_account(account).await
}

#[laravel::test(app = app)]
async fn an_export_job_starts_and_gets_a_uuid(app: Application) -> laravel::Result<()> {
    let (account, user) = account_and_user().await?;
    let mut job = create!(ExportJob {
        account_id: account.id,
        user_id: user.id,
        r#type: ExportJob::JSON,
        status: ExportJob::EXPORT_TODO,
    })
    .await?;
    assert_eq!(job.user().first_or_fail().await?.id, user.id);
    assert_eq!(job.account().first_or_fail().await?.id, account.id);

    app.freeze_second();
    app.travel(1.hour());
    job.start().await?;
    let started = Timestamp::from_second(laravel::now().timestamp().as_second())?;
    let stored = ExportJob::find_or_fail(job.id).await?;
    assert_eq!(stored.status.as_deref(), Some(ExportJob::EXPORT_DOING));
    assert_eq!(stored.started_at, Some(started));
    assert_eq!(stored.ended_at, None);

    assert_eq!(job.uuid, None);
    let uuid = job.ensure_uuid().await?;
    assert_eq!(uuid.len(), 36);
    assert_eq!(ExportJob::find_or_fail(job.id).await?.uuid, Some(uuid));

    delete_account(account).await
}

#[laravel::test(app = app)]
async fn rows_as_php_writes_them_load() -> laravel::Result<()> {
    let (account, user) = account_and_user().await?;
    // PHP's `now()` in `import_jobs`' DATE columns and `export_jobs`' DATETIME columns, as MySQL
    // stores them from PHP's `Y-m-d H:i:s`.
    let import_id = db::table("import_jobs")
        .insert_get_id(
            values! {
                account_id: account.id,
                user_id: user.id,
                contacts_found: 3,
                contacts_skipped: 1,
                contacts_imported: 2,
                filename: "avatars/x.vcf",
                started_at: "2026-12-02",
                ended_at: "2026-12-03",
                failed: 1,
                failed_reason: "No contacts found",
                created_at: "2026-12-02 10:11:12",
                updated_at: "2026-12-02 10:11:12",
            },
            "id",
        )
        .await?;
    let export_id = db::table("export_jobs")
        .insert_get_id(
            values! {
                uuid: "7d2b1f0c-5c3b-4a2e-9a55-3f0d1c2b4e6a",
                account_id: account.id,
                user_id: user.id,
                "type": "sql",
                status: "done",
                location: "local",
                filename: "exports/x.sql",
                started_at: "2026-12-02 10:11:12",
                ended_at: "2026-12-02 10:12:13",
            },
            "id",
        )
        .await?;

    let import = ImportJob::find_or_fail(import_id).await?;
    assert_eq!(import.started_at, Some(date(2026, 12, 2)));
    assert_eq!(import.ended_at, Some(date(2026, 12, 3)));
    assert!(import.failed);
    assert_eq!(
        (
            import.contacts_found,
            import.contacts_skipped,
            import.contacts_imported
        ),
        (Some(3), Some(1), Some(2))
    );
    assert_eq!(import.failed_reason.as_deref(), Some("No contacts found"));

    let mut export = ExportJob::find_or_fail(export_id).await?;
    assert_eq!(export.location.as_deref(), Some("local"));
    assert_eq!(
        export.ended_at.zip(export.started_at).map(|(e, s)| e - s),
        Some(laravel::time::SignedDuration::from_secs(61))
    );
    assert_eq!(
        export.ensure_uuid().await?,
        "7d2b1f0c-5c3b-4a2e-9a55-3f0d1c2b4e6a"
    );

    delete_account(account).await
}
