# Monica on Laravel Rust

This directory is a Cargo workspace on `laravel-rust` 0.1.x (Rust 1.99, pinned in `rust-toolchain.toml`). The crate's library is named `laravel`, and its guides ship with the crate under `~/.cargo/registry/src/*/laravel-rust-0.1.*/docs/`. Read them instead of guessing from Laravel PHP.

## Layout

| Path | Crate | Owner |
| --- | --- | --- |
| `app/` | `monica-app` (library `app`, binary `monica`): boots the framework and calls every section's `register` | section #1 |
| `core/` | `monica-core`: shared types, the `Register` signature, `schedule::ScheduledEntries`, and the scheduled-entry `gate` | core section (#2) |
| `frontend/`, `auth/`, `api/`, `contacts/`, `activity/`, `reminders/`, `dav/`, `settings/` | `monica-<section>` | that section |

`app` calls the sections in this order: core, frontend, auth, api, contacts, activity, reminders, dav, settings.

## Only touch your own crate

Only section #1 edits `app/`, the workspace `Cargo.toml`, `rust-toolchain.toml`, and `.cargo/`. A section adds code to its own crate and dependencies to its own crate's `Cargo.toml` (shared ones as `name.workspace = true` when the workspace already lists them). If you need something in `app/` or the workspace, ask section #1.

## Adding to a section

Everything goes through the section's `register(app: &mut Registrar, schedule: &mut ScheduledEntries)`. `Registrar` is the same builder a Laravel Rust service provider gets (see `docs/packages.md`):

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

    // Scheduled entries: PHP's command name, a five-field cron frequency (UTC), and an async job.
    schedule.add("send:reminders", "0 * * * *", send_reminders);
}
```

Add scheduled work only through `schedule.add`, never `app.schedule()`: `app` passes every entry through `monica_core::schedule::gate`, where the CronEvent `last_run` gate lives, and `app.schedule()` would skip it. Do not use `#[schedule::tasks]` either, for the same reason.

Name each entry with the PHP command it replaces (`send:reminders`, `send:stay_in_touch`, `monica:davclients`, as in `app/Console/Kernel.php`). The gate keys the shared `crons` row on that name, so a different name would let both apps run the same job in the same hour.

The app answers health checks at `/up`. Run the scheduler with `cargo run -p monica-app -- schedule:work` (or `schedule:run` from cron) and list entries with `schedule:list`.

## Checks

Run from `rust/`:

```shell
cargo fmt --check
cargo clippy --workspace --all-targets -- -D warnings
cargo build --workspace
cargo test --workspace
```

Copy `.env.example` to `.env` for local runs; tests run without one.
