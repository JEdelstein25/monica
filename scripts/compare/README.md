# Comparison harness

Replays request cases against the PHP app (http://php.localhost:8000) and the Rust app
(http://rust.localhost:8080) and diffs their responses. Sections add cases under
`rust/tests/compare/cases/<section>/`; the harness code stays here.

```shell
amp orb services ensure                                   # MySQL, Redis and both apps
scripts/compare/run.sh                                    # every case
scripts/compare/run.sh --case api/get-api-unauthenticated # one case
scripts/compare/run.sh --case api                         # every case in a directory
```

It prints `PASS` or `FAIL` per case with a diff per difference, then a summary, and exits
1 on any mismatch (2 when it cannot start). `COMPARE_PHP_URL` and `COMPARE_RUST_URL`
override the two base URLs.

## What a run does

1. Loads `scripts/legacy/reference.sql` into `monica` and flushes Redis. Before each request
   it checksums every table and reloads the snapshot only if something changed, so a write
   on PHP never leaks into the Rust request. `--no-reset` skips this.
2. Sends the case to each app with its own cookie jar. For `auth = "session"` it signs in
   through each app's `/login` form as the case's user, with that app's `XSRF-TOKEN`.
   Never share a cookie jar between the apps: laravel-rust stores sessions as JSON and PHP
   stores them serialized (#154). Non-GET web requests get the app's own `X-XSRF-TOKEN`.
3. Compares the status, the headers in `compare_headers` (default `Content-Type` and
   `Location`), and the body. JSON is compared structurally, with key order ignored. HTML
   and text are compared after whitespace is collapsed, with one tag per line.

## Case format

One TOML file per request. The file's path under `cases/`, without `.toml`, is its name.

```toml
description = "Unauthenticated GET /api asking for JSON"
method = "GET"
path = "/api"                 # with the query string
auth = "none"                 # none (default), session or token
user = "admin@admin.com"      # with session or token: admin@admin.com or blank@blank.com
json = { first_name = "Ann" } # or form = { ... }, or body = "raw text"
compare_headers = ["Content-Type", "Location", "Set-Cookie"]  # replaces the default list
ignore = ["data.*.updated_at", "**.created_at"]               # JSON paths to blank out
ignore_headers = ["Location"]                                 # drop from compare_headers
replace = [{ pattern = '"id":\s*\d+', with = '"id":0' }]      # regex on the body, both sides

[headers]
Accept = "application/json"
```

`auth = "token"` sends a Passport personal access token for the user, which PHP mints in
the shared database (`createToken`). Both apps share the database and the Passport key pair,
so the same kind of token works on Rust once section #8's guard (#139) lands.

## Normalization

The default is strict: nothing in a body is ignored unless the case names it.

Always normalized, because the values differ by design:
- each app's base URL becomes `{base}` in the body and headers;
- CSRF tokens in `<meta name="csrf-token">` and `<input name="_token">`;
- the session, `XSRF-TOKEN`, `remember_*` and `laravel_token` cookies, which never appear
  in a `Set-Cookie` comparison. Other cookies are compared by name and attributes, not value;
- `Content-Type` case and spacing around `;`.

Per case:
- `ignore` takes dotted JSON paths: `*` matches one key or list index and `**` any depth.
  Name timestamps here when a write sets `created_at` or `updated_at` (reference.sql fixes
  every seeded timestamp at 2026-01-01 00:00:00 UTC, but writes use the real clock);
- `replace` takes regexes applied to both bodies, for values such as hashids, which differ
  between orbs (`HASH_SALT` is random per orb). Never commit expected hashids.

## Recording cases

`record.py` is a logging proxy in front of the PHP app that writes one case per request:

```shell
scripts/compare/record.py --out rust/tests/compare/cases/contacts --user admin@admin.com
```

Browse or curl http://localhost:8001 (`--port`) as you would the PHP app. Cookie, CSRF and
`Authorization` headers are not recorded; a request that carried a PHP session cookie
becomes `auth = "session"` and one with a bearer token `auth = "token"`, both as `--user`.
Static assets are skipped. Review each file before committing it: trim headers, add
`ignore` rules, and give it a descriptive name.
