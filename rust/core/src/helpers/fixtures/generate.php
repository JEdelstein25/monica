<?php

/*
 * Regenerates the data and the PHP-generated test fixtures of monica_core::helpers from the
 * legacy app. Run it from the repository root, with the legacy env set up (scripts/legacy):
 *
 *     php rust/core/src/helpers/fixtures/generate.php
 *
 * It writes rust/core/src/helpers/data/*.json (data the Rust helpers read at runtime) and
 * rust/core/src/helpers/fixtures/*.json (expected values the Rust tests compare against).
 */

use App\Helpers\DateHelper;
use App\Helpers\TimezoneHelper;
use App\Models\User\User;
use Carbon\Carbon;
use Illuminate\Support\Facades\App;
use Illuminate\Support\Facades\Auth;

$root = dirname(__DIR__, 5);
require $root.'/vendor/autoload.php';
$app = require $root.'/bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

$dataDir = dirname(__DIR__).'/data';
$fixturesDir = __DIR__;
@mkdir($dataDir);

function write_json(string $path, $value): void
{
    file_put_contents($path, json_encode($value, JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES)."\n");
    echo "wrote $path\n";
}

function fail(string $message): void
{
    fwrite(STDERR, $message."\n");
    exit(1);
}

$locales = array_values(array_filter(
    array_map('basename', glob($root.'/resources/lang/*', GLOB_ONLYDIR)),
    fn ($l) => $l !== 'vendor'
));

// ---------------------------------------------------------------------------------------------
// Date formats: one template per locale and format key, built the way Carbon's translatedFormat
// reads the format, so Rust fills in numbers and looks up names without knowing Carbon's rules.
// ---------------------------------------------------------------------------------------------

$formatKeys = ['short_date_year_time', 'short_date_year', 'short_date', 'short_month', 'short_month_year', 'short_day', 'full_date_year', 'full_month', 'full_month_year', 'full_hour'];
$numeric = ['d', 'j', 'm', 'n', 'Y', 'y', 'H', 'G', 'h', 'g', 'i', 's'];

/** The template of $format in the current locale: literal text, PHP date() codes, and name tables. */
function template(string $format, array $numeric): array
{
    $replacements = (function () {
        return static::getFormatsToIsoReplacements();
    })->bindTo(null, Carbon::class)();

    // First pass: the context string, as translatedFormat builds it.
    $contextReplacements = ['m' => 'MM', 'd' => 'DD', 't' => 'D', 'j' => 'D', 'N' => 'e', 'w' => 'e', 'n' => 'M', 'o' => 'YYYY', 'Y' => 'YYYY', 'y' => 'YY', 'g' => 'h', 'G' => 'H', 'h' => 'hh', 'H' => 'HH', 'i' => 'mm', 's' => 'ss'];
    $context = '';
    $chars = mb_str_split($format);
    for ($i = 0; $i < count($chars); $i++) {
        $c = $chars[$i];
        if ($c === '\\') {
            $i++;
            continue;
        }
        if (! isset($replacements[$c])) {
            $context .= preg_match('/^[A-Za-z]$/', $c) ? "\\$c" : $c;
        } elseif ($replacements[$c] === true) {
            $context .= $contextReplacements[$c] ?? ' ';
        } elseif ($replacements[$c] instanceof Closure) {
            fail("format code $c in '$format' is not supported");
        } else {
            $context .= $replacements[$c];
        }
    }

    $segments = [];
    $literal = '';
    $flush = function () use (&$segments, &$literal) {
        if ($literal !== '') {
            $segments[] = ['lit' => $literal];
            $literal = '';
        }
    };
    for ($i = 0; $i < count($chars); $i++) {
        $c = $chars[$i];
        if ($c === '\\') {
            $literal .= $chars[++$i] ?? '';
            continue;
        }
        if (! isset($replacements[$c])) {
            $literal .= $c;
            continue;
        }
        $flush();
        if ($replacements[$c] === true) {
            if (! in_array($c, $numeric, true)) {
                fail("format code $c in '$format' is not supported");
            }
            $segments[] = ['num' => $c];
            continue;
        }
        $iso = $replacements[$c];
        $date = Carbon::create(2001, 1, 7, 0, 0, 0, 'UTC'); // a Sunday
        if (in_array($iso, ['MMMM', 'MMM'], true)) {
            $values = [];
            for ($m = 1; $m <= 12; $m++) {
                $values[] = $date->copy()->month($m)->isoFormat($iso, $context);
            }
            $segments[] = ['month' => $values];
        } elseif (in_array($iso, ['dddd', 'ddd'], true)) {
            $values = [];
            for ($d = 0; $d < 7; $d++) {
                $values[] = $date->copy()->addDays($d)->isoFormat($iso, $context);
            }
            $segments[] = ['weekday' => $values];
        } elseif (in_array($iso, ['A', 'a'], true)) {
            // [first minute of the day, value] for each run of minutes with the same value.
            $ranges = [];
            for ($minute = 0; $minute < 24 * 60; $minute++) {
                $value = $date->copy()->addMinutes($minute)->isoFormat($iso, $context);
                if ($ranges === [] || end($ranges)[1] !== $value) {
                    $ranges[] = [$minute, $value];
                }
            }
            $segments[] = ['meridiem' => $ranges];
        } else {
            fail("format code $c ($iso) in '$format' is not supported");
        }
    }
    $flush();

    return $segments;
}

