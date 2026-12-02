# vObject golden fixtures

`tests/vobject.rs` checks that `monica_dav::vobject` reads and writes these files byte for byte as sabre/vobject 4.5.4 (the version in `composer.lock`) does. DAV ETags are the sha1 of the serialized text, so any difference would change every ETag.

- `input/stub-*`: the vCard stubs in `tests/stubs` and `tests/Unit/Services/DavClient/Utils/Model`.
- `input/captured-*`: every document the PHP tests serialized: `tests/Unit/Services/VCard` (ExportVCardTest and the others), `tests/Api/DAV`, `tests/Unit/Services/DavClient` and `tests/Unit/Models/ImportJobTest.php`.
- `input/edge-*`: hand-written cases for folding, UTF-8, vCard 2.1 charsets and quoted-printable, groups, parameter quoting, invalid lines, and the errors sabre raises.
- `expected/<input>`: `Reader::read($input, OPTION_FORGIVING + OPTION_IGNORE_INVALID_LINES)->serialize()`, or `!error parse|invalid-data|php` when sabre throws.
- `expected/<input>.split`: the vCards that `Splitter\VCard` returns, serialized one after the other, then the error if it threw.
- `expected/build-*`: documents built the way ExportVCard, ExportTask and ExportVCalendar build them, in `$builds` in `generate.php` and in the Rust test.

## Regenerating

From the repository root, with the legacy PHP app installed (`scripts/legacy/install.sh`) and its test database loaded (`scripts/legacy/bootstrap-db.sh`):

```shell
rm -f /tmp/vobject-capture.log
for t in tests/Unit/Services/VCard tests/Api/DAV tests/Unit/Services/DavClient tests/Unit/Models/ImportJobTest.php; do
  VOBJECT_CAPTURE=/tmp/vobject-capture.log vendor/bin/phpunit --bootstrap rust/dav/tests/fixtures/vobject/capture.php "$t"
done
php rust/dav/tests/fixtures/vobject/generate.php /tmp/vobject-capture.log
```

`capture.php` loads a copy of `Sabre\VObject\Component` whose `serialize()` also appends each document to the log. Without a log argument, `generate.php` keeps the `captured-*` inputs and only rewrites `expected/`.

Use `/usr/bin/php` (8.2), not another PHP on PATH; see `scripts/legacy/README.md`.
