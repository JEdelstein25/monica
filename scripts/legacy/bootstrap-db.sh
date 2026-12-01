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

# The PHP that install.sh selects. Another PHP earlier on PATH (such as a nix build)
# can silently ignore libfaketime and write real timestamps into reference.sql.
PHP=/usr/bin/php
frozen() { faketime -f "$LEGACY_EPOCH" "$@"; }

# Stop before changing anything if the clock is not actually frozen.
seen="$(frozen "$PHP" -r 'echo date("Y-m-d");')"
if [ "$seen" != "${LEGACY_EPOCH%% *}" ]; then
  echo "bootstrap-db.sh: faketime did not take effect (PHP sees $seen, expected ${LEGACY_EPOCH%% *}); nothing changed" >&2
  exit 1
fi

"$PHP" "$HERE/write-env.php" .env
"$PHP" artisan config:clear -q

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

eval "$("$PHP" -r '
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

frozen "$PHP" artisan migrate --no-interaction --force -q
frozen "$PHP" artisan db:seed --no-interaction --force -q
if ! grep -q '^PASSPORT_PRIVATE_KEY=' .env && [ ! -f storage/oauth-private.key ]; then
  "$PHP" artisan passport:keys --no-interaction -q
fi
frozen "$PHP" artisan passport:client --personal --name="Monica Personal Access Client" --no-interaction -q
"$PHP" "$HERE/normalize.php"

# One row per INSERT so diffs stay readable. Uses the MySQL 8.4 mysqldump that
# .agents/setup installs; a MariaDB mysqldump formats differently and starts with a
# sandbox-mode line that MySQL clients reject, which the sed drops.
mysqldump --protocol=tcp -h "$DB_HOST" -P "$DB_PORT" -u "$DB_USERNAME" \
  --skip-dump-date --skip-comments --skip-extended-insert --no-tablespaces \
  --single-transaction monica | sed '1{/^\/\*M!999999/d}' > "$HERE/reference.sql"
"${MYSQL[@]}" monica_test < "$HERE/reference.sql"

echo "reference.sql: $(wc -l < "$HERE/reference.sql") lines, sha256 $(sha256sum "$HERE/reference.sql" | cut -c1-16)"
