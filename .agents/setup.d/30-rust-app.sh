#!/usr/bin/env bash
# Prepares the Rust app for the rust-app service in .amp/services.yaml: the frontend's
# node_modules and its Vite build in rust/public/build, and the monica binary, so the
# snapshot holds a warm target/ and the service starts without a full build.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
cd "$ROOT/rust"
if [[ -f package-lock.json ]]; then
  # npm ci deletes node_modules first, so run it only when the lockfile changed.
  if ! cmp -s package-lock.json node_modules/.package-lock-ci.json; then
    npm ci --no-audit --no-fund
    cp package-lock.json node_modules/.package-lock-ci.json
  fi
  npm run build
fi
cargo build --locked -p monica-app --bin monica
