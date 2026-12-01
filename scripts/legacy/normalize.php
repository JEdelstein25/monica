<?php
// Replaces the values the seeders draw at random with fixed ones, so
// reference.sql is byte-identical on every run. Timestamps are already fixed by
// running artisan under faketime. Passwords keep working: they are bcrypt hashes
// of the seeded passwords with a fixed salt.
require __DIR__.'/../../vendor/autoload.php';

$e = Dotenv\Dotenv::parse(file_get_contents(__DIR__.'/../../.env'));
$db = new PDO("mysql:host={$e['DB_HOST']};port={$e['DB_PORT']};dbname={$e['DB_DATABASE']}", $e['DB_USERNAME'], $e['DB_PASSWORD']);
$db->setAttribute(PDO::ATTR_ERRMODE, PDO::ERRMODE_EXCEPTION);

$fixed = fn (string $seed, int $length) => substr(hash('sha256', "monica-legacy:$seed"), 0, $length);

$passwords = ['admin@admin.com' => 'admin0', 'blank@blank.com' => 'blank0'];
$update = $db->prepare('UPDATE users SET password = ? WHERE email = ?');
foreach ($passwords as $email => $password) {
    $hash = crypt($password, '$2y$10$'.$fixed("salt:$email", 22));
    if (! password_verify($password, $hash)) {
        throw new RuntimeException("bad fixed hash for $email");
    }
    $update->execute([$hash, $email]);
}

foreach ($db->query('SELECT id FROM accounts')->fetchAll(PDO::FETCH_COLUMN) as $id) {
    $db->prepare('UPDATE accounts SET api_key = ? WHERE id = ?')->execute([$fixed("api_key:$id", 30), $id]);
}
foreach ($db->query('SELECT id FROM oauth_clients')->fetchAll(PDO::FETCH_COLUMN) as $id) {
    $db->prepare('UPDATE oauth_clients SET secret = ? WHERE id = ?')->execute([$fixed("oauth_client:$id", 40), $id]);
}
