use laravel::db::{Builder, Condition, col};
use laravel::model::{
    BelongsTo, BelongsToMany, Changes, Column, Draft, HasMany, Hooks, Relation, model,
};
use laravel::storage;
use laravel::time::civil::Date;
use laravel::time::{Dates, Timestamp, ToSpan};

use super::ascii::to_ascii;
use crate::binding::RouteBinding;
use crate::db::{HasUuid, Prunable, SoftDeletes};
use crate::helpers::locale::lang;
use crate::models::Account;
use crate::models::{
    Address, ContactField, ContactTag, Gender, Occupation, Relationship, Reminder, Tag,
};
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Contact\Contact`: a person in an account's address book.
///
/// It soft-deletes ([`SoftDeletes`]), so every query adds [`not_trashed`](SoftDeletes::not_trashed)
/// and [`in_account`](AccountScoped::in_account), and chains [`with_defaults`](Self::with_defaults)
/// where PHP eager-loads `$with`:
///
/// ```ignore
/// let contact = Contact::query()
///     .scope(Contact::with_defaults)
///     .filter(Contact::in_account(account_id) & Contact::not_trashed() & Contact::real())
///     .find_or_fail(id)
///     .await?;
/// let name = contact.name(&user.name_order);
/// ```
///
/// Saving trims `first_name`, `last_name` and `nickname` as PHP's mutators do, and turns an empty
/// (or `"0"`) `last_name` or `nickname` into `NULL`.
///
/// Not yet ported, because the model on the other side isn't: `account`, `addressBook`,
/// `activities`, `activityStatistics`, `debts`, `gifts`, `notes`,
/// `tasks`, `calls`, `entries`, `pets`, `specialDates`,
/// `birthdate`, `deceasedDate`, `firstMetDate`, `conversations`, `messages`, `documents`,
/// `photos`, `lifeEvents`, `avatarPhoto` and `logs`, and the methods that read them.
#[model(table = "contacts", hooks)]
pub struct Contact {
    pub id: i64,
    pub account_id: i64,
    /// `NULL` for the account's default address book, else a CardDAV address book.
    pub address_book_id: Option<i64>,
    pub first_name: String,
    pub middle_name: Option<String>,
    pub last_name: Option<String>,
    pub nickname: Option<String>,
    pub gender_id: Option<i64>,
    pub description: Option<String>,
    /// Read it with [`HasUuid::ensure_uuid`], which writes one when it's empty.
    pub uuid: Option<String>,
    #[default]
    pub is_starred: bool,
    /// A contact that exists only as a relation of another one, such as a kid.
    #[default]
    pub is_partial: bool,
    /// `false` for an archived contact.
    #[default]
    pub is_active: bool,
    #[default]
    pub is_dead: bool,
    pub deceased_special_date_id: Option<i64>,
    pub deceased_reminder_id: Option<i64>,
    pub last_talked_to: Option<Date>,
    /// Days between stay-in-touch reminders.
    pub stay_in_touch_frequency: Option<i64>,
    pub stay_in_touch_trigger_date: Option<Timestamp>,
    pub birthday_special_date_id: Option<i64>,
    pub birthday_reminder_id: Option<i64>,
    pub first_met_through_contact_id: Option<i64>,
    pub first_met_special_date_id: Option<i64>,
    pub first_met_reminder_id: Option<i64>,
    pub first_met_where: Option<String>,
    pub first_met_additional_info: Option<String>,
    pub job: Option<String>,
    pub company: Option<String>,
    pub food_preferences: Option<String>,
    /// `default`, `adorable`, `gravatar` or `photo`.
    #[default]
    pub avatar_source: String,
    pub avatar_gravatar_url: Option<String>,
    pub avatar_adorable_uuid: Option<String>,
    pub avatar_adorable_url: Option<String>,
    pub avatar_default_url: Option<String>,
    pub avatar_photo_id: Option<i64>,
    #[default]
    pub has_avatar: bool,
    pub avatar_external_url: Option<String>,
    pub avatar_file_name: Option<String>,
    /// The storage disk of [`avatar_file_name`](Self::avatar_file_name), or `external`.
    #[default]
    pub avatar_location: String,
    pub gravatar_url: Option<String>,
    pub vcard: Option<String>,
    pub distant_etag: Option<String>,
    pub last_consulted_at: Option<Timestamp>,
    #[default]
    pub number_of_views: i64,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
    /// One of [`AVATAR_COLORS`](Self::AVATAR_COLORS), unless set otherwise.
    pub default_avatar_color: String,
    /// PHP doesn't cast it, so its `toArray()` has `0` or `1` here.
    #[default]
    pub has_avatar_bool: bool,
    pub deleted_at: Option<Timestamp>,