/** Fill a template the way the Rust side does, to check the template against DateHelper. */
function fill(array $template, Carbon $date): string
{
    $out = '';
    foreach ($template as $segment) {
        if (isset($segment['lit'])) {
            $out .= $segment['lit'];
        } elseif (isset($segment['num'])) {
            $out .= $date->format($segment['num']);
        } elseif (isset($segment['month'])) {
            $out .= $segment['month'][$date->month - 1];
        } elseif (isset($segment['weekday'])) {
            $out .= $segment['weekday'][$date->dayOfWeek];
        } else {
            $minute = $date->hour * 60 + $date->minute;
            foreach ($segment['meridiem'] as [$start, $value]) {
                if ($start <= $minute) {
                    $found = $value;
                }
            }
            $out .= $found;
        }
    }

    return $out;
}

// Dates that cover every month, weekday and hour, and one- and two-digit days and hours.
$sampleDates = [];
for ($i = 0; $i < 24; $i++) {
    $sampleDates[] = sprintf('%04d-%02d-%02d %02d:%02d:%02d', 2017 + $i % 3, $i % 12 + 1, 1 + ($i * 5) % 28, $i, ($i * 7) % 60, $i);
}
$sampleDates[] = '1981-10-29 19:32:00';
$sampleDates[] = '2000-02-29 12:00:00';
$weekdays = array_unique(array_map(fn ($d) => Carbon::parse($d)->dayOfWeek, $sampleDates));
if (count($weekdays) !== 7) {
    fail('the sample dates miss a weekday');
}

$dateLocales = [];
$formatFixture = ['dates' => $sampleDates, 'cases' => []];
foreach (array_merge($locales, ['xx']) as $locale) {
    App::setLocale('en'); // a fresh request: Carbon keeps the previous locale when it doesn't know this one
    App::setLocale($locale);
    Auth::logout();
    $templates = [];
    foreach ($formatKeys as $key) {
        $templates[$key] = template(trans("format.$key", [], Carbon::getLocale()), $numeric);
    }
    if ($locale !== 'xx') {
        $dateLocales[$locale] = $templates;
    }

    foreach ($sampleDates as $sample) {
        $outputs = [
            'short_date' => DateHelper::getShortDate(Carbon::parse($sample)),
            'full_date' => DateHelper::getFullDate(Carbon::parse($sample)),
            'short_month' => DateHelper::getShortMonth(Carbon::parse($sample)),
            'full_month_and_date' => DateHelper::getFullMonthAndDate(Carbon::parse($sample)),
            'short_day' => DateHelper::getShortDay(Carbon::parse($sample)),
            'short_date_without_year' => DateHelper::getShortDateWithoutYear(Carbon::parse($sample)),
            'short_date_with_time' => DateHelper::getShortDateWithTime(Carbon::parse($sample)),
        ];
        foreach (['America/New_York', 'Asia/Kolkata', 'Australia/Adelaide'] as $timezone) {
            $user = new User;
            $user->timezone = $timezone;
            Auth::setUser($user);
            $outputs["short_date_with_time $timezone"] = DateHelper::getShortDateWithTime(Carbon::parse($sample));
            Auth::logout();
        }
        $formatFixture['cases'][] = ['locale' => $locale, 'date' => $sample, 'outputs' => $outputs];

        // The templates must give DateHelper's output, or the Rust side cannot either.
        $check = ['short_date' => 'short_date_year', 'full_date' => 'full_date_year', 'short_month' => 'short_month', 'full_month_and_date' => 'full_month_year', 'short_day' => 'short_day', 'short_date_without_year' => 'short_date', 'short_date_with_time' => 'short_date_year_time'];
        foreach ($check as $output => $key) {
            if (fill($templates[$key], Carbon::parse($sample)) !== $outputs[$output]) {
                fail("template $locale.$key gives '".fill($templates[$key], Carbon::parse($sample))."', DateHelper '{$outputs[$output]}'");
            }
        }
    }

    $formatFixture['lists'][$locale] = [
        'months' => DateHelper::getListOfMonths()->all(),
        'hours' => DateHelper::getListOfHours()->all(),
    ];
    if ($locale !== 'xx') {
        $dateLocales[$locale]['month_names'] = array_column($formatFixture['lists'][$locale]['months'], 'name');
    }

    foreach (['2017-01-01 00:00:00', '2017-01-31 10:00:00', '2016-08-31 23:00:00'] as $now) {
        Carbon::setTestNow(Carbon::parse($now));
        foreach ([-13, -1, 0, 1, 6, 13] as $months) {
            $formatFixture['month_and_year'][] = ['locale' => $locale, 'now' => $now, 'months' => $months, 'output' => DateHelper::getMonthAndYear($months)];
        }
        Carbon::setTestNow();
    }
}
App::setLocale('en');
write_json($dataDir.'/date_locales.json', $dateLocales);
write_json($fixturesDir.'/date_formats.json', $formatFixture);

