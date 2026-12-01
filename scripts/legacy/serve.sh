#!/usr/bin/env bash
# Serves the legacy Monica app at http://localhost:8000 (the services entry runs this).
# Run scripts/legacy/bootstrap-db.sh once first to build the database.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
"$ROOT/scripts/legacy/geo-hosts.sh"
[ -f .env ] || php scripts/legacy/write-env.php .env
export APP_URL=http://localhost:8000
exec php artisan serve --host=127.0.0.1 --port="${PORT:-8000}" --no-reload
