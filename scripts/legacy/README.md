# Legacy Monica 4.x runtime

Runs the PHP app in an orb against the dev services from `.agents/setup` and
`.amp/services.yaml` (MySQL 8.4, Redis, Mailpit, MinIO, geo-fake), with the shared
secrets from `.amp/env/shared.env`.

| Command | What it does |
| --- | --- |
| `scripts/legacy/install.sh` | PHP 8.2 with Monica's extensions, Composer, `vendor/`, and the Vue 2 assets built with a private Node 20 in `/opt/node20`. `.agents/setup.d/20-legacy-php.sh` runs it during setup. |
| `scripts/legacy/bootstrap-db.sh` | Writes `.env`, rebuilds `monica` the way CI does (database.test.sql, migrate, db:seed, passport), writes `reference.sql`, and loads that snapshot into `monica_test`. |
| `scripts/legacy/serve.sh` | `php artisan serve` on http://php.localhost:8000, session cookie `monica_php_session` (the `legacy-php` service). |
| `scripts/legacy/serve-https.sh` | Caddy on https://localhost:8443, proxying to :8000 (`legacy-https`). With `PORT=8444 UPSTREAM=127.0.0.1:8080` it fronts the Rust app (`rust-https`). Only WebAuthn needs it (see below). |
| `scripts/legacy/tinker.sh --execute '...'` | Runs tinker against `monica` with the shared env. |
| `vendor/bin/phpunit --testsuite Api` | PHPUnit against `monica_test`. |

## PHP version

The scripts use PHP 8.2, not the 8.1 in `.tool-versions`. `composer.lock` pins
packages that need PHP 8.2 or newer (lcobucci/clock 3.2.0, symfony/* v7.0.7), and
Monica's CI runs 8.2.

## Reference data

`reference.sql` is the seeded baseline that the Rust app and the comparison harness
start from. It holds two users, admin@admin.com/admin0 and blank@blank.com/blank0,
plus a Passport personal access client. Regenerating it gives the same bytes:
artisan runs under `faketime` at `LEGACY_EPOCH` (2026-01-01 00:00:00 UTC), and
`normalize.php` replaces the random password salts, account API keys and OAuth client
secrets with fixed values. The file holds none of the shared secrets.

## Geolocation

PHP calls its geolocation providers by hard-coded URL. `geo-hosts.sh` maps
api.ipdata.co, api.ipstack.com, ipinfo.io, www.geoplugin.net and geoip.maxmind.com
to 127.0.0.1 in `/etc/hosts`, where geo-fake answers them. It also trusts the
mkcert CA in the system bundle, which PHP's curl and openssl read
(`/usr/lib/ssl/cert.pem` points to it), and in Chromium's NSS store. Because of the
mapping, no geolocation lookup leaves the orb. A host that geo-fake does not serve
fails to connect, and the app falls back to null values. `IPDATA_TOKEN` is a dummy
value, so `CreateUser` takes the ipdata branch.

## WebAuthn

asbiin/laravel-webauthn takes the relying party ID from the request host
(`WebauthnServiceProvider`, `$app->make('request')->host()`), not from `APP_URL`, so
open the app as `localhost`, never as `127.0.0.1`. Over http://localhost:8000 the
browser does create the credential, but web-auth/webauthn-lib 4.8 then rejects it
with "Invalid scheme. HTTPS required.". The package never whitelists localhost
through `setSecuredRelyingPartyId`, so register keys through
https://localhost:8443 instead. Its sessions are separate from
http://php.localhost:8000's, because that is another host.
