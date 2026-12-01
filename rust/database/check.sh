#!/usr/bin/env bash
# Acceptance check for the schema loader: builds one database with `php artisan migrate`
# (clock frozen at $LEGACY_EPOCH) and one with rust/core/src/schema.rs, then compares
#   - mysqldump --no-data --skip-comments,
#   - mysqldump --no-create-info of every table that has rows, migrations included,
# and checks that `php artisan migrate:status` on the Rust-loaded database has nothing pending.
#
# The PHP database's one random value, instances.uuid, and instances' versions (from
# config/.version, which depends on the checkout) are set to the values the Rust test uses
# before the comparison. Needs MySQL, .env and faketime; drops both scratch databases at the end.
set -euo pipefail

ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
EPOCH="${LEGACY_EPOCH:-2026-01-01 00:00:00}"
PHP_DB=w56_check_php
RUST_DB=w56_check_rust
cd "$ROOT"

export MYSQL_PWD="${DB_PASSWORD:-monica}"
USER_="${DB_USERNAME:-monica}" HOST="${DB_HOST:-127.0.0.1}" PORT="${DB_PORT:-3306}"
CONNECT=(--protocol=tcp -h "$HOST" -P "$PORT" -u "$USER_")
for db in $PHP_DB $RUST_DB; do
  mysql "${CONNECT[@]}" -e "DROP DATABASE IF EXISTS $db; CREATE DATABASE $db CHARACTER SET utf8mb4 COLLATE utf8mb4_unicode_ci;"
done

DB_DATABASE=$PHP_DB faketime -f "$EPOCH" php artisan migrate --force --no-interaction -q
mysql "${CONNECT[@]}" $PHP_DB -e "UPDATE instances SET uuid = '00000000-0000-4000-8000-000000000056', current_version = '', latest_version = ''"

(cd rust && MONICA_SCHEMA_TEST_URL="mysql://$USER_:$MYSQL_PWD@$HOST:$PORT/$RUST_DB" \
  cargo test -q -p monica-core schema::tests::loads_into_an_empty_database)

OUT="$(mktemp -d)"
status=0
for db in $PHP_DB $RUST_DB; do
  mysqldump "${CONNECT[@]}" --no-data --skip-comments $db > "$OUT/$db.schema.sql"
  tables=$(for t in $(mysql "${CONNECT[@]}" -N $db -e 'SHOW TABLES'); do
    if [ "$(mysql "${CONNECT[@]}" -N $db -e "SELECT COUNT(*) FROM \`$t\`")" != 0 ]; then echo "$t"; fi
  done)
  echo "$tables" > "$OUT/$db.tables"
  # shellcheck disable=SC2086
  mysqldump "${CONNECT[@]}" --no-create-info --skip-comments --skip-dump-date $db $tables > "$OUT/$db.data.sql"
done
for part in schema.sql tables data.sql; do
  if diff -q "$OUT/$PHP_DB.$part" "$OUT/$RUST_DB.$part" >/dev/null; then
    echo "identical: $part ($(wc -l < "$OUT/$PHP_DB.$part") lines)"
  else
    echo "DIFFERENT: $part"; diff "$OUT/$PHP_DB.$part" "$OUT/$RUST_DB.$part" | head -20; status=1
  fi
done

pending=$(DB_DATABASE=$RUST_DB php artisan migrate:status 2>/dev/null | grep -c Pending || true)
ran=$(DB_DATABASE=$RUST_DB php artisan migrate:status 2>/dev/null | grep -c Ran || true)
echo "migrate:status on the Rust-loaded database: $ran ran, $pending pending"
[ "$pending" = 0 ] && [ "$ran" = 276 ] || status=1
DB_DATABASE=$RUST_DB php artisan migrate --pretend --force 2>/dev/null | grep -q "Nothing to migrate" &&
  echo "migrate --pretend: Nothing to migrate" || status=1

for db in $PHP_DB $RUST_DB; do mysql "${CONNECT[@]}" -e "DROP DATABASE $db"; done
rm -r "$OUT"
exit $status
