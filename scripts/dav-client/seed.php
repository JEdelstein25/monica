<?php
// Seeds the contacts, birthdays and tasks the DAV session reads, for admin@admin.com.
// UUIDs are fixed here, so hrefs come out the same on every run. It runs on the real
// clock, because MinIO rejects the avatar upload when the request time is skewed
// (faketime), and then back-dates every timestamp it wrote to SEEDED_AT with SQL.

use Carbon\Carbon;
use App\Models\User\User;
use App\Models\Contact\Task;
use App\Models\Contact\Contact;
use Illuminate\Support\Facades\DB;
use App\Services\Task\CreateTask;
use App\Services\Contact\Contact\CreateContact;

$user = User::where('email', 'admin@admin.com')->firstOrFail();

$contacts = [
    ['uuid' => '11111111-1111-4111-8111-000000000001', 'first_name' => 'Ada', 'last_name' => 'Lovelace', 'nickname' => 'Enchantress', 'birthdate' => [1815, 12, 10]],
    ['uuid' => '11111111-1111-4111-8111-000000000002', 'first_name' => 'Alan', 'last_name' => 'Turing', 'birthdate' => [1912, 6, 23]],
    ['uuid' => '11111111-1111-4111-8111-000000000003', 'first_name' => 'Grace', 'last_name' => 'Hopper', 'birthdate' => null],
    ['uuid' => '11111111-1111-4111-8111-000000000004', 'first_name' => 'Edsger', 'last_name' => 'Dijkstra', 'birthdate' => [1930, 5, 11]],
];

$ids = [];
foreach ($contacts as $i => $c) {
    $contact = app(CreateContact::class)->execute([
        'account_id' => $user->account_id,
        'author_id' => $user->id,
        'uuid' => $c['uuid'],
        'first_name' => $c['first_name'],
        'last_name' => $c['last_name'],
        'nickname' => $c['nickname'] ?? null,
        'is_birthdate_known' => $c['birthdate'] !== null,
        'birthdate_year' => $c['birthdate'][0] ?? null,
        'birthdate_month' => $c['birthdate'][1] ?? null,
        'birthdate_day' => $c['birthdate'][2] ?? null,
        'birthdate_add_reminder' => false,
        'is_deceased' => false,
        'is_deceased_date_known' => false,
    ]);
    // Random per run otherwise; it does not show in vCards but keeps the database stable.
    $contact->forceFill(['avatar_adorable_uuid' => sprintf('22222222-2222-4222-8222-%012d', $i + 1)])->save();
    if ($contact->birthdate) {
        $contact->birthdate->forceFill(['uuid' => sprintf('33333333-3333-4333-8333-%012d', $i + 1)])->save();
    }
    $ids[] = $contact->id;
}

$tasks = [
    ['title' => 'Buy a birthday present for Ada', 'description' => 'A first edition of the Notes.', 'contact_id' => $ids[0], 'completed' => false],
    ['title' => 'Read On Computable Numbers', 'description' => null, 'contact_id' => $ids[1], 'completed' => true],
    ['title' => 'Renew the library card', 'description' => 'Before the end of the month.', 'contact_id' => null, 'completed' => false],
];
foreach ($tasks as $i => $t) {
    $task = app(CreateTask::class)->execute([
        'account_id' => $user->account_id,
        'contact_id' => $t['contact_id'],
        'title' => $t['title'],
        'description' => $t['description'],
    ]);
    $task->forceFill([
        'uuid' => sprintf('44444444-4444-4444-8444-%012d', $i + 1),
        'completed' => $t['completed'],
        'completed_at' => $t['completed'] ? Carbon::now() : null,
    ])->save();
}

// Fixed timestamps, so REV, DTSTAMP and ETags repeat. No synctoken rows, so the
// session's first sync-collection mints the first token.
const SEEDED_AT = '2026-01-02 09:00:00';
$account = ['account_id' => $user->account_id];
DB::table('contacts')->where($account)->update(['created_at' => SEEDED_AT, 'updated_at' => SEEDED_AT]);
DB::table('special_dates')->where($account)->update(['created_at' => SEEDED_AT, 'updated_at' => SEEDED_AT]);
DB::table('tasks')->where($account)->update(['created_at' => SEEDED_AT, 'updated_at' => SEEDED_AT]);
DB::table('tasks')->where($account)->whereNotNull('completed_at')->update(['completed_at' => SEEDED_AT]);
DB::table('synctoken')->where($account)->delete();

echo 'seeded '.Contact::where('account_id', $user->account_id)->count().' contacts, '
    .Task::where('account_id', $user->account_id)->count()." tasks\n";
