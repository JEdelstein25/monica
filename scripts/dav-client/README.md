# Scripted CardDAV/CalDAV client

The migration checks DAV with this client, not with devices. `client.py` runs one fixed
session against a base URL and a personal access token, and writes a normalized
transcript. Running it against PHP and against Rust on the same seeded data and diffing
the two transcripts compares the servers.

| Command | What it does |
| --- | --- |
| `scripts/dav-client/run-legacy.sh [out]` | Resets `monica` (`scripts/legacy/bootstrap-db.sh`), seeds `seed.php`, mints a token for admin@admin.com, serves PHP with `DAV_ENABLED=true` on `DAV_PORT` (8001), and writes the transcript, by default to `baseline/php.txt`. |
| `python3 scripts/dav-client/client.py --base-url URL --user EMAIL --token-file FILE --out FILE` | Runs the session against any server that has `seed.php`'s data. |

`baseline/php.txt` is the committed PHP baseline. Running `run-legacy.sh` gives the same
bytes every time. It needs the dev services (`amp orb services ensure`).

## Session

1. `.well-known/carddav` and `.well-known/caldav`, then PROPFIND of `/dav/`, the principal,
   and the address book and calendar homes.
2. An initial sync-collection on contacts, birthdays and tasks, then addressbook-multiget
   and calendar-multiget of every member, then a GET of every card and event.
3. PUT a new contact and a new task, PUT an edited contact (Alan Turing), and DELETE one
   contact (Edsger Dijkstra) and one task.
4. An incremental sync-collection on each collection, using the tokens from step 2.
5. A final listing of each collection: PROPFIND at depth 1, a sync-collection without a
   token, and a GET of every member that is still present.

Auth is HTTP Basic with the user's email and the token as the password.

## Hashids

Contact hashids, such as `/people/h:…` in vCard `SOURCE` and in birthday and task URLs,
depend on `HASH_SALT` and `HASH_LENGTH`. `.agents/setup` draws a random salt per orb in
`.amp/env/shared.env`. So that the baseline is the same in every orb, `run-legacy.sh` pins
these values in the environment of the PHP processes it seeds and serves with. Process
environment wins over `.env`, and `shared.env` itself is left alone:

    HASH_SALT=monica-dav-client-baseline
    HASH_LENGTH=18

They are not secret. Run the Rust app with the same two values when you compare it with
the baseline. Hashids are compared as they are, not replaced by placeholders, so a hashid
mismatch shows up in the diff.

## Seed data

`seed.php` runs through tinker on the real clock, because MinIO rejects the avatar
upload in `CreateContact` when the clock is frozen (`faketime` gives `RequestTimeTooSkewed`).
It gives every UUID a fixed value, then sets `created_at`/`updated_at` on contacts,
special_dates and tasks to 2026-01-02 09:00:00 UTC with SQL, and deletes the synctoken
rows. The session's first sync-collection then mints the first token.

## Normalization

- Each step records the request line, the Depth and If-* headers it sent, the status, and
  the `Content-Type`, `ETag`, `Location` and `DAV` response headers.
- XML is sorted (responses by href, properties by name) and indented. Error bodies keep
  the exception and message, and drop Sabre's debug elements: version, file, line and
  stack trace.
- vCards and iCalendars are unfolded, including inside `address-data`/`calendar-data`,
  so line folding does not depend on the host name's length.
- Placeholders:
  - `{{BASE}}`: the base URL.
  - `{{HOST}}`: any other localhost URL.
  - `{{MTIME}}`: the avatar URL's cache-buster.
  - `{{SIG}}`: presigned-URL fields.
  - `{{NOW}}`: `yyyymmddThhmmssZ` stamps that fall within the session.
  - `{{sync-N}}`: sync tokens.
  - `{{etag-N}}`: ETags.
  - `{{uuid-N}}`: UUIDs the server generated. Seeded and client-chosen UUIDs stay as they are.
- `{{sync-N}}` and `{{etag-N}}` are numbered by first appearance, so a repeated value keeps
  its number. `{{uuid-N}}` is numbered by the content of the item it names, because random
  UUIDs sort differently on every run. Runs of item GETs are listed in that order too.
- The client waits until just after the second boundary that follows the next full second
  before each phase. Monica's sync tokens and `updated_at` have one-second resolution, so
  a change made in the same second as a token is not newer than the token. A
  sync-collection also mints its token before it re-exports the modified cards, and
  `ExportVCard` saves the contact. Starting at a boundary keeps both in the same second;
  otherwise the next sync mints an extra token. A real client never syncs that fast.

## What the PHP baseline shows

- A CardDAV PUT returns 201 or 204 with no ETag and `Content-Type: text/html`. The card is
  imported inside the request. A CalDAV task PUT returns an ETag.
- Birthdays and tasks never report deletions in sync-collection: `getDeletedObjects`
  returns an empty collection. A deleted task, or the birthday of a deleted contact, just
  disappears from later listings.
- Editing a contact's vCard gives its birthday event a new random UUID, so the event's
  href changes.
- A sync-collection without a token lists deleted contacts as 404 responses.
