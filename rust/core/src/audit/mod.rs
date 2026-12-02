//! Audit logging: PHP's `LogAccountAudit` job with its `LogAccountAction` service, and
//! `AuditLogHelper::getCollectionOfAudits`, which turns the rows into the lines that the settings
//! logs page and the contact's history show.
//!
//! Every section writes its audit rows with [`log_account_action`]:
//!
//! ```ignore
//! use monica_core::audit::{self, NewAuditLog};
//!
//! audit::log_account_action(NewAuditLog {
//!     account_id: author.account_id,
//!     author_id: author.id,
//!     about_contact_id: Some(contact.id),
//!     author_name: author.name(),
//!     audited_at: laravel::now().timestamp(),
//!     action: "contact_created".into(),
//!     should_appear_on_dashboard: true,
//!     objects: serde_json::json!({ "contact_name": name, "contact_id": contact.id }),
//! })
//! .await?;
//! ```
//!
//! PHP dispatches the job on the queue. Here the row is written before the call returns, which is
//! what PHP does too with the `sync` queue Monica ships with.

#[cfg(test)]
mod tests;

use laravel::model::create;
use laravel::time::Timestamp;
use serde_json::Value;

use crate::db::SoftDeletes;
use crate::models::{AuditLog, Contact, User};
use crate::scoping::AccountScoped;

/// What PHP passes to `LogAccountAudit::dispatch([...])`.
#[derive(Debug, Clone)]
pub struct NewAuditLog {
    pub account_id: i64,
    /// The user who took the action.
    pub author_id: i64,
    /// The contact the action is about, if any.
    pub about_contact_id: Option<i64>,
    /// The author's name now, shown if the author is deleted later: PHP passes `$author->name`.
    pub author_name: String,
    /// When the action happened: PHP passes `now()`.
    pub audited_at: Timestamp,
    /// The action, such as `contact_created`. The logs page translates
    /// `logs.settings_log_{action}` (or `…_with_name` when `objects` has a `contact_id`).
    pub action: String,
    pub should_appear_on_dashboard: bool,
    /// Stored as JSON in `audit_logs.objects`. Actions about a contact pass `contact_name` and
    /// `contact_id`; the others pass `name`, as [`get_collection_of_audits`] reads them.
    pub objects: Value,
}

/// Write one audit row: PHP's `LogAccountAction::execute`, which `LogAccountAudit` runs.
///
/// # Errors
///
/// Fails when `author_name` or `action` is longer than 255 characters (PHP's `max:255`), or when
/// the account, author or contact doesn't exist (the table's foreign keys, where PHP checks
/// `exists:`).
pub async fn log_account_action(entry: NewAuditLog) -> laravel::Result<AuditLog> {
    for (field, value) in [
        ("author_name", &entry.author_name),
        ("action", &entry.action),
    ] {
        if value.chars().count() > 255 {
            return Err(laravel::Error::msg(format!(
                "audit log {field} is longer than 255 characters"
            )));
        }
    }
    create!(AuditLog {
        account_id: entry.account_id,
        author_id: Some(entry.author_id),
        about_contact_id: entry.about_contact_id,
        author_name: entry.author_name,
        audited_at: entry.audited_at,
        action: entry.action,
        should_appear_on_dashboard: entry.should_appear_on_dashboard,
        objects: entry.objects.to_string(),
    })
    .await
}

/// One line of the logs page: an item of PHP's `getCollectionOfAudits` collection.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AuditEntry {
    /// The author's current name, or the stored `author_name` when the author is deleted.
    pub author_name: String,
    /// The translated sentence, such as "Added Roger Moore as a contact.".
    pub description: String,
    /// The link to the contact, when the log is about a contact that still exists.
    pub link: Option<String>,
    /// The contact's name, when the log is about a contact.
    pub object: Option<String>,
    pub audited_at: Timestamp,
}

/// PHP's `AuditLogHelper::getCollectionOfAudits($logs)`.
///
/// - `trans(key, replace)` translates a `logs.*` key with its `:name` replacement in the signed-in
///   user's locale, as PHP's `trans()` does, for example
///   `|key, replace| monica_frontend::lang::trans(key, replace, locale)`.
/// - `name_order` is the signed-in user's, for `Contact::name` (PHP's `$contact->name`).
/// - `link(contact)` builds the contact's URL, PHP's `route('people.show', ['contact' =>
///   $contact])`. The caller builds it from the contact's hashed id, because the route belongs
///   to the contacts section.
///
/// A log is about a contact when its `objects` has a non-null `contact_id`. When that contact
/// still exists (not soft-deleted, and, unlike PHP, in the log's account) the line names it and
/// links to it; otherwise it shows the stored `contact_name`.
///
/// # Errors
///
/// Fails when `objects` isn't JSON, or lacks the `contact_name` or `name` the line needs, where
/// PHP fails on an undefined property.
pub async fn get_collection_of_audits(
    logs: &[AuditLog],
    trans: impl Fn(&str, &[(&str, &str)]) -> String,
    name_order: &str,
    link: impl Fn(&Contact) -> String,
) -> laravel::Result<Vec<AuditEntry>> {
    let mut entries = Vec::with_capacity(logs.len());
    for log in logs {
        let object = log.object()?;
        let (description, link, object) = match object.get("contact_id").filter(|v| !v.is_null()) {
            Some(contact_id) => {
                let contact = match contact_id_of(contact_id) {
                    Some(id) => {
                        Contact::query()
                            .filter(Contact::id.eq(id))
                            .filter(Contact::in_account(log.account_id))
                            .filter(Contact::not_trashed())
                            .first()
                            .await?
                    }
                    None => None,
                };
                let (name, link) = match contact {
                    Some(contact) => (contact.name(name_order), Some(link(&contact))),
                    None => (text(&object, "contact_name")?, None),
                };
                let key = format!("logs.settings_log_{}_with_name", log.action);
                (trans(&key, &[("name", &name)]), link, Some(name))
            }
            None => {
                let key = format!("logs.settings_log_{}", log.action);
                let name = text(&object, "name")?;
                (trans(&key, &[("name", &name)]), None, None)
            }
        };
        let author = match log.author_id {
            Some(id) => User::query().filter(User::id.eq(id)).first().await?,
            None => None,
        };
        entries.push(AuditEntry {
            author_name: author.map_or_else(|| log.author_name.clone(), |author| author.name()),
            description,
            link,
            object,
            audited_at: log.audited_at,
        });
    }
    Ok(entries)
}

/// The id `Contact::findOrFail` would look up: an integer, or a string of digits.
fn contact_id_of(value: &Value) -> Option<i64> {
    match value {
        Value::Number(n) => n.as_i64(),
        Value::String(s) => s.trim().parse().ok(),
        _ => None,
    }
}

/// `$log->object->{$key}` as PHP casts it to a string for `trans()`.
fn text(object: &Value, key: &str) -> laravel::Result<String> {
    match object.get(key) {
        Some(Value::String(s)) => Ok(s.clone()),
        Some(Value::Null) | Some(Value::Bool(false)) => Ok(String::new()),
        Some(Value::Bool(true)) => Ok("1".to_owned()),
        Some(Value::Number(n)) => Ok(n.to_string()),
        _ => Err(laravel::Error::msg(format!(
            "audit log objects have no `{key}`"
        ))),
    }
}
