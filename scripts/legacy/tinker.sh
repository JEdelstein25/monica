#!/usr/bin/env bash
# php artisan tinker against the legacy baseline database (monica) with the shared env.
# One-off checks: scripts/legacy/tinker.sh --execute 'echo App\Models\User\User::count();'
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT"
[ -f .env ] || php scripts/legacy/write-env.php .env
exec php artisan tinker "$@"
