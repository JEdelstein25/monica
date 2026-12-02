use laravel::db::Condition;
use laravel::model::{BelongsTo, Column, HasMany, model};
use laravel::time::Timestamp;
use laravel::time::civil::Date;

use crate::binding::RouteBinding;
use crate::db::{HasUuid, SoftDeletes};
use crate::models::{Account, Contact, Relationship, ReminderOutbox};
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Contact\Reminder`: a date to remind the account's users of, once or every
/// [`frequency_number`](Self::frequency_number) [`frequency_type`](Self::frequency_type)s.
///
/// A reminder is active or inactive: an inactive one is a `one_time` reminder that was already
/// sent, so it isn't scheduled again. Query active ones with [`active`](Self::active).
///
/// PHP also casts `is_birthday`, a column a migration dropped, so it has no field here.
#[model(table = "reminders")]
pub struct Reminder {
    pub id: i64,
    /// Read it with [`HasUuid::ensure_uuid`], which writes one when it's empty.
    pub uuid: Option<String>,
    pub account_id: i64,
    pub contact_id: i64,
    /// The first date the reminder falls on. PHP casts it to `date:Y-m-d`, which serializes as
    /// here.
    pub initial_date: Date,
    pub title: Option<String>,
    pub description: Option<String>,
    /// One of [`Reminder::FREQUENCY_TYPES`].
    pub frequency_type: String,
    pub frequency_number: Option<i64>,
    /// `false` for reminders the app manages, such as a contact's birthday reminder.
    #[default]
    pub delible: bool,
    #[default]
    pub inactive: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
    #[belongs_to]
    pub contact: BelongsTo<Contact>,
    /// PHP's `reminderOutboxes`.
    #[has_many]
    pub reminder_outboxes: HasMany<ReminderOutbox>,
}

impl AccountScoped for Reminder {
    const ACCOUNT_ID: Column<Self, i64> = Reminder::account_id;
}

impl HasUuid for Reminder {
    const UUID: Column<Self, Option<String>> = Reminder::uuid;
}

/// PHP: `class Reminder extends ModelBindingHasherWithContact`.
impl RouteBinding for Reminder {
    const PARAMETER: &str = "reminder";
    const ID: Column<Self, i64> = Reminder::id;
    const HASHED: bool = true;
    const CONTACT_ID: Option<Column<Self, i64>> = Some(Reminder::contact_id);
}

impl Reminder {
    /// PHP's `$frequencyTypes`: the valid values of [`frequency_type`](Self::frequency_type).
    pub const FREQUENCY_TYPES: [&str; 4] = ["one_time", "week", "month", "year"];

    /// PHP's `scopeActive`: reminders that aren't [`inactive`](Self::inactive).
    pub fn active() -> Condition {
        Reminder::inactive.eq(false)
    }

    /// PHP's `isBirthdayReminder()`: whether this is `contact`'s birthday reminder. Pass the
    /// reminder's own contact; PHP reads `$this->contact`.
    pub fn is_birthday_reminder(&self, contact: &Contact) -> bool {
        contact.id == self.contact_id && contact.birthday_reminder_id == Some(self.id)
    }
}

/// The Contact methods that read its reminders.
impl Contact {
    /// PHP's `getBirthdayRemindersAboutRelatedContacts()`: the birthday reminders of the contacts
    /// this contact's [`relationships`](Contact::relationships) point to, in relationship order.
    /// Related contacts that are trashed, have no birthday special date, or whose birthday
    /// reminder isn't in this contact's account are skipped.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn birthday_reminders_about_related_contacts(
        &self,
    ) -> laravel::Result<Vec<Reminder>> {
        let relationships = Relationship::query()
            .filter(Relationship::contact_is.eq(self.id))
            .order_by(Relationship::id.asc())
            .get()
            .await?;
        let mut reminders = Vec::new();
        for relationship in relationships {
            // PHP's `ofContact`, which SoftDeletes hides when trashed.
            let Some(related) = Contact::query()
                .filter(Contact::id.eq(relationship.of_contact) & Contact::not_trashed())
                .first()
                .await?
            else {
                continue;
            };
            let (Some(special_date_id), Some(reminder_id)) = (
                related.birthday_special_date_id,
                related.birthday_reminder_id,
            ) else {
                continue;
            };
            if special_date_id <= 0 {
                continue;
            }
            if let Some(reminder) = Reminder::query()
                .filter(Reminder::in_account(self.account_id) & Reminder::id.eq(reminder_id))
                .first()
                .await?
            {
                reminders.push(reminder);
            }
        }
        Ok(reminders)
    }
}
