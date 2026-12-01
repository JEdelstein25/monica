#!/usr/bin/env bash
# Legacy Monica 4.x runtime (task #13): PHP 8.1, Composer, vendor/, and the
# /etc/hosts + CA wiring that points PHP's hard-coded geolocation hosts at geo-fake.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
"$ROOT/scripts/legacy/install.sh"
"$ROOT/scripts/legacy/geo-hosts.sh"
