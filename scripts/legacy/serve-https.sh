#!/usr/bin/env bash
# HTTPS front on https://localhost:$PORT (Caddy -> http://$UPSTREAM). With no settings
# it fronts the legacy app: https://localhost:8443 -> serve.sh on 127.0.0.1:8000. The
# rust-https service in .amp/services.yaml runs it with PORT=8444 UPSTREAM=127.0.0.1:8080
# for the Rust app.
#
# Needed for WebAuthn only: web-auth/webauthn-lib 4.8 rejects any origin that is not
# https ("Invalid scheme. HTTPS required.") unless the app whitelists the RP ID, and
# asbiin/laravel-webauthn 4.4 never does, so registering a key over
# http://localhost:8000 fails on the server even though the browser accepts it.
# Caddy keeps the Host header and sends X-Forwarded-Proto, which Laravel trusts from
# 127.0.0.1 (APP_TRUSTED_PROXIES), so asset URLs come out https. The relying party ID is
# the request host, so open it as localhost, not 127.0.0.1. Both HTTPS fronts share the
# host localhost, and so its cookies, because cookies ignore the port.
set -euo pipefail
ROOT="$(cd "$(dirname "${BASH_SOURCE[0]}")/../.." && pwd)"
port="${PORT:-8443}"
upstream="${UPSTREAM:-127.0.0.1:8000}"
TLS="$HOME/.local/share/monica-legacy/tls"
mkdir -p "$TLS"
if [ ! -f "$TLS/localhost.pem" ]; then
  command -v mkcert >/dev/null || { echo "serve-https: mkcert not found (task #12 installs it)" >&2; exit 1; }
  mkcert -cert-file "$TLS/localhost.pem" -key-file "$TLS/localhost-key.pem" localhost 127.0.0.1 >/dev/null 2>&1
fi
"$ROOT/scripts/legacy/geo-hosts.sh"
cat > "$TLS/Caddyfile-$port" <<EOF
{
	auto_https disable_redirects
	admin off
}
https://localhost:$port {
	tls $TLS/localhost.pem $TLS/localhost-key.pem
	reverse_proxy $upstream
}
EOF
exec caddy run --config "$TLS/Caddyfile-$port" --adapter caddyfile