    #[belongs_to]
    pub gender: BelongsTo<Option<Gender>>,
    #[has_many]
    pub contact_fields: HasMany<ContactField>,
    #[has_many]
    pub addresses: HasMany<Address>,
    #[has_many]
    pub occupations: HasMany<Occupation>,
    #[has_many]
    pub reminders: HasMany<Reminder>,
    /// The tags, with the `contact_tag` row.
    #[belongs_to_many]
    pub tags: BelongsToMany<Tag, ContactTag>,
    /// The relationships whose `contact_is` is this contact.
    #[has_many(foreign_key = "contact_is")]
    pub relationships: HasMany<Relationship>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
}

impl AccountScoped for Contact {
    const ACCOUNT_ID: Column<Self, i64> = Contact::account_id;
}

impl SoftDeletes for Contact {
    const DELETED_AT: Column<Self, Option<Timestamp>> = Contact::deleted_at;
}

impl HasUuid for Contact {
    const UUID: Column<Self, Option<String>> = Contact::uuid;
}

/// PHP: `class Contact extends ModelBindingHasher`, with SoftDeletes' scope. The redirects of
/// PHP's `Route::bind('contact')` (to the login page and `people.missing`) belong to the
/// contacts section.
impl RouteBinding for Contact {
    const PARAMETER: &str = "contact";
    const ID: Column<Self, i64> = Contact::id;
    const HASHED: bool = true;

    fn route_scope() -> Option<Condition> {
        Some(Contact::not_trashed())
    }
}

impl Prunable for Contact {
    /// Contacts soft-deleted a week ago or earlier.
    fn prunable() -> Builder<Self> {
        Contact::query().filter(Contact::deleted_at.le(laravel::now().minus(1.week()).timestamp()))
    }

    /// Delete the contact's avatar files first.
    async fn pruning(&self) -> laravel::Result<()> {
        self.delete_avatars(true).await
    }
}

impl Hooks for Contact {
    async fn creating(contact: &mut Draft<Self>) -> laravel::Result<()> {
        if let Some(first_name) = contact.get(Contact::first_name) {
            let trimmed = php_trim(first_name).to_owned();
            contact.set(Contact::first_name, trimmed);
        }
        for column in [Contact::last_name, Contact::nickname] {
            if let Some(value) = contact.get(column) {
                let value = nullable_trim(value.as_deref());
                contact.set(column, value);
            }
        }
        Ok(())
    }

    async fn updating(&mut self, changes: &Changes<Self>) -> laravel::Result<()> {
        if changes.has(Contact::first_name) {
            self.first_name = php_trim(&self.first_name).to_owned();
        }
        if changes.has(Contact::last_name) {
            self.last_name = nullable_trim(self.last_name.as_deref());
        }
        if changes.has(Contact::nickname) {
            self.nickname = nullable_trim(self.nickname.as_deref());
        }
        Ok(())
    }
}

impl Contact {
    /// PHP's `$searchable_columns`: the columns [`search`](Self::search) looks in.
    pub const SEARCHABLE_COLUMNS: [&str; 6] = [
        "first_name",
        "middle_name",
        "last_name",
        "nickname",
        "description",
        "job",
    ];

    /// PHP's `$return_from_search`: the only columns PHP's search selects. [`search`](Self::search)
    /// loads whole rows, because a model needs every column; a response that should match PHP's
    /// keeps only these.
    pub const RETURN_FROM_SEARCH: [&str; 19] = [
        "id",
        "uuid",
        "first_name",
        "middle_name",
        "last_name",
        "nickname",
        "description",
        "gender_id",
        "account_id",
        "created_at",
        "updated_at",
        "is_partial",
        "is_starred",
        "avatar_source",
        "avatar_adorable_uuid",
        "avatar_gravatar_url",
        "avatar_default_url",
        "avatar_photo_id",
        "default_avatar_color",
    ];

