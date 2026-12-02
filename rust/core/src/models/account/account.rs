use laravel::db::{self, col, values};
use laravel::model::{Column, HasMany, model};
use laravel::time::Timestamp;

use crate::db::HasUuid;
use crate::models::{
    Address, AuditLog, Company, Contact, ContactField, ContactFieldType, Gender, ImportJob,
    ImportJobReport, Invitation, Module, Occupation, Place, Relationship, RelationshipType,
    RelationshipTypeGroup, Reminder, ReminderOutbox, ReminderRule, SpecialDate, Tag, User,
};

/// The translation keys of the three genders a new account gets, with each gender's `type`:
/// PHP's `Gender::MALE`, `FEMALE` and `OTHER`, in the order
/// [`populate_default_genders_table`](Account::populate_default_genders_table) creates them.
pub const GENDER_TRANSLATION_KEYS: [(&str, &str); 3] = [
    ("M", "app.gender_male"),
    ("F", "app.gender_female"),
    ("O", "app.gender_none"),
];

/// A row of `accounts`: PHP's `App\Models\Account\Account`.
///
/// Relationships to models that aren't ported yet (activities and the rest of PHP's
/// `hasMany`) are added by the tasks that port them. PHP's
/// `contacts()` is [`all_contacts`](Self::all_contacts) in the default address book:
/// `account.all_contacts().filter(Contact::in_address_book(None))`.
/// Read the uuid with [`HasUuid::ensure_uuid`].
#[model(table = "accounts")]
pub struct Account {
    pub id: i64,
    pub uuid: Option<String>,
    /// Cast to `boolean` in PHP.
    #[default]
    pub has_access_to_paid_version_for_free: bool,
    pub api_key: String,
    pub number_of_invitations_sent: Option<i64>,
    /// The hour reminders are sent at, such as `12:00` (the column's default).
    #[default]
    pub default_time_reminder_is_sent: String,
    pub default_gender_id: Option<i64>,
    /// Cashier's Stripe customer.
    pub stripe_id: Option<String>,
    pub pm_type: Option<String>,
    pub pm_last_four: Option<String>,
    pub trial_ends_at: Option<Timestamp>,
    /// Not cast in PHP, so PHP's `toArray()` gives `0` or `1`.
    #[default]
    pub legacy_free_plan_unlimited_contacts: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    /// Every contact, of every address book: PHP's `allContacts()`.
    #[has_many]
    pub all_contacts: HasMany<Contact>,
    #[has_many]
    pub users: HasMany<User>,
    #[has_many]
    pub genders: HasMany<Gender>,
    /// PHP orders them by name.
    #[has_many]
    pub tags: HasMany<Tag>,
    #[has_many]
    pub contact_field_types: HasMany<ContactFieldType>,
    #[has_many]
    pub contact_fields: HasMany<ContactField>,
    #[has_many]
    pub addresses: HasMany<Address>,
    #[has_many]
    pub places: HasMany<Place>,
    #[has_many]
    pub companies: HasMany<Company>,
    #[has_many]
    pub occupations: HasMany<Occupation>,
    #[has_many]
    pub modules: HasMany<Module>,
    #[has_many]
    pub special_dates: HasMany<SpecialDate>,
    #[has_many]
    pub audit_logs: HasMany<AuditLog>,
    #[has_many]
    pub relationships: HasMany<Relationship>,
    #[has_many]
    pub relationship_types: HasMany<RelationshipType>,
    #[has_many]
    pub relationship_type_groups: HasMany<RelationshipTypeGroup>,
    #[has_many]
    pub reminders: HasMany<Reminder>,
    #[has_many]
    pub reminder_outboxes: HasMany<ReminderOutbox>,
    #[has_many]
    pub reminder_rules: HasMany<ReminderRule>,
    #[has_many]
    pub invitations: HasMany<Invitation>,
    /// PHP's `importjobs()`, which orders them by `created_at` descending.
    #[has_many]
    pub import_jobs: HasMany<ImportJob>,
    #[has_many]
    pub import_job_reports: HasMany<ImportJobReport>,
}

impl HasUuid for Account {
    const UUID: Column<Self, Option<String>> = Account::uuid;
}

