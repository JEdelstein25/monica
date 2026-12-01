#!/usr/bin/env bash
# Serves the legacy Monica app at http://php.localhost:8000 (the legacy-php service runs
# this). The Rust app runs on rust.localhost, so the two never share cookies; each also
# names its session cookie differently. .agents/setup loads the reference snapshot.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
"$ROOT/scripts/legacy/geo-hosts.sh"
[ -f .env ] || php scripts/legacy/write-env.php .env
export APP_URL=http://php.localhost:8000 SESSION_COOKIE=monica_php_session
exec php artisan serve --host=127.0.0.1 --port="${PORT:-8000}" --no-reload
