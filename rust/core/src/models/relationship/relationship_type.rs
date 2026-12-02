use laravel::model::{BelongsTo, Column, model};
use laravel::time::Timestamp;

use crate::models::{Account, Gender, RelationshipTypeGroup};
use crate::scoping::AccountScoped;

/// PHP's `App\Models\Relationship\RelationshipType`: a kind of relationship in an account, such
/// as `uncle`, whose reverse is `nephew`.
#[model(table = "relationship_types")]
pub struct RelationshipType {
    pub id: i64,
    pub account_id: i64,
    /// The key of its translations, such as `uncle` for `app.relationship_type_uncle`.
    pub name: String,
    /// The [`name`](Self::name) of the type the other contact has, such as `nephew`.
    pub name_reverse_relationship: String,
    pub relationship_type_group_id: i64,
    /// Whether the user may delete the type. PHP casts it to a boolean.
    #[default]
    pub delible: bool,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to]
    pub account: BelongsTo<Account>,
    #[belongs_to]
    pub relationship_type_group: BelongsTo<RelationshipTypeGroup>,
}

impl AccountScoped for RelationshipType {
    const ACCOUNT_ID: Column<Self, i64> = RelationshipType::account_id;
}

impl RelationshipType {
    /// The first type of the account `account_id` first type named exactly
    /// `name`.
    ///
    /// PHP filters the loaded collection, so the match is case-sensitive, unlike MySQL's
    /// collation; this filters the SQL result the same way.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn find_by_name(account_id: i64, name: &str) -> laravel::Result<Option<Self>> {
        let types = Self::query()
            .filter(Self::in_account(account_id) & Self::name.eq(name))
            .order_by(Self::id.asc())
            .get()
            .await?;
        Ok(types.into_iter().find(|kind| kind.name == name))
    }

    /// PHP's `reverseRelationshipType()`: the account's type named
    /// [`name_reverse_relationship`](Self::name_reverse_relationship), if there is one.
    ///
    /// # Errors
    ///
    /// Fails when the query fails.
    pub async fn reverse_relationship_type(&self) -> laravel::Result<Option<Self>> {
        Self::find_by_name(self.account_id, &self.name_reverse_relationship).await
    }

    /// PHP's `getLocalizedName($contact, $includeOpposite, $gender)`: the translated name, such
    /// as `aunt`, `Mark Twain’s aunt`, or with `include_opposite`, `Mark Twain’s uncle/aunt`.
    ///
    /// PHP translates with the signed-in user's locale and reads the account's default gender;
    /// here the caller passes them in:
    ///
    /// - `trans` is PHP's `trans($key, $replace)` in the user's locale, such as
    ///   `|key, replace| monica_frontend::lang::trans(key, replace, &user.locale)`. Like PHP's, it
    ///   must return the key itself for a missing line: that is how the male and `_with_name`
    ///   lines fall back to the plain ones.
    /// - `default_gender` is the `type` of the account's default gender, PHP's
    ///   `AccountHelper::getDefaultGender` ([`Gender::UNKNOWN`] when it has none).
    /// - `contact_name` is the other contact's [`name`](crate::models::Contact::name), PHP's
    ///   `$contact->name`, or `None` for the name alone.
    /// - `gender` is a [`Gender`] type; `None` takes `default_gender`.
    ///
    /// The female line is used for [`Gender::FEMALE`] and the male line for every other gender.
    /// With `include_opposite`, the default gender's line comes first, and a type whose female and
    /// male lines are the same, such as `partner`, gives one. As in PHP, the `_with_name`
    /// fallback line is translated without the name, so its `:name` stays.
    pub fn localized_name(
        &self,
        trans: impl Fn(&str, &[(&str, &str)]) -> String,
        default_gender: &str,
        contact_name: Option<&str>,
        include_opposite: bool,
        gender: Option<&str>,
    ) -> String {
        let gender = gender.unwrap_or(default_gender);
        let key = format!("app.relationship_type_{}", self.name);
        // PHP's trans() returns the key when the line is missing, and the code compares with it.
        let translated_or = |suffix: &str, replace: &[(&str, &str)], fallback: &str| {
            let line_key = format!("{key}{suffix}");
            let line = trans(&line_key, replace);
            if line == line_key {
                trans(&format!("{key}{fallback}"), &[])
            } else {
                line
            }
        };

        let female = trans(&format!("{key}_female"), &[]);
        let male = translated_or("_male", &[], "");

        let Some(name) = contact_name else {
            return if gender == Gender::FEMALE {
                female
            } else {
                male
            };
        };

        let replace = [("name", name)];
        let male_with_name = translated_or("_male_with_name", &replace, "_with_name");
        let female_with_name = trans(&format!("{key}_female_with_name"), &replace);

        if include_opposite {
            if female == male {
                male_with_name
            } else if default_gender == Gender::FEMALE {
                format!("{female_with_name}/{male}")
            } else {
                format!("{male_with_name}/{female}")
            }
        } else if gender == Gender::FEMALE {
            female_with_name
        } else {
            male_with_name
        }
    }
}
