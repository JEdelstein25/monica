#!/usr/bin/env bash
# HTTPS front for the legacy app at https://localhost:8443 (Caddy -> serve.sh on 8000).
#
# Needed for WebAuthn only: web-auth/webauthn-lib 4.8 rejects any origin that is not
# https ("Invalid scheme. HTTPS required.") unless the app whitelists the RP ID, and
# asbiin/laravel-webauthn 4.4 never does, so registering a key over
# http://localhost:8000 fails on the server even though the browser accepts it.
# Caddy sends X-Forwarded-Proto, which Laravel trusts from 127.0.0.1
# (APP_TRUSTED_PROXIES), so asset URLs come out https. The relying party ID is the
# request host, so open it as localhost, not 127.0.0.1. Sessions are shared with
# http://localhost:8000, because cookies ignore the port.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
TLS="$HOME/.local/share/monica-legacy/tls"
mkdir -p "$TLS"
if [ ! -f "$TLS/localhost.pem" ]; then
  command -v mkcert >/dev/null || { echo "serve-https: mkcert not found (task #12 installs it)" >&2; exit 1; }
  mkcert -cert-file "$TLS/localhost.pem" -key-file "$TLS/localhost-key.pem" localhost 127.0.0.1 >/dev/null 2>&1
fi
"$ROOT/scripts/legacy/geo-hosts.sh"
cat > "$TLS/Caddyfile" <<EOF
{
	auto_https disable_redirects
	admin off
}
https://localhost:${PORT:-8443} {
	tls $TLS/localhost.pem $TLS/localhost-key.pem
	reverse_proxy 127.0.0.1:8000
}
EOF
exec caddy run --config "$TLS/Caddyfile" --adapter caddyfile