    /// The colors PHP's `setAvatarColor()` picks from.
    pub const AVATAR_COLORS: [&str; 8] = [
        "#fdb660", "#93521e", "#bd5067", "#b3d5fe", "#ff9807", "#709512", "#5f479a", "#e5e5cd",
    ];

    /// The name order PHP uses when no user is signed in.
    pub const DEFAULT_NAME_ORDER: &str = "firstname_lastname";

    /// PHP's `$with`: eager-load `account` and `gender`. PHP also loads `avatarPhoto`, which is
    /// added here when `Photo` is ported.
    pub fn with_defaults(query: Builder<Self>) -> Builder<Self> {
        query.with(Contact::account).with(Contact::gender)
    }

    /// PHP's `scopeReal`: contacts that aren't [`is_partial`](Self::is_partial).
    pub fn real() -> Condition {
        Contact::is_partial.eq(false)
    }

    /// PHP's `scopeActive`: contacts that aren't archived.
    pub fn active() -> Condition {
        Contact::is_active.eq(true)
    }

    /// PHP's `scopeNotActive`: archived contacts.
    pub fn not_active() -> Condition {
        Contact::is_active.eq(false)
    }

    /// PHP's `scopeAlive`.
    pub fn alive() -> Condition {
        Contact::is_dead.eq(false)
    }

    /// PHP's `scopeDead`.
    pub fn dead() -> Condition {
        Contact::is_dead.eq(true)
    }

    /// PHP's `scopeAddressBook`: the contacts of an address book, or of the default one for
    /// `None`. PHP takes the address book's name and looks its id up; `AddressBook` isn't ported
    /// yet, so this takes the id (`None` when PHP finds no address book of that name).
    pub fn in_address_book(address_book_id: Option<i64>) -> Condition {
        Contact::address_book_id.eq(address_book_id)
    }

    /// PHP's `siblingContacts()`: the contacts of the same account and address book, this one
    /// included, without trashed ones. Chain [`with_defaults`](Self::with_defaults) for PHP's
    /// `$with`.
    ///
    /// PHP finds the address book again by name in the account, so it would pick another address
    /// book of the same name; this keeps the contact's `address_book_id`.
    pub fn sibling_contacts(&self) -> Builder<Self> {
        Contact::query().filter(
            Contact::in_account(self.account_id)
                & Contact::in_address_book(self.address_book_id)
                & Contact::not_trashed(),
        )
    }

    /// PHP's `scopeIntroductionAdditionalInformation`: contacts of the account whose "how we met"
    /// notes contain `needle`. PHP adds it with `orWhere`, so combine it with `|`.
    pub fn introduction_additional_information(account_id: i64, needle: &str) -> Condition {
        Contact::account_id.eq(account_id)
            & Contact::first_met_additional_info.like(format!("%{needle}%"))
    }

    /// PHP's `scopeTags` with `'NONE'`: contacts without tags.
    pub fn without_tags() -> Condition {
        !Contact::tags.exists()
    }

    /// PHP's `scopeTags` with a list of tags: contacts that have every tag of `tag_ids`. An
    /// empty list matches every contact, as in PHP.
    pub fn with_all_tags(tag_ids: &[i64]) -> Option<Condition> {
        tag_ids
            .iter()
            .map(|&id| Contact::tags.exists_where(Tag::id.eq(id)))
            .reduce(|all, tag| all & tag)
    }

