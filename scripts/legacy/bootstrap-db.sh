#!/usr/bin/env bash
# Builds the legacy baseline database the way .github/workflows/tests.yml prepares CI,
# then exports it as scripts/legacy/reference.sql, which comes out byte-identical on
# every run, and loads that snapshot into monica_test as well.
#
#   1. Writes .env from the shared env file .amp/env/shared.env (.agents/setup writes it).
#   2. Stubs config/.version and public/mix-manifest.json like tests.yml.
#   3. Recreates the monica and monica_test databases, loads scripts/database.test.sql,
#      runs migrate, db:seed (admin@admin.com/admin0, blank@blank.com/blank0),
#      passport:keys and passport:client --personal, with the clock frozen at
#      $LEGACY_EPOCH so every timestamp is the same on every run.
#   4. Replaces the values PHP draws at random (UUIDs, password hashes, tokens and
#      secrets) with fixed ones (normalize.php), then dumps the snapshot.
#
# Rerunning drops and rebuilds both databases. Needs MySQL (amp orb services ensure) with rights
# to create databases.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
HERE="$ROOT/scripts/legacy"
cd "$ROOT"
export LEGACY_EPOCH="${LEGACY_EPOCH:-2026-01-01 00:00:00}"

php "$HERE/write-env.php" .env
php artisan config:clear -q

# Stubs from tests.yml: the version files, and an empty compiled-assets manifest
# unless install.sh has built the real assets.
echo 'v2.17.0' > config/.version
touch config/.release config/.commit
mkdir -p public/js public/css
[ -f public/mix-manifest.json ] || {
  echo "{"; first=0
  for f in app.js manifest.js vendor.js app-ltr.css app-rtl.css stripe.js stripe.css; do
    k="${f##*.}/$f"
    [ $first = 1 ] && echo -n "," || first=1
    echo "\"/$k\": \"/$k\""
    [ -f "public/$k" ] || echo '' > "public/$k"
  done
  echo "}"
} > public/mix-manifest.json

eval "$(php -r '
require "vendor/autoload.php";
$e = Dotenv\Dotenv::parse(file_get_contents(".env"));
foreach (["DB_HOST","DB_PORT","DB_USERNAME","DB_PASSWORD"] as $k) echo $k, "=", escapeshellarg($e[$k] ?? ""), "\n";
')"
export MYSQL_PWD="$DB_PASSWORD"
MYSQL=(mysql --protocol=tcp -h "$DB_HOST" -P "$DB_PORT" -u "$DB_USERNAME")

for db in monica monica_test; do
  "${MYSQL[@]}" -e "DROP DATABASE IF EXISTS $db; CREATE DATABASE $db CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;"
done
"${MYSQL[@]}" monica < scripts/database.test.sql

frozen() { faketime -f "$LEGACY_EPOCH" "$@"; }
frozen php artisan migrate --no-interaction --force -q
frozen php artisan db:seed --no-interaction --force -q
if ! grep -q '^PASSPORT_PRIVATE_KEY=' .env && [ ! -f storage/oauth-private.key ]; then
  php artisan passport:keys --no-interaction -q
fi
frozen php artisan passport:client --personal --name="Monica Personal Access Client" --no-interaction -q
php "$HERE/normalize.php"

# One row per INSERT so diffs stay readable. Uses the MySQL 8.4 mysqldump that
# .agents/setup installs; a MariaDB mysqldump formats differently and starts with a
# sandbox-mode line that MySQL clients reject, which the sed drops.
mysqldump --protocol=tcp -h "$DB_HOST" -P "$DB_PORT" -u "$DB_USERNAME" \
  --skip-dump-date --skip-comments --skip-extended-insert --no-tablespaces \
  --single-transaction monica | sed '1{/^\/\*M!999999/d}' > "$HERE/reference.sql"
"${MYSQL[@]}" monica_test < "$HERE/reference.sql"

echo "reference.sql: $(wc -l < "$HERE/reference.sql") lines, sha256 $(sha256sum "$HERE/reference.sql" | cut -c1-16)"
