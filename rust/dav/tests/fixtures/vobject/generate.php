<?php

// Regenerates the golden files in expected/ from sabre/vobject. See README.md.
//
//   php rust/dav/tests/fixtures/vobject/generate.php [capture.log]
//
// With a capture log (from capture.php), the captured documents replace input/captured-*.

declare(strict_types=1);

use Sabre\VObject\Component\VCalendar;
use Sabre\VObject\Component\VCard;
use Sabre\VObject\InvalidDataException;
use Sabre\VObject\ParseException;
use Sabre\VObject\Reader;
use Sabre\VObject\Splitter\VCard as VCardSplitter;

$root = dirname(__DIR__, 5);
require $root.'/vendor/autoload.php';

// Like Laravel: warnings and notices become exceptions, deprecations are ignored.
error_reporting(E_ALL);
set_error_handler(function (int $level, string $message, string $file = '', int $line = 0): bool {
    if ($level & (E_DEPRECATED | E_USER_DEPRECATED)) {
        return true;
    }
    throw new ErrorException($message, 0, $level, $file, $line);
});

$input = __DIR__.'/input';
$expected = __DIR__.'/expected';
is_dir($input) || mkdir($input);
is_dir($expected) || mkdir($expected);

// The PHP app's vCard stubs.
$stubs = array_merge(
    glob($root.'/tests/stubs/*.{vcf,vcard}', GLOB_BRACE),
    ['davclient-stub.vcf' => $root.'/tests/Unit/Services/DavClient/Utils/Model/stub.vcf'],
);
foreach ($stubs as $name => $path) {
    copy($path, $input.'/stub-'.(is_string($name) ? $name : basename($path)));
}

// Documents the PHP tests serialized.
if (isset($argv[1])) {
    array_map('unlink', glob($input.'/captured-*'));
    foreach (array_unique(file($argv[1], FILE_IGNORE_NEW_LINES)) as $line) {
        $doc = base64_decode($line, true);
        $ext = str_starts_with($doc, 'BEGIN:VCALENDAR') ? 'ics' : 'vcf';
        file_put_contents($input.'/captured-'.substr(sha1($doc), 0, 12).'.'.$ext, $doc);
    }
}

function outcome(callable $f): string
{
    try {
        return $f();
    } catch (ParseException $e) {
        return "!error parse\n";
    } catch (InvalidDataException $e) {
        return "!error invalid-data\n";
    } catch (Throwable $e) {
        return "!error php\n";
    }
}

array_map('unlink', glob($expected.'/*'));
$options = Reader::OPTION_FORGIVING + Reader::OPTION_IGNORE_INVALID_LINES;

foreach (glob($input.'/*') as $path) {
    $name = basename($path);
    $data = file_get_contents($path);
    file_put_contents($expected.'/'.$name, outcome(fn () => Reader::read($data, $options)->serialize()));

    if (preg_match('/\.(vcf|vcard)$/', $name)) {
        $out = '';
        $out .= outcome(function () use ($data, $options, &$out) {
            $splitter = new VCardSplitter($data, $options);
            while ($vcard = $splitter->getNext()) {
                $out .= $vcard->serialize();
            }

            return '';
        });
        file_put_contents($expected.'/'.$name.'.split', $out);
    }
}

// Documents built the way ExportVCard, ExportTask and ExportVCalendar build them. The Rust
// test builds the same ones (tests/vobject.rs).
$builds = [
    'build-export-vcard.vcf' => function () {
        $vcard = new VCard([
            'UID' => '1d3f0c9e-5b7a-4c2e-9f10-3a2b4c5d6e7f',
            'SOURCE' => 'https://monica.test/people/h:Mzy4n9x',
            'VERSION' => '4.0',
        ]);
        $vcard->remove('FN');
        $vcard->remove('N');
        $vcard->remove('NICKNAME');
        $vcard->add('FN', 'Zoë O\'Brien-Łukasiewicz');
        $vcard->add('N', ['O\'Brien-Łukasiewicz', 'Zoë', 'Maria']);
        $vcard->add('NICKNAME', 'Zo, the; first');
        $vcard->remove('GENDER');
        $vcard->add('GENDER', 'F');
        $vcard->remove('PHOTO');
        $vcard->add('PHOTO', 'data:image/png;base64,'.str_repeat('iVBORw0KGgoAAAANSUhEUg', 8));
        $vcard->add('ORG', 'ACME; Inc, Ltd');
        $vcard->add('TITLE', 'Head of Ünicode «ÿ» 日本語テキスト and a long tail to fold over the limit');
        $vcard->add('BDAY', '--0510');
        $vcard->add('ADR', ['', '', '12 Rue de l\'Église', 'Paris', 'Île-de-France', '75001', 'France'], ['TYPE' => 'home']);
        $vcard->add('TEL', '+33 1 23 45 67 89', ['TYPE' => ['cell', 'work']]);
        $vcard->add('EMAIL', 'zoe@example.com', ['TYPE' => ['internet', 'pref:"1"']]);
        $vcard->add('socialProfile', 'https://twitter.com/zoe', ['type' => 'twitter']);
        $vcard->add('URL', 'https://example.com/a,b');
        $vcard->add('NOTE', "Line one\nLine two \\ with a backslash");
        $vcard->remove('REV');
        $vcard->REV = '20260101T120000Z';
        $vcard->CATEGORIES = ['friends', 'family, extended'];

        return $vcard->serialize();
    },
    'build-export-task.ics' => function () {
        $vcal = new VCalendar();
        $vtodo = $vcal->create('VTODO');
        $vcal->add($vtodo);
        $vcal->add('VTIMEZONE', ['TZID' => 'Europe/Paris']);
        $vtodo->UID = '7f6e5d4c-3b2a-4190-8f7e-6d5c4b3a2910';
        $vtodo->SUMMARY = 'Call Zoë about the trip; bring maps, tickets';
        $vtodo->DTSTAMP = '20260102T030405Z';
        $vtodo->CREATED = '20260102T030405Z';
        $vtodo->DESCRIPTION = "First line\nSecond line, which is long enough that sabre has to fold it at seventy-five octets";
        $vtodo->ATTACH = 'https://monica.test/people/h:Mzy4n9x';
        $vtodo->STATUS = 'COMPLETED';
        $vtodo->COMPLETED = '20260103T000000Z';

        return $vcal->serialize();
    },
    'build-export-birthday.ics' => function () {
        $vcal = new VCalendar();
        $vevent = $vcal->create('VEVENT');
        $vcal->add($vevent);
        $vcal->add('VTIMEZONE', ['TZID' => 'UTC']);
        $vevent->UID = '0a1b2c3d-4e5f-4a6b-8c7d-8e9f0a1b2c3d';
        $vevent->DTSTART = '19600510';
        $vevent->DTSTART['VALUE'] = 'DATE';
        $vevent->DTEND = '19600511';
        $vevent->DTEND['VALUE'] = 'DATE';
        $vevent->RRULE = 'FREQ=YEARLY';
        $vevent->DTSTAMP = '20260101T000000Z';
        $vevent->CREATED = '20260101T000000Z';
        $vevent->SUMMARY = 'Birthday of Bono';
        $vevent->ATTACH = 'https://monica.test/people/h:Mzy4n9x';
        $vevent->DESCRIPTION = 'See Bono’s profile: https://monica.test/people/h:Mzy4n9x';

        return $vcal->serialize();
    },
];
foreach ($builds as $name => $build) {
    file_put_contents($expected.'/'.$name, outcome($build));
}

echo count(glob($input.'/*')).' inputs, '.count(glob($expected.'/*'))." expected files\n";
