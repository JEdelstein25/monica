//! The SMTP transport that every Monica section sends its mail through.
//!
//! laravel-rust 0.1 has no SMTP transport, and Monica's `.env` files select `MAIL_MAILER=smtp`.
//! This module adds an `smtp` mailer that sends [`Email::to_mime`] output over SMTP with
//! [lettre](https://docs.rs/lettre), configured from the same variables Monica 4.x reads.
//!
//! Sections never touch this module directly. They build a [`Message`](laravel::mail::Message) or
//! a `Mailable` and send it with `laravel::mail`, which uses the `smtp` mailer once `MAIL_MAILER`
//! selects it:
//!
//! ```no_run
//! use laravel::mail::{self, Message};
//!
//! # async fn example() -> laravel::Result<()> {
//! mail::to("taylor@example.com")
//!     .send(Message::new().subject("Hello").html("<p>Hi</p>").text("Hi"))
//!     .await?;
//! # Ok(()) }
//! ```
//!
//! `rust/app` calls [`configure`] once, through section #1's configure hook. That is the only
//! wiring the mailer needs.
//!
//! # Variables
//!
//! | Variable | Default | Meaning |
//! | --- | --- | --- |
//! | `MAIL_HOST` | `smtp.mailgun.org` | The SMTP server |
//! | `MAIL_PORT` | `587` | Its port. Port 465 connects over TLS; any other port starts in plain text and upgrades with `STARTTLS` when the server offers it |
//! | `MAIL_USERNAME`, `MAIL_PASSWORD` | none | Credentials, sent only when `MAIL_USERNAME` is set |
//! | `MAIL_VERIFY_PEER` | `true` | `false` accepts any TLS certificate |
//! | `MAIL_ENCRYPTION` | | Read by Monica 4.x but with no effect, see below |
//! | `MAIL_FROM_ADDRESS`, `MAIL_FROM_NAME` | | The sender; laravel-rust reads them and every email arrives with its `from` set |
//!
//! As in Laravel, `null` or an empty value counts as unset. Monica 4.x on Laravel 9 passes
//! `MAIL_ENCRYPTION` to Symfony Mailer only to pick the `smtps` scheme when it is `tls` and the
//! port is 465, and Symfony already uses TLS on port 465. So `tls`, `ssl`, and an empty value all
//! behave the same there, and here.

use std::fmt;

use laravel::config::Env;
use laravel::config::mail::MailerConfig;
use laravel::foundation::ApplicationBuilder;
use laravel::mail::{Email, SentMessage, Transport};
use lettre::address::Envelope;
use lettre::transport::smtp::authentication::Credentials;
use lettre::transport::smtp::client::{Tls, TlsParameters};
use lettre::{AsyncSmtpTransport, AsyncTransport, Tokio1Executor};

/// The name of the mailer and of its driver.
pub const MAILER: &str = "smtp";

/// Add the `smtp` mailer to the application, configured from the `MAIL_*` variables.
///
/// `rust/app` calls this once, through its configure hook. Sending through the mailer still
/// needs `MAIL_MAILER=smtp`, or `laravel::mail::mailer("smtp")` for a single send.
pub fn configure(builder: ApplicationBuilder) -> ApplicationBuilder {
    builder
        .with_config(|config, env| {
            config.mail.add_mailer(
                MAILER,
                MailerConfig::custom(MAILER).settings(SmtpConfig::from_env(env)),
            );
        })
        .with_services(|app| {
            app.mail().extend(MAILER, |_, mailer| async move {
                SmtpTransport::new(mailer.settings::<SmtpConfig>()?)
            });
        })
}

/// How to reach the SMTP server.
#[derive(Clone, PartialEq, Eq)]
pub struct SmtpConfig {
    pub host: String,
    pub port: u16,
    pub username: Option<String>,
    pub password: Option<String>,
    /// Whether TLS certificates must be valid for `host`.
    pub verify_peer: bool,
}

