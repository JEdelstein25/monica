use laravel::model::model;
use laravel::time::Timestamp;

/// A row of `statistics`: the instance's daily counts, which `monica:calculatestatistics`
/// writes. PHP's `App\Models\Instance\Statistic`.
#[model(table = "statistics")]
pub struct Statistic {
    pub id: i64,
    pub number_of_users: i64,
    pub number_of_contacts: i64,
    pub number_of_notes: i64,
    pub number_of_oauth_access_tokens: i64,
    pub number_of_oauth_clients: i64,
    pub number_of_offsprings: i64,
    pub number_of_progenitors: i64,
    pub number_of_relationships: i64,
    pub number_of_subscriptions: i64,
    pub number_of_reminders: i64,
    pub number_of_tasks: i64,
    pub number_of_kids: i64,
    pub number_of_activities: i64,
    pub number_of_addresses: i64,
    pub number_of_api_calls: i64,
    pub number_of_calls: i64,
    pub number_of_contact_fields: i64,
    pub number_of_contact_field_types: i64,
    pub number_of_debts: i64,
    pub number_of_entries: i64,
    pub number_of_gifts: i64,
    pub number_of_invitations_sent: Option<i64>,
    pub number_of_accounts_with_more_than_one_user: Option<i64>,
    pub number_of_tags: Option<i64>,
    pub number_of_import_jobs: Option<i64>,
    pub number_of_conversations: Option<i64>,
    pub number_of_messages: Option<i64>,
    pub created_at: Option<Timestamp>,
    pub updated_at: Option<Timestamp>,
}
