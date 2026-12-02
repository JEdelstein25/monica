#!/usr/bin/env bash
# Runs the scripted DAV session against the legacy PHP app on a freshly reset database.
#   scripts/dav-client/run-legacy.sh [transcript]   (default: scripts/dav-client/baseline/php.txt)
# Rebuilds monica from reference.sql (bootstrap-db.sh), seeds seed.php, mints a personal
# access token for admin@admin.com, serves PHP with DAV_ENABLED=true on DAV_PORT (8001,
# so it does not clash with a legacy-php service on 8000), and runs client.py.
# Needs the dev services (amp orb services ensure).
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
HERE="$ROOT/scripts/dav-client"
OUT="${1:-$HERE/baseline/php.txt}"
PORT="${DAV_PORT:-8001}"
cd "$ROOT"

"$ROOT/scripts/legacy/bootstrap-db.sh" >/dev/null
# Contact hashids appear in vCard SOURCE and event URLs. .agents/setup draws a random
# HASH_SALT per orb, so pin the salt and length for this run; process env wins over
# .env in Laravel. Not a secret: the Rust app must use the same values for #98.
export HASH_SALT=monica-dav-client-baseline HASH_LENGTH=18
# The DAV routes are rate limited per user in the Redis cache; start each run fresh.
php artisan cache:clear -q
"$ROOT/scripts/legacy/tinker.sh" --execute "require '$HERE/seed.php';"

TOKEN_FILE="$(mktemp)"
# artisan serve forks php -S, so the server runs in its own process group and the
# whole group is stopped on exit.
trap 'rm -f "$TOKEN_FILE"; [ -n "${SERVER:-}" ] && kill -- "-$SERVER" 2>/dev/null || true' EXIT
"$ROOT/scripts/legacy/tinker.sh" --execute \
  "echo App\Models\User\User::where('email', 'admin@admin.com')->firstOrFail()->createToken('dav-client')->accessToken;" \
  | tail -1 > "$TOKEN_FILE"

DAV_ENABLED=true PORT="$PORT" setsid "$ROOT/scripts/legacy/serve.sh" >/tmp/dav-client-php.log 2>&1 &
SERVER=$!
for _ in $(seq 50); do
  curl -s -o /dev/null "http://localhost:$PORT/" && break
  sleep 0.2
done

mkdir -p "$(dirname "$OUT")"
python3 "$HERE/client.py" --base-url "http://localhost:$PORT" --user admin@admin.com \
  --token-file "$TOKEN_FILE" --out "$OUT"
