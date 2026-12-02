## Migration

Migration Tracker: https://monica-migration--amp.onamp.dev

This repository is being migrated: Monica 4.x, a Laravel 9 PHP app, to Laravel Rust (the `laravel-rust` crate, beta). Agents work on the migration through the code-migration plugin. The Migration Tracker at https://monica-migration--amp.onamp.dev is the shared record: the brief, the sections, their issues, the decisions, and the dashboard people watch. Read it with `migration_state` at the start of every turn, because people and other threads change it.

### Threads

- The Space directs the migration. It starts the lead and the section leads, and shows their posts to people.
- The lead (`code-migration:lead`) owns the brief, the sections, the dependencies between sections, and the decisions that span them.
- A section lead (`code-migration:section`) owns one section: it plans the section's issues and starts one worker per issue with `create_thread`.
- A worker (`code-migration:worker`) does one issue and starts no threads.
- Threads that build the environments the two systems are compared on load `code-migration:environments`.

Load the skill your first message names before you do anything else.

### Rules for every thread

- Report to the thread that started you with `send_thread_message`. Also record status, results, and findings in the tracker, because people follow the migration on its dashboard.
- Ask people with `migration_ask`, which records the answer in the tracker and shows `body` with the question: `when: "now"` when the answer changes your next step and someone is likely watching, otherwise `when: "later"` with a `defaultAnswer`, and keep working on the default. Put the evidence and your recommendation in `body`. The one exception is the lead's intake, split, and execution questions, which its skill asks together with `ask_user_choice`.
- The "Services and dev instances" note on the migration says where each dev service runs. Ask the lead instead of changing a placement yourself.
- Credentials come from Amp secrets and never go into the tracker, a commit, or a report.

### Environment

A new orb runs `.agents/setup` (toolchains, MySQL 8.4 and the other dev services, PHP 8.2 with `vendor/`, a warm `cargo build` of the Rust app, the reference snapshot loaded into `monica` on first run). Then `amp orb services ensure` starts everything in `.amp/services.yaml`. Both apps read `.amp/env/shared.env`, which setup generates once and git ignores, and both use the same `monica` database.

| Service | Port | What |
| --- | --- | --- |
| mysql | 3306 | MySQL 8.4: `monica` (both apps) and `monica_test` (PHPUnit); user and password `monica` |
| redis | 6379 | Redis |
| mailpit | 1025, 8025 | SMTP, and the web UI and API at http://127.0.0.1:8025 |
| minio | 9000, 9001 | S3 bucket `monica`, console on 9001 |
| stripe-mock | 12111 | Stripe API fake |
| geo-fake | 8089 (80, 443) | Geolocation fake |
| legacy-php | 8000 | PHP app at http://php.localhost:8000 (portal) |
| rust-app | 8080 | Rust app at http://rust.localhost:8080, health at `/up` (portal) |
| legacy-https | 8443 | https://localhost:8443, Caddy in front of PHP, for WebAuthn only |
| rust-https | 8444 | https://localhost:8444, Caddy in front of Rust, for WebAuthn only |

`.agents/resume` maps php.localhost and rust.localhost to 127.0.0.1 in `/etc/hosts`. Seeded users: admin@admin.com / admin0 and blank@blank.com / blank0. Restart an app after a change with `amp orb service restart legacy-php` or `amp orb service restart rust-app` (which rebuilds first). rust/AGENTS.md says why the apps use separate hosts and how to run the cross-app WebAuthn check.

Legacy commands (scripts/legacy/README.md has the details):

| Command | What it does |
| --- | --- |
| `scripts/legacy/install.sh` | PHP 8.2, Composer, `vendor/` and the built assets (setup runs it) |
| `scripts/legacy/bootstrap-db.sh` | Rebuilds `monica` and `monica_test` from migrations and seeders and rewrites `scripts/legacy/reference.sql` |
| `scripts/legacy/serve.sh` | The legacy-php service: `php artisan serve` on http://php.localhost:8000 |
| `scripts/legacy/serve-https.sh` | The HTTPS fronts: https://localhost:8443 to :8000, or `PORT=8444 UPSTREAM=127.0.0.1:8080` for Rust |
| `scripts/legacy/tinker.sh --execute '...'` | Tinker against `monica` |
| `vendor/bin/phpunit --testsuite Api` | PHPUnit against `monica_test` |
| `scripts/dav-client/run-legacy.sh [out]` | Resets `monica`, seeds DAV data, serves PHP with `DAV_ENABLED=true` on port 8001, and writes the scripted CardDAV/CalDAV client's transcript (default `scripts/dav-client/baseline/php.txt`; scripts/dav-client/README.md) |

Rust commands run in `rust/` (rust/AGENTS.md): `cargo build --workspace`, `cargo test --workspace`, `cargo clippy --workspace --all-targets -- -D warnings`.
