use laravel::db::{self, values};
use laravel::model::model;
use laravel::time::Timestamp;

/// The one row of `instances`: this Monica instance's uuid and versions. PHP's
/// `App\Models\Instance\Instance`.
#[model(table = "instances")]
pub struct Instance {
    pub id: i64,
    pub uuid: String,
    pub current_version: String,
    pub latest_version: Option<String>,
    pub latest_release_notes: Option<String>,
    pub number_of_versions_since_current_version: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}

impl Instance {
    /// Mark every default contact field type as migrated, so a later migration doesn't create
    /// them again: PHP's `markDefaultContactFieldTypeAsMigrated()`.
    ///
    /// # Errors
    ///
    /// Fails when the update fails.
    pub async fn mark_default_contact_field_type_as_migrated() -> laravel::Result<()> {
        db::table("default_contact_field_types")
            .update(values! { migrated: 1 })
            .await?;
        Ok(())
    }
}
