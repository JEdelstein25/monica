use laravel::model::{BelongsTo, HasMany, model};
use laravel::time::Timestamp;

/// A row of `emotions`, the most specific of the three levels (such as "adoration"): PHP's
/// `App\Models\Instance\Emotion\Emotion`. The `emotion_call` and `emotion_activity` pivots are
/// added with the Call and Activity models.
#[model(table = "emotions")]
pub struct Emotion {
    pub id: i64,
    pub emotion_primary_id: i64,
    pub emotion_secondary_id: i64,
    pub name: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "emotion_primary_id")]
    pub primary: BelongsTo<PrimaryEmotion>,
    #[belongs_to(foreign_key = "emotion_secondary_id")]
    pub secondary: BelongsTo<SecondaryEmotion>,
}

/// A row of `emotions_primary`, the broadest level (such as "love"): PHP's
/// `App\Models\Instance\Emotion\PrimaryEmotion`.
#[model(table = "emotions_primary")]
pub struct PrimaryEmotion {
    pub id: i64,
    pub name: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[has_many(foreign_key = "emotion_primary_id")]
    pub emotions: HasMany<Emotion>,
    #[has_many(foreign_key = "emotion_primary_id")]
    pub secondaries: HasMany<SecondaryEmotion>,
}

/// A row of `emotions_secondary`, the middle level (such as "affection"): PHP's
/// `App\Models\Instance\Emotion\SecondaryEmotion`.
#[model(table = "emotions_secondary")]
pub struct SecondaryEmotion {
    pub id: i64,
    pub emotion_primary_id: i64,
    pub name: String,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,

    #[belongs_to(foreign_key = "emotion_primary_id")]
    pub primary: BelongsTo<PrimaryEmotion>,
    /// PHP's `hasMany(Emotion::class)` guesses the column `secondary_emotion_id`, which doesn't
    /// exist, so it fails in PHP; this reads `emotion_secondary_id`, the column `emotions` has.
    #[has_many(foreign_key = "emotion_secondary_id")]
    pub emotions: HasMany<Emotion>,
}
