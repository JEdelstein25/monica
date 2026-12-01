//! Sends through the `smtp` mailer to Mailpit (`amp orb services ensure`) and reads the message
//! back through Mailpit's API.

use laravel::Application;
use laravel::http::client;
use laravel::mail::{self, Message};
use serde_json::Value;

const MAILPIT: &str = "http://127.0.0.1:8025/api/v1";

fn create() -> Application {
    monica_core::mail::configure(Application::configure())
        .for_testing(env!("CARGO_MANIFEST_DIR"))
        .with_envs([
            ("MAIL_MAILER", "smtp"),
            ("MAIL_HOST", "127.0.0.1"),
            ("MAIL_PORT", "1025"),
            ("MAIL_ENCRYPTION", "null"),
            // Mailpit accepts any credentials, so this also covers SMTP AUTH.
            ("MAIL_USERNAME", "monica"),
            ("MAIL_PASSWORD", "secret"),
            ("MAIL_FROM_ADDRESS", "monica@example.test"),
            ("MAIL_FROM_NAME", "Monica"),
        ])
        .create()
}

async fn mailpit(path: &str) -> laravel::Result<Value> {
    Ok(client::get(format!("{MAILPIT}{path}"))
        .ensure_successful()
        .await?
        .json()?)
}

#[laravel::test(app = create)]
async fn smtp_mailer_delivers_html_and_text_to_mailpit() -> laravel::Result<()> {
    if client::get(format!("{MAILPIT}/info")).await.is_err() && std::env::var_os("CI").is_some() {
        eprintln!("skipped: Mailpit isn't running at {MAILPIT}");
        return Ok(());
    }

    let nanos = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .expect("clock after 1970")
        .as_nanos();
    let subject = format!("smtp-check-{nanos}");
    mail::to(("ada@example.test", "Ada Lovelace"))
        .bcc("audit@example.test")
        .send(
            Message::new()
                .subject(&subject)
                .html("<p>Hello <strong>Ada</strong></p>")
                .text("Hello Ada"),
        )
        .await?;

    let found = mailpit(&format!("/search?query=subject:{subject}")).await?;
    assert_eq!(found["messages_count"], 1, "{found}");
    let id = found["messages"][0]["ID"].as_str().expect("message ID");
    let message = mailpit(&format!("/message/{id}")).await?;

    assert_eq!(message["Subject"], subject.as_str());
    assert_eq!(message["From"]["Address"], "monica@example.test");
    assert_eq!(message["From"]["Name"], "Monica");
    assert_eq!(message["To"][0]["Address"], "ada@example.test");
    assert_eq!(message["To"][0]["Name"], "Ada Lovelace");
    assert_eq!(message["Bcc"][0]["Address"], "audit@example.test");
    assert_eq!(message["HTML"], "<p>Hello <strong>Ada</strong></p>");
    assert_eq!(message["Text"].as_str().map(str::trim), Some("Hello Ada"));

    Ok(())
}