    /// PHP's `scopeSortedBy`: sort by `criteria`, one of `firstnameAZ`, `firstnameZA`,
    /// `lastnameAZ`, `lastnameZA`, `lastactivitydateNewtoOld` and `lastactivitydateOldtoNew`.
    /// Any other value leaves the query unsorted.
    ///
    /// The last-activity orders join `activity_contact` and `activities` and group by contact, as
    /// PHP does. PHP then selects `*` with `contacts.id as id`, which mixes the activity's
    /// columns into the contact; this keeps the contact's own columns.
    pub fn sorted_by(query: Builder<Self>, criteria: &str) -> Builder<Self> {
        match criteria {
            "firstnameAZ" => query.order_by(Contact::first_name.asc()),
            "firstnameZA" => query.order_by(Contact::first_name.desc()),
            "lastnameAZ" => query.order_by(Contact::last_name.asc()),
            "lastnameZA" => query.order_by(Contact::last_name.desc()),
            "lastactivitydateNewtoOld" => Self::sorted_by_last_activity(query, true),
            "lastactivitydateOldtoNew" => Self::sorted_by_last_activity(query, false),
            _ => query,
        }
    }

    fn sorted_by_last_activity(query: Builder<Self>, descending: bool) -> Builder<Self> {
        let happened_at = col("activities.happened_at");
        query
            .left_join(
                "activity_contact",
                col("contacts.id").eq(col("activity_contact.contact_id")),
            )
            .left_join(
                "activities",
                col("activity_contact.activity_id").eq(col("activities.id")),
            )
            .group_by(["contacts.id"])
            .order_by(if descending {
                happened_at.desc()
            } else {
                happened_at.asc()
            })
    }

    /// PHP's `scopeOrderByUserPreference`: sort by the user's `name_order`. The orders that start
    /// with a nickname in brackets, and unknown ones, leave the query unsorted, as in PHP.
    pub fn order_by_user_preference(query: Builder<Self>, name_order: &str) -> Builder<Self> {
        let columns: &[&str] = match name_order {
            "firstname_lastname" => &["first_name", "last_name"],
            "firstname_lastname_nickname" => &["first_name", "last_name", "nickname"],
            "firstname_nickname_lastname" => &["first_name", "nickname", "last_name"],
            "nickname" => &["nickname"],
            "lastname_firstname" => &["last_name", "first_name"],
            "lastname_firstname_nickname" => &["last_name", "first_name", "nickname"],
            "lastname_nickname_firstname" => &["last_name", "nickname", "first_name"],
            _ => &[],
        };
        columns
            .iter()
            .fold(query, |query, column| query.order_by(col(*column).asc()))
    }

    /// PHP's `Searchable::scopeSearch`: the contacts of the account where any of
    /// [`SEARCHABLE_COLUMNS`](Self::SEARCHABLE_COLUMNS) contains any space-separated term of
    /// `needle`, sorted by `order_by_column` (`direction` is `asc` or `desc`) and then by
    /// [`sorted_by`](Self::sorted_by) `sort_order`. It also adds
    /// [`not_trashed`](SoftDeletes::not_trashed), which PHP's SoftDeletes scope adds.
    ///
    /// The `WHERE` clause is PHP's: `contacts.account_id = ?` and one `LIKE '%term%'` per term
    /// and column, ORed together, with `%` and `_` in a term left as wildcards. The terms are
    /// bound instead of quoted into the SQL. An empty needle matches the contacts with any of the
    /// columns set, which is all of them, since `first_name` isn't nullable.
    pub fn search(
        query: Builder<Self>,
        needle: &str,
        account_id: i64,
        order_by_column: &str,
        direction: &str,
        sort_order: Option<&str>,
    ) -> Builder<Self> {
        let terms = needle
            .split(' ')
            .flat_map(|term| {
                Self::SEARCHABLE_COLUMNS.iter().map(move |column| {
                    col(format!("contacts.{column}").as_str()).like(format!("%{term}%"))
                })
            })
            .reduce(|any, term| any | term)
            .expect("split always yields a term, and there are searchable columns");

        let order = col(order_by_column);
        let query = query
            .filter(col("contacts.account_id").eq(account_id))
            .filter(terms)
            .filter(col("contacts.deleted_at").is_null())
            .order_by(if direction.eq_ignore_ascii_case("desc") {
                order.desc()
            } else {
                order.asc()
            });

        match sort_order {
            Some(sort_order) if !sort_order.is_empty() => Self::sorted_by(query, sort_order),
            _ => query,
        }
    }

