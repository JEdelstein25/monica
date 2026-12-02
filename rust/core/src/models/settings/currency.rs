use laravel::model::model;
use laravel::time::Timestamp;

/// A row of `currencies`, which the PHP migrations seed: PHP's `App\Models\Settings\Currency`.
/// PHP sets `$timestamps = false`, so the seeded rows have no timestamps.
#[model(table = "currencies")]
pub struct Currency {
    pub id: i64,
    /// ISO 4217 code, such as `USD`.
    pub iso: String,
    pub name: String,
    pub symbol: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
