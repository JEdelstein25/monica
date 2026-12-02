# Monica on Laravel Rust

This directory is a Cargo workspace on `laravel-rust` 0.1.x (Rust 1.99, pinned in `rust-toolchain.toml`). The crate's library is named `laravel`, and its guides ship with the crate under `~/.cargo/registry/src/*/laravel-rust-0.1.*/docs/`. Read them instead of guessing from Laravel PHP.

## Layout

| Path | Crate | Owner |
| --- | --- | --- |
| `app/` | `monica-app` (library `app`, binary `monica`): boots the framework and calls every section's `configure` and `register` | section #1 |
| `core/` | `monica-core`: shared types, the `Configure` and `Register` signatures, `schedule::ScheduledEntries`, and the scheduled-entry `gate` | core section (#2) |
| `frontend/`, `auth/`, `api/`, `contacts/`, `activity/`, `reminders/`, `dav/`, `settings/` | `monica-<section>` | that section |

`app` calls the sections in this order: core, frontend, auth, api, contacts, activity, reminders, dav, settings. While it builds the application it loads each section's config sections and then calls that section's `configure`; later, when the application registers its services, it calls every section's `register`.

## Only touch your own crate

Only section #1 edits `app/`, the workspace `Cargo.toml`, `rust-toolchain.toml`, and `.cargo/`. A section adds code to its own crate and dependencies to its own crate's `Cargo.toml` (shared ones as `name.workspace = true` when the workspace already lists them). If you need something in `app/` or the workspace, ask section #1.

## Adding to a section

Almost everything goes through the section's `register(app: &mut Registrar, schedule: &mut ScheduledEntries)`. `Registrar` is the same builder a Laravel Rust service provider gets (see `docs/packages.md`):

```rust
use laravel::container::Registrar;
use monica_core::schedule::ScheduledEntries;

pub fn register(app: &mut Registrar, schedule: &mut ScheduledEntries) {
    // Routes: `web` has sessions and CSRF; `api` routes are stateless and prefixed with /api.
    app.routing().api(|route| {
        route.get("/contacts", handlers::contacts::index);
    });

    // Services and console commands.
    app.singleton(async |_| Ok(MyService::new()));
    app.commands().add::<MyCommand>();

    // Scheduled entries: PHP's command name, "* * * * *" (the gate decides how often it runs), and an async job.
    schedule.add("send:reminders", "* * * * *", send_reminders);
}
```

Add scheduled work only through `schedule.add`, never `app.schedule()`: `app` passes every entry through `monica_core::schedule::gate`, where the CronEvent `last_run` gate lives, and `app.schedule()` would skip it. Do not use `#[schedule::tasks]` either, for the same reason.

Name each entry with the PHP command it replaces (`send:reminders`, `send:stay_in_touch`, `monica:davclients`, as in `app/Console/Kernel.php`). The gate keys the shared `crons` row on that name, so a different name would let both apps run the same job in the same hour. Register every entry with `"* * * * *"`: the gate runs it only when its period is due, taking the period from `monica_core::schedule::Frequency::of` (copied from `Kernel.php`; `send:reminders` is hourly). The framework's scheduler doesn't catch up on missed minutes, so an entry that fired only at minute 0 would skip a period after downtime that spans it.

## Config sections

`app` discovers config in every section crate, in the order above, so a section never edits `app/` for config. Put a section's config in its own crate under `src/config/` (declare it with `mod config;` in `src/lib.rs`), as either kind the framework guides describe (`docs/configuration.md`):

- a struct that derives `laravel::config::Section`, whose fields name the environment variables they read (`#[env("MONICA_DAV_ENABLED", default = true)]`), for the section's own settings;
- a `#[config::section]` function that returns one of the framework's sections, such as `Database` or `Cache`, built from `X::from_env(env)` and changed.

Read either with `app.config().section::<T>()`. Each section's discovered config loads just before its `configure`, so a section's `with_config` can change its own config with `config.section_mut::<T>()`. Two `#[config::section]` functions that return the same framework section replace each other in section order, so a change to a framework section that several sections share, such as a mailer entry, belongs in `with_config` instead.

## Builder config: `configure`

A few settings exist only on the `ApplicationBuilder`, not on `Registrar`: the session guard (`with_auth`) and config changes such as mailer entries (`with_config`). Set those in the section's `configure(app: ApplicationBuilder) -> ApplicationBuilder`, which receives the builder and returns it. Every builder method takes `self` and appends, so chain calls and return the result; never start a new builder with `Application::configure()`.

```rust
use laravel::foundation::ApplicationBuilder;
use laravel::model;

pub fn configure(app: ApplicationBuilder) -> ApplicationBuilder {
    app.with_auth(|auth, _| {
        // The one session guard. A second `auth.session::<..>()` anywhere panics at startup,
        // so only the auth section sets it; other user types use a `RequestGuard` in `register`.
        auth.session::<model::Users<User>>();
    })
}
```

A mailer has two halves: a mailer entry in the config (`with_config`) and the transport driver it names (`app.mail().extend(..)`, in `register` or a `with_services` in `configure`). Without the driver the app refuses to start with "mailer `x` uses driver `x`, which isn't registered". `monica_core::mail::configure` is the example: it adds the `smtp` mailer both ways in one call, and core's `configure` is where it belongs. Other sections send mail with `laravel::mail` and never add a mailer of their own.

A guard's `UserProvider` is resolved from the container too, so register it in `register` (with `app.singleton(..)` or `app.instance(..)`) unless it is `model::Users`. Everything else, including routes, services, and middleware groups, stays in `register`. `app/tests/boot.rs` has a working example of a guard, a mailer entry, and a config section.

## Running

The app answers health checks at `/up`. Run the scheduler with `cargo run -p monica-app -- schedule:work` (or `schedule:run` from cron) and list entries with `schedule:list`.

## Running both apps

In an orb, `amp orb services ensure` starts both apps against the same `monica` database (the root AGENTS.md lists every service):

| App | URL | Service | Session cookie |
| --- | --- | --- | --- |
| PHP (legacy) | http://php.localhost:8000 | `legacy-php` (`scripts/legacy/serve.sh`) | `monica_php_session` |
| Rust | http://rust.localhost:8080 (health `/up`) | `rust-app` (builds, then runs `target/debug/monica`) | `monica_rust_session` |

`rust-app` runs from `rust/` with `../.amp/env/shared.env` loaded, plus `APP_URL`, `SESSION_COOKIE`, `SERVER_PORT=8080` and `MAIL_MAILER=log` (until `app/` registers `monica_core::mail`'s smtp mailer, #163). Setup builds the frontend into `public/build` once; run `npm run build` in `rust/` after changing it. A `rust/.env` is optional; process variables win over it. After changing Rust code, run `amp orb service restart rust-app`. Both apps also have portals, for people to look at. Portals are other hosts, so never use them for cookie or WebAuthn checks.

Use the two hosts for daily work and for the comparison harness. Each app runs on its own host because laravel-rust always names its CSRF cookie `XSRF-TOKEN`, and cookies ignore the port. Sessions never carry over between the apps either: laravel-rust stores session payloads as JSON and PHP stores them serialized (#154). So sign in on each app separately, ideally in a separate browser context per app. `.agents/resume` maps both names to 127.0.0.1, so curl resolves them too. Chromium treats `*.localhost` as loopback and a secure context.

### The cross-app WebAuthn check

A WebAuthn credential belongs to its relying party ID, which is the host without the port. Both apps take the ID from the request host and the name from `APP_NAME` (Monica). So the check that a key registered on PHP authenticates on Rust (section #4, #26) opens both apps on `localhost`. WebAuthn also needs HTTPS: webauthn-lib 4.8 rejects http://localhost with "Invalid scheme. HTTPS required.". Use these two:

- PHP: https://localhost:8443 (`legacy-https`)
- Rust: https://localhost:8444 (`rust-https`)

Both are Caddy (`scripts/legacy/serve-https.sh`) with a certificate from the mkcert CA, which setup installs in the system and Chromium trust stores. Open them as `localhost`, never `127.0.0.1`. On localhost both apps share the `XSRF-TOKEN` cookie, so load a page from an app before each POST to that app. Their session cookies keep different names. Use one CDP virtual authenticator for both origins, for example `WebAuthn.addVirtualAuthenticator` with `protocol: "ctap2"`, `hasResidentKey: true`, `hasUserVerification: true`, `isUserVerified: true` and `automaticPresenceSimulation: true`.

Caddy sends `X-Forwarded-Proto: https`. PHP trusts it from 127.0.0.1. The Rust app ignores it until `app/` trusts 127.0.0.1 as a proxy (`middleware.trust_proxies`), so until then Rust sees its requests as `http://localhost:8444`. Ask section #1 for that before checking WebAuthn origins on Rust.

## Checks

Run from `rust/`:

```shell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace
```

Copy `.env.example` to `.env` for local runs; tests run without one.