    /// PHP's `getNameAttribute`: the full name in `name_order`, the signed-in user's
    /// `name_order` (PHP falls back to [`DEFAULT_NAME_ORDER`](Self::DEFAULT_NAME_ORDER) for a
    /// guest), with ` ⚰` for a dead contact. An unknown order gives an empty name (or `⚰`).
    pub fn name(&self, name_order: &str) -> String {
        let first = self.first_name.as_str();
        let middle = self.middle_name.as_deref();
        let last = self.last_name.as_deref();
        let nickname = self.nickname.as_deref();

        // PHP appends ` x` for each part that isn't NULL, even when it's empty.
        let push = |name: &mut String, part: Option<&str>| {
            if let Some(part) = part {
                name.push(' ');
                name.push_str(part);
            }
        };
        let push_nickname = |name: &mut String| {
            if let Some(nickname) = nickname {
                name.push_str(&format!(" ({nickname})"));
            }
        };
        let wrap_in_nickname = |name: String| match nickname {
            Some(nickname) => format!("{nickname} ({name})"),
            None => name,
        };

        let mut name = String::new();
        match name_order {
            "firstname_lastname" => {
                name.push_str(first);
                push(&mut name, middle);
                push(&mut name, last);
            }
            "lastname_firstname" => {
                push(&mut name, last);
                push(&mut name, middle);
                name.push(' ');
                name.push_str(first);
            }
            "firstname_lastname_nickname" => {
                name.push_str(first);
                push(&mut name, middle);
                push(&mut name, last);
                push_nickname(&mut name);
            }
            "firstname_nickname_lastname" => {
                name.push_str(first);
                push(&mut name, middle);
                push_nickname(&mut name);
                push(&mut name, last);
            }
            "lastname_firstname_nickname" => {
                name.push_str(last.unwrap_or_default());
                name.push(' ');
                name.push_str(first);
                push(&mut name, middle);
                push_nickname(&mut name);
            }
            "nickname_firstname_lastname" => {
                name.push_str(first);
                push(&mut name, middle);
                push(&mut name, last);
                name = wrap_in_nickname(name);
            }
            "nickname_lastname_firstname" => {
                if let Some(last) = last {
                    name.push_str(last);
                    name.push(' ');
                }
                name.push_str(first);
                push(&mut name, middle);
                name = wrap_in_nickname(name);
            }
            "lastname_nickname_firstname" => {
                name.push_str(last.unwrap_or_default());
                push_nickname(&mut name);
                name.push(' ');
                name.push_str(first);
                push(&mut name, middle);
            }
            "nickname_bracketed_firstname_lastname" => {
                name.push_str(first);
                push(&mut name, middle);
                name = wrap_in_nickname(name);
                push(&mut name, last);
            }
            "nickname" => {
                if let Some(nickname) = nickname {
                    name.push_str(nickname);
                }
                if name.is_empty() {
                    name.push_str(first);
                    push(&mut name, last);
                }
            }
            _ => {}
        }

        if self.is_dead {
            name.push_str(" ⚰");
        }

        php_trim(&name).to_owned()
    }

    /// PHP's `getIncompleteName()`: the first name (the nickname for
    /// `nickname_bracketed_firstname_lastname`) and the last name's initial, such as `John D.`
    /// without the dot: `John D`.
    ///
    /// PHP reads the contact's own `nameOrder`, which is `firstname_lastname` unless code calls
    /// `nameOrder()` or reads `name` while a user is signed in; pass the order PHP would hold.
    pub fn incomplete_name(&self, name_order: &str) -> String {
        let mut name = match (&self.nickname, name_order) {
            (Some(nickname), "nickname_bracketed_firstname_lastname") => nickname.clone(),
            _ => self.first_name.clone(),
        };
        if let Some(initial) = self
            .last_name
            .as_deref()
            .and_then(|last| last.chars().next())
        {
            name.push(' ');
            name.push(initial);
        }
        if self.is_dead {
            name.push_str(" ⚰");
        }
        php_trim(&name).to_owned()
    }

