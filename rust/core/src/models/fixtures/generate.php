<?php

/*
 * Regenerates rust/core/src/models/fixtures/*.json from the legacy app: the rows PHP's
 * Account::populate* functions give a new account, and the JSON PHP's toArray() gives the
 * models. Run it from the repository root, with the legacy env set up (scripts/legacy):
 *
 *     php rust/core/src/models/fixtures/generate.php
 *
 * Everything it writes to the database happens in a transaction it rolls back.
 */

use App\Models\Account\Account;
use Illuminate\Support\Facades\App;
use Illuminate\Support\Facades\DB;

$root = dirname(__DIR__, 5);
require $root.'/vendor/autoload.php';
$app = require $root.'/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

function write_json(string $path, $value): void
{
    file_put_contents($path, json_encode($value, JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES)."\n");
    echo "wrote $path\n";
}

/** The rows of $table for $account, without ids, timestamps or uuids, in id order. */
function rows(string $table, Account $account, array $columns): array
{
    return DB::table($table)
        ->where('account_id', $account->id)
        ->orderBy('id')
        ->get()
        ->map(fn ($row) => array_merge(
            array_intersect_key((array) $row, array_flip($columns)),
            ['has_timestamps' => $row->created_at !== null && $row->updated_at !== null],
        ))
        ->all();
}

$populated = [];
foreach (['en', 'fr'] as $locale) {
    DB::beginTransaction();
    App::setLocale($locale);

    $account = Account::create(['api_key' => 'fixture']);
    $account->populateDefaultGendersTable();
    $account->populateDefaultReminderRulesTable();
    $account->populateRelationshipTypeGroupsTable();
    $account->populateRelationshipTypesTable();
    $account->populateActivityTypeTable();

    $groups = DB::table('relationship_type_groups')->where('account_id', $account->id)->pluck('name', 'id');
    $categories = DB::table('activity_type_categories')->where('account_id', $account->id)->pluck('translation_key', 'id');

    $populated[$locale] = [
        'genders' => rows('genders', $account, ['name', 'type', 'uuid']),
        'reminder_rules' => rows('reminder_rules', $account, ['number_of_days_before', 'active']),
        'relationship_type_groups' => rows('relationship_type_groups', $account, ['name', 'delible']),
        'relationship_types' => array_map(function ($row) use ($groups) {
            $row['group'] = $groups[$row['relationship_type_group_id']];
            unset($row['relationship_type_group_id']);

            return $row;
        }, rows('relationship_types', $account, ['name', 'name_reverse_relationship', 'relationship_type_group_id', 'delible'])),
        'activity_type_categories' => rows('activity_type_categories', $account, ['name', 'translation_key', 'uuid']),
        'activity_types' => array_map(function ($row) use ($categories) {
            $row['category'] = $categories[$row['activity_type_category_id']];
            unset($row['activity_type_category_id']);

            return $row;
        }, rows('activity_types', $account, ['name', 'translation_key', 'location_type', 'activity_type_category_id', 'uuid'])),
    ];

    DB::rollBack();
}

write_json(__DIR__.'/populate.json', $populated);