// ---------------------------------------------------------------------------------------------
// Parsing and arithmetic.
// ---------------------------------------------------------------------------------------------

$now = '2026-12-01 10:20:30';
Carbon::setTestNow(Carbon::parse($now));
$inputs = ['2017-01-22 17:56:03', '2017-01-22', '20190120T232144Z', '20190120T232144', '2019-01-20T23:21:44Z', '2019-01-20T23:21:44+02:00', '2019-01-20T23:21:44-0500', '2019-01-20T23:21:44.123456Z', '1981-03-29T00:00:00.000Z', '2019-01-20 23:21', '2017-01-22T17:56', '19810329', '1981-03-29T00:00:00', '1981-3-9', '2017/01/22', '03/29/1981', '29.03.1981', '22-01-2017', 'March 29, 1981', '29 March 1981', 'Mar 29 1981', 'sept 3 2001', '2017-01-22 17:56:03 UTC', '2017-01-22 17:56:03 Europe/Paris', ' 2017-01-22 ', '2017-02-30', '2017-02-29', '0000-00-00', '1900-01-01', '', 'now', 'today', 'tomorrow', 'yesterday', 'xF 2017', '2017-13-01', '--0329', '1981-03-29 25:00:00', '2017-01-32', 'abc', '1981'];
$parse = ['now' => $now, 'cases' => []];
foreach ($inputs as $input) {
    foreach ([null, 'America/New_York', 'Asia/Kolkata'] as $timezone) {
        $dateTime = DateHelper::parseDateTime($input, $timezone);
        $date = DateHelper::parseDate($input, $timezone);
        $parse['cases'][] = [
            'input' => $input,
            'timezone' => $timezone,
            'date_time' => $dateTime ? $dateTime->format('Y-m-d\TH:i:s.uP') : null,
            'date' => $date ? $date->format('Y-m-d\TH:i:sP') : null,
        ];
    }
}
Carbon::setTestNow();
write_json($fixturesDir.'/date_parse.json', $parse);

$arithmetic = ['cases' => []];
foreach (['2017-01-22 17:56:03', '2017-01-31 08:00:00', '2016-02-29 00:00:00', '2017-12-31 23:59:59', '2017-03-26 01:30:00'] as $start) {
    foreach (['week', 'month', 'year', 'day', ''] as $frequency) {
        foreach ([1, 2, 13, 0, -1] as $number) {
            $arithmetic['cases'][] = [
                'start' => $start,
                'frequency' => $frequency,
                'number' => $number,
                'output' => DateHelper::addTimeAccordingToFrequencyType(Carbon::parse($start), $frequency, $number)->format('Y-m-d H:i:s'),
            ];
        }
    }
}
foreach (['2017-01-01 00:00:00', '2017-01-31 12:00:00', '2016-02-29 12:00:00'] as $now) {
    Carbon::setTestNow(Carbon::parse($now));
    foreach (['monthly', 'yearly'] as $interval) {
        $arithmetic['billing'][] = ['now' => $now, 'interval' => $interval, 'output' => DateHelper::getNextTheoriticalBillingDate($interval)->format('Y-m-d H:i:s')];
    }
    Carbon::setTestNow();
}
write_json($fixturesDir.'/date_arithmetic.json', $arithmetic);

// ---------------------------------------------------------------------------------------------
// Timezones: PHP's identifiers and their zone.tab comments, and the list at two instants.
// ---------------------------------------------------------------------------------------------

$zones = [];
foreach (DateTimeZone::listIdentifiers() as $identifier) {
    $zones[$identifier] = (new DateTimeZone($identifier))->getLocation()['comments'] ?? '';
}
write_json($dataDir.'/timezones.json', $zones);

$timezoneFixture = [];
foreach (['2026-01-15 12:00:00', '2026-07-15 12:00:00'] as $now) {
    Carbon::setTestNow(Carbon::parse($now));
    $timezoneFixture[] = ['now' => $now, 'list' => TimezoneHelper::getListOfTimezones()];
    Carbon::setTestNow();
}
write_json($fixturesDir.'/timezones.json', $timezoneFixture);
