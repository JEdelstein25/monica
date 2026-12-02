#!/usr/bin/env bash
# Replays the cases under rust/tests/compare/cases against the PHP app (http://php.localhost:8000)
# and the Rust app (http://rust.localhost:8080) and diffs the responses. Exits 1 on any mismatch.
#
#   scripts/compare/run.sh                                  every case
#   scripts/compare/run.sh --case api/get-api-unauthenticated
#   scripts/compare/run.sh --case api                       every case in a directory
#
# Needs both apps and MySQL running (amp orb services ensure). scripts/compare/README.md has
# the case format.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
set -a
# shellcheck source=/dev/null
. "$ROOT/.amp/env/shared.env"
set +a
exec python3 "$ROOT/scripts/compare/compare.py" "$@"