    /// PHP's `getInitialsAttribute`: the first letter or digit of each word of
    /// [`name`](Self::name) in `name_order`, after `Str::ascii` in the language of `locale`, the
    /// signed-in user's locale (`en` for a guest). Letters `Str::ascii` can't map, such as `⚰`,
    /// are dropped, so `Änders Ürgen ⚰` has the initials `AU`.
    pub fn initials(&self, name_order: &str, locale: &str) -> String {
        let name = to_ascii(&self.name(name_order), &lang(locale));
        let mut initials = String::new();
        let mut at_word_start = true;
        for c in name.chars() {
            if at_word_start && c.is_ascii_alphanumeric() {
                initials.push(c);
            }
            at_word_start = is_pcre_space(c);
        }
        initials
    }

    /// PHP's `setName()`: set the first, middle and last names, unless `first_name` is empty.
    /// Returns whether it did. The names are trimmed when the contact is saved.
    pub fn set_name(
        &mut self,
        first_name: &str,
        last_name: Option<&str>,
        middle_name: Option<&str>,
    ) -> bool {
        if first_name.is_empty() {
            return false;
        }
        self.first_name = first_name.to_owned();
        self.middle_name = middle_name.map(str::to_owned);
        self.last_name = last_name.map(str::to_owned);
        true
    }

    /// PHP's `setAvatarColor()`: set [`default_avatar_color`](Self::default_avatar_color) to
    /// `color`, or to a random one of [`AVATAR_COLORS`](Self::AVATAR_COLORS).
    pub fn set_avatar_color(&mut self, color: Option<&str>) {
        self.default_avatar_color = color
            .unwrap_or_else(|| {
                Self::AVATAR_COLORS[rand::random_range(0..Self::AVATAR_COLORS.len())]
            })
            .to_owned();
    }

    /// PHP's `isMe()`: whether this is the signed-in user's own contact, given the user's
    /// `me_contact_id`.
    pub fn is_me(&self, me_contact_id: Option<i64>) -> bool {
        me_contact_id == Some(self.id)
    }

    /// PHP's `deleteAvatars()`: delete the uploaded avatar file and its 110 and 174 pixel copies
    /// from the [`avatar_location`](Self::avatar_location) disk. Unless `force`, it does nothing
    /// when the contact has no avatar or it is `external`. A missing file is skipped.
    ///
    /// # Errors
    ///
    /// Fails when the disk isn't configured or a file can't be deleted.
    pub async fn delete_avatars(&self, force: bool) -> laravel::Result<()> {
        if !force && (!self.has_avatar || self.avatar_location == "external") {
            return Ok(());
        }

        let disk = storage::disk(&self.avatar_location)?;
        let file_name = self.avatar_file_name.as_deref().unwrap_or_default();
        for path in avatar_paths(file_name) {
            // PHP's `exists()` of an empty path is the disk's root, which `delete()` can't remove.
            if path.is_empty() {
                continue;
            }
            if disk.exists(&path).await? {
                disk.delete(&path).await?;
            }
        }
        Ok(())
    }
}

/// The file of an avatar and its two resized copies, as PHP's `deleteAvatarSize()` names them:
/// `avatars/{filename}_{size}.{extension}`, with PHP's `pathinfo()` split.
fn avatar_paths(file_name: &str) -> [String; 3] {
    let base = file_name.rsplit('/').next().unwrap_or_default();
    let (stem, extension) = match base.rfind('.') {
        Some(dot) => (&base[..dot], &base[dot + 1..]),
        None => (base, ""),
    };
    let sized = |size: u32| format!("avatars/{stem}_{size}.{extension}");
    [file_name.to_owned(), sized(110), sized(174)]
}

/// PHP's `trim()`: strips spaces, tabs, newlines, carriage returns, NUL bytes and vertical tabs.
fn php_trim(value: &str) -> &str {
    value.trim_matches([' ', '\t', '\n', '\r', '\0', '\x0B'])
}

/// The `last_name` and `nickname` mutators: `$value ? trim($value) : null`, where `""` and `"0"`
/// are falsy.
fn nullable_trim(value: Option<&str>) -> Option<String> {
    value
        .filter(|value| !value.is_empty() && *value != "0")
        .map(|value| php_trim(value).to_owned())
}

/// `\s` in a PCRE pattern without the `u` flag.
fn is_pcre_space(c: char) -> bool {
    matches!(c, ' ' | '\t' | '\n' | '\x0B' | '\x0C' | '\r')
}