impl Account {
    /// The account's first relationship type named exactly `name`: PHP's
    /// `getRelationshipTypeByType()`. See [`RelationshipType::find_by_name`].
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn relationship_type_by_type(
        &self,
        name: &str,
    ) -> laravel::Result<Option<RelationshipType>> {
        RelationshipType::find_by_name(self.id, name).await
    }

    /// The account's first relationship type group named exactly `name`: PHP's
    /// `getRelationshipTypeGroupByType()`. See [`RelationshipTypeGroup::find_by_name`].
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn relationship_type_group_by_type(
        &self,
        name: &str,
    ) -> laravel::Result<Option<RelationshipTypeGroup>> {
        RelationshipTypeGroup::find_by_name(self.id, name).await
    }

    /// The locale of the account's first user, or `None` for an account without users: PHP's
    /// `getFirstLocale()`.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn first_locale(&self) -> laravel::Result<Option<String>> {
        User::query()
            .filter(User::account_id.eq(self.id))
            .order_by(User::id)
            .value(User::locale)
            .await
    }

    /// Whether the account may use the paid features: it has free access, or a recurring
    /// subscription. PHP's `isSubscribed()`.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn is_subscribed(&self) -> laravel::Result<bool> {
        if self.has_access_to_paid_version_for_free {
            return Ok(true);
        }
        Ok(self.subscribed_plan().await?.is_some())
    }

    /// The `stripe_price` of the account's recurring subscription, or `""` without one: PHP's
    /// `getSubscribedPlanId()`.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn subscribed_plan_id(&self) -> laravel::Result<String> {
        Ok(self
            .subscribed_plan()
            .await?
            .map(|(price, _)| price)
            .unwrap_or_default())
    }

    /// The `name` of the account's recurring subscription: PHP's `getSubscribedPlanName()`.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn subscribed_plan_name(&self) -> laravel::Result<Option<String>> {
        Ok(self.subscribed_plan().await?.map(|(_, name)| name))
    }

    /// Whether the account has any subscription, current or not: PHP's `hasInvoices()`.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn has_invoices(&self) -> laravel::Result<bool> {
        db::table("subscriptions")
            .filter(col("account_id").eq(self.id))
            .exists()
            .await
    }

    /// The `stripe_price` and `name` of the newest recurring subscription: Cashier's
    /// `subscriptions()->recurring()->first()`, where recurring means not on trial
    /// (`trial_ends_at` is null or past) and not cancelled (`ends_at` is null).
    async fn subscribed_plan(&self) -> laravel::Result<Option<(String, String)>> {
        db::table("subscriptions")
            .filter(col("account_id").eq(self.id))
            .filter(
                col("trial_ends_at").is_null()
                    | col("trial_ends_at").le(laravel::now().timestamp()),
            )
            .filter(col("ends_at").is_null())
            .order_by(col("created_at").desc())
            .select(["stripe_price", "name"])
            .first::<(String, String)>()
            .await
    }

    /// Give the account the default activity type categories and their activity types, from
    /// `default_activity_type_categories` and `default_activity_types`: PHP's
    /// `populateActivityTypeTable()`. Copies only `translation_key`, without timestamps, as PHP
    /// does.
    ///
    /// # Errors
    ///
    /// Fails when a query fails. Rows inserted before the failure stay.
    pub async fn populate_activity_type_table(&self) -> laravel::Result<()> {
        let categories = db::table("default_activity_type_categories")
            .order_by("id")
            .select(["id", "translation_key"])
            .get::<(i64, String)>()
            .await?;
        for (default_category_id, translation_key) in categories {
            let category_id = db::table("activity_type_categories")
                .insert_get_id(
                    values! { account_id: self.id, translation_key: translation_key },
                    "id",
                )
                .await?;
            let types = db::table("default_activity_types")
                .filter(col("default_activity_type_category_id").eq(default_category_id))
                .order_by("id")
                .pluck::<String>("translation_key")
                .await?;
            for translation_key in types {
                db::table("activity_types")
                    .insert(values! {
                        account_id: self.id,
                        activity_type_category_id: category_id,
                        translation_key: translation_key,
                    })
                    .await?;
            }
        }
        Ok(())
    }

    /// Give the account the three default genders: PHP's `populateDefaultGendersTable()`.
    ///
    /// PHP names them with `trans()` in the app's locale. `trans` gets each of
    /// [`GENDER_TRANSLATION_KEYS`] and returns the name, such as
    /// `|key| monica_frontend::lang::trans(key, &[], locale)`.
    ///
    /// # Errors
    ///
    /// Fails when an insert fails. Genders inserted before the failure stay.
    pub async fn populate_default_genders_table(
        &self,
        trans: impl Fn(&str) -> String,
    ) -> laravel::Result<()> {
        for (kind, key) in GENDER_TRANSLATION_KEYS {
            let now = crate::models::now();
            db::table("genders")
                .insert(values! {
                    "type": kind,
                    name: trans(key),
                    account_id: self.id,
                    created_at: now,
                    updated_at: now,
                })
                .await?;
        }
        Ok(())
    }

    /// Give the account the two default reminder rules, 7 and 30 days before: PHP's
    /// `populateDefaultReminderRulesTable()`.
    ///
    /// # Errors
    ///
    /// Fails when an insert fails.
    pub async fn populate_default_reminder_rules_table(&self) -> laravel::Result<()> {
        for days in [7, 30] {
            let now = crate::models::now();
            db::table("reminder_rules")
                .insert(values! {
                    number_of_days_before: days,
                    account_id: self.id,
                    active: true,
                    created_at: now,
                    updated_at: now,
                })
                .await?;
        }
        Ok(())
    }

    /// Give the account the default relationship type groups from
    /// `default_relationship_type_groups`, without timestamps: PHP's
    /// `populateRelationshipTypeGroupsTable($ignoreTableAlreadyMigrated)`. With
    /// `ignore_table_already_migrated`, only the groups whose `migrated` is `0`.
    ///
    /// # Errors
    ///
    /// Fails when a query fails.
    pub async fn populate_relationship_type_groups_table(
        &self,
        ignore_table_already_migrated: bool,
    ) -> laravel::Result<()> {
        let groups = db::table("default_relationship_type_groups")
            .order_by("id")
            .select(["name", "delible", "migrated"])
            .get::<(String, bool, bool)>()
            .await?;
        for (name, delible, migrated) in groups {
            if !ignore_table_already_migrated || !migrated {
                db::table("relationship_type_groups")
                    .insert(values! { account_id: self.id, name: name, delible: delible })
                    .await?;
            }
        }
        Ok(())
    }

    /// Give the account the default relationship types from `default_relationship_types`, each
    /// in the account's relationship type group with its default group's name: PHP's
    /// `populateRelationshipTypesTable($migrateOnlyNewTypes)`. With `migrate_only_new_types`,
    /// only the types whose `migrated` is `0`. A type whose group the account doesn't have is
    /// skipped, so populate the groups first.
    ///
    /// # Errors
    ///
    /// Fails when a query fails, or when a default type's group doesn't exist (PHP fails there
    /// too).
    pub async fn populate_relationship_types_table(
        &self,
        migrate_only_new_types: bool,
    ) -> laravel::Result<()> {
        let mut defaults = db::table("default_relationship_types").order_by("id");
        if migrate_only_new_types {
            defaults = defaults.filter(col("migrated").eq(0));
        }
        let defaults = defaults
            .select([
                "name",
                "name_reverse_relationship",
                "relationship_type_group_id",
                "delible",
            ])
            .get::<(String, String, i64, bool)>()
            .await?;

        // PHP reads `$this->relationshipTypeGroups` once and compares names in memory.
        let groups = db::table("relationship_type_groups")
            .filter(col("account_id").eq(self.id))
            .order_by("id")
            .select(["id", "name"])
            .get::<(i64, String)>()
            .await?;

        for (name, name_reverse_relationship, default_group_id, delible) in defaults {
            let group_name = db::table("default_relationship_type_groups")
                .filter(col("id").eq(default_group_id))
                .value::<String>("name")
                .await?
                .ok_or_else(|| {
                    laravel::Error::msg(format!(
                        "default relationship type `{name}` names the missing default group {default_group_id}"
                    ))
                })?;
            let Some((group_id, _)) = groups.iter().find(|(_, name)| *name == group_name) else {
                continue;
            };
            let now = crate::models::now();
            db::table("relationship_types")
                .insert(values! {
                    account_id: self.id,
                    name: name,
                    name_reverse_relationship: name_reverse_relationship,
                    relationship_type_group_id: *group_id,
                    delible: delible,
                    created_at: now,
                    updated_at: now,
                })
                .await?;
        }
        Ok(())
    }
}