impl SmtpConfig {
    /// Read the configuration from the `MAIL_*` variables, with Monica's defaults.
    pub fn from_env(env: &Env) -> Self {
        Self {
            host: env
                .get("MAIL_HOST")
                .unwrap_or_else(|| "smtp.mailgun.org".into()),
            port: env.get("MAIL_PORT").unwrap_or(587),
            username: env.get("MAIL_USERNAME"),
            password: env.get("MAIL_PASSWORD"),
            verify_peer: env.get("MAIL_VERIFY_PEER").unwrap_or(true),
        }
    }

    /// Whether the connection starts with TLS (port 465) rather than upgrading with `STARTTLS`.
    pub fn implicit_tls(&self) -> bool {
        self.port == 465
    }
}

impl fmt::Debug for SmtpConfig {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("SmtpConfig")
            .field("host", &self.host)
            .field("port", &self.port)
            .field("username", &self.username)
            .field("password", &self.password.as_ref().map(|_| "[redacted]"))
            .field("verify_peer", &self.verify_peer)
            .finish()
    }
}

/// The transport behind the `smtp` mailer. It keeps a pool of connections to the server.
#[derive(Clone)]
pub struct SmtpTransport {
    inner: AsyncSmtpTransport<Tokio1Executor>,
}

impl SmtpTransport {
    /// Build the transport. It connects on the first send, not here.
    ///
    /// # Errors
    ///
    /// Fails when the TLS settings for `host` can't be built.
    pub fn new(config: &SmtpConfig) -> laravel::Result<Self> {
        let tls = TlsParameters::builder(config.host.clone())
            .dangerous_accept_invalid_certs(!config.verify_peer)
            .dangerous_accept_invalid_hostnames(!config.verify_peer)
            .build_rustls()?;
        let mut builder = AsyncSmtpTransport::<Tokio1Executor>::builder_dangerous(&config.host)
            .port(config.port)
            .tls(if config.implicit_tls() {
                Tls::Wrapper(tls)
            } else {
                Tls::Opportunistic(tls)
            });
        if let Some(username) = &config.username {
            builder = builder.credentials(Credentials::new(
                username.clone(),
                config.password.clone().unwrap_or_default(),
            ));
        }

        Ok(Self {
            inner: builder.build(),
        })
    }
}

impl Transport for SmtpTransport {
    async fn send(&self, email: &Email) -> laravel::Result<SentMessage> {
        let recipients = email
            .to()
            .iter()
            .chain(email.cc())
            .chain(email.bcc())
            .map(|address| address.email().parse())
            .collect::<Result<_, _>>()?;
        let envelope = Envelope::new(Some(email.from().email().parse()?), recipients)?;
        let response = self
            .inner
            .send_raw(&envelope, &email.to_mime().await?)
            .await?;

        // Postfix, Mailpit and most servers answer `250 ... queued as <id>`.
        Ok(response
            .message()
            .find_map(|line| line.split_once("queued as ").map(|(_, id)| id.trim()))
            .map_or_else(SentMessage::default, SentMessage::new))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn reads_monica_env_and_treats_null_as_unset() {
        let env: Env = [
            ("MAIL_HOST", "mail.example.test"),
            ("MAIL_PORT", "465"),
            ("MAIL_ENCRYPTION", "null"),
            ("MAIL_USERNAME", "null"),
            ("MAIL_PASSWORD", "secret"),
            ("MAIL_VERIFY_PEER", "false"),
        ]
        .into_iter()
        .collect();
        let config = SmtpConfig::from_env(&env);

        assert_eq!(
            config,
            SmtpConfig {
                host: "mail.example.test".into(),
                port: 465,
                username: None,
                password: Some("secret".into()),
                verify_peer: false,
            }
        );
        assert!(config.implicit_tls());
        assert!(!format!("{config:?}").contains("secret"));
    }

    #[test]
    fn defaults_to_monica_defaults_with_starttls() {
        let config = SmtpConfig::from_env(&Env::from_iter([("MAIL_ENCRYPTION", "ssl")]));

        assert_eq!(
            (config.host.as_str(), config.port, config.verify_peer),
            ("smtp.mailgun.org", 587, true)
        );
        assert!(!config.implicit_tls());
    }
}
