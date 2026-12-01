#!/usr/bin/env bash
# Points the geolocation hosts that Monica's PHP code calls by hard-coded URL at
# the local geo-fake (task #12), without editing app code:
#   https://api.ipdata.co   RequestHelper::getIpData (used when IPDATA_TOKEN is set)
#   api.ipstack.com         RequestHelper::infos via ok/ipstack-client (IPSTACK_APIKEY)
#   http://ipinfo.io        stevebauman/location IpInfo fallback (config/location.php)
#   http://www.geoplugin.net stevebauman/location GeoPlugin fallback
#   geoip.maxmind.com       MaxMind web service fallback
# Every one of them resolves to 127.0.0.1, so no geolocation lookup leaves the orb:
# a host geo-fake does not serve fails to connect and the app falls back to nulls.
#
# Also trusts the mkcert CA that geo-fake's HTTPS certificate is issued by, by adding
# it to the system bundle (/etc/ssl/certs/ca-certificates.crt), which PHP's curl and
# openssl use on Debian, and to Chromium's NSS store. Set GEO_FAKE_CA to the CA file
# if mkcert is not on PATH.
# Idempotent; serve.sh runs it too, in case /etc/hosts is reset when an orb resumes.
set -euo pipefail
SUDO=""; [ "$(id -u)" -ne 0 ] && SUDO="sudo"

HOSTS="api.ipdata.co api.ipstack.com ipinfo.io www.geoplugin.net geoip.maxmind.com"
MARKER="# monica-legacy geo-fake"
if ! grep -qF "$MARKER" /etc/hosts; then
  echo "127.0.0.1 $HOSTS $MARKER" | $SUDO tee -a /etc/hosts >/dev/null
fi

ca="${GEO_FAKE_CA:-}"
if [ -z "$ca" ] && command -v mkcert >/dev/null 2>&1; then
  ca="$(mkcert -CAROOT)/rootCA.pem"
fi
if [ -n "$ca" ] && [ -f "$ca" ]; then
  dest=/usr/local/share/ca-certificates/monica-geo-fake.crt
  if ! cmp -s "$ca" "$dest" 2>/dev/null; then
    $SUDO install -m 0644 "$ca" "$dest"
    $SUDO update-ca-certificates >/dev/null 2>&1
  fi
  # Chromium reads its own NSS store, not the system bundle; trust the CA there too
  # so the orb's browser opens https://localhost:8443 (serve-https.sh).
  nssdb="$HOME/.pki/nssdb"
  if command -v certutil >/dev/null 2>&1; then
    [ -f "$nssdb/cert9.db" ] || { mkdir -p "$nssdb"; certutil -d "sql:$nssdb" -N --empty-password; }
    certutil -d "sql:$nssdb" -A -t "C,," -n monica-dev-ca -i "$ca"  # no-op if present
  fi
else
  echo "geo-hosts: no mkcert CA found yet (set GEO_FAKE_CA); HTTPS calls to geo-fake will fail TLS" >&2
fi
