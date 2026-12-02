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

use App\Helpers\CountriesHelper;
use App\Helpers\DateHelper;
use App\Helpers\LocaleHelper;
use App\Helpers\MoneyHelper;
use App\Helpers\RequestHelper;
use Illuminate\Support\Facades\Request;
use Illuminate\Support\Facades\DB;
use App\Helpers\TimezoneHelper;
use App\Models\User\User;
use Carbon\Carbon;
use libphonenumber\PhoneNumberFormat;
use libphonenumber\PhoneNumberUtil;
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

// ---------------------------------------------------------------------------------------------
// Phone numbers: the parts of giggsey/libphonenumber-for-php's metadata that parsing and
// formatting read, which the Rust port in locale/phone.rs uses so both follow the same rules, and
// the formatted output for numbers from every region.
// ---------------------------------------------------------------------------------------------

$phoneUtil = PhoneNumberUtil::getInstance();
$regions = $phoneUtil->getSupportedRegions();
sort($regions);
$nonGeo = $phoneUtil->getSupportedGlobalNetworkCallingCodes();
sort($nonGeo);
$slim = function (libphonenumber\PhoneMetadata $metadata): array {
    $all = $metadata->toArray();
    $territory = array_intersect_key($all, array_flip(['id', 'countryCode', 'internationalPrefix', 'nationalPrefixForParsing', 'nationalPrefixTransformRule', 'preferredExtnPrefix']));
    $territory['generalDesc'] = array_intersect_key($all['generalDesc'], array_flip(['NationalNumberPattern', 'PossibleLength', 'PossibleLengthLocalOnly']));
    foreach (['numberFormat', 'intlNumberFormat'] as $key) {
        $territory[$key] = array_map(
            fn ($format) => array_intersect_key($format, array_flip(['pattern', 'format', 'leadingDigitsPatterns', 'nationalPrefixFormattingRule'])),
            $all[$key]
        );
    }

    return $territory;
};
$territories = [];
foreach ($regions as $region) {
    $territories[] = $slim($phoneUtil->getMetadataForRegion($region));
}
foreach ($nonGeo as $code) {
    $territories[] = $slim($phoneUtil->getMetadataForNonGeographicalRegion($code));
}
// One territory per line: small enough to diff when the library updates.
$encode = fn ($value) => json_encode($value, JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES);
file_put_contents(
    $dataDir.'/phone_metadata.json',
    "{\n\"country_codes\": ".$encode((object) libphonenumber\CountryCodeToRegionCodeMap::$countryCodeToRegionCodeMap).",\n\"territories\": [\n"
        .implode(",\n", array_map($encode, $territories))."\n]\n}\n"
);
echo "wrote $dataDir/phone_metadata.json\n";

$formats = [
    'E164' => PhoneNumberFormat::E164,
    'INTERNATIONAL' => PhoneNumberFormat::INTERNATIONAL,
    'NATIONAL' => PhoneNumberFormat::NATIONAL,
    'RFC3966' => PhoneNumberFormat::RFC3966,
];
$phoneCases = [];
$addPhone = function (string $tel, ?string $iso) use (&$phoneCases, $formats) {
    $outputs = [];
    foreach ($formats as $name => $format) {
        $outputs[$name] = LocaleHelper::formatTelephoneNumberByISO($tel, $iso, $format);
    }
    $phoneCases[] = ['tel' => $tel, 'iso' => $iso, 'outputs' => $outputs];
};

// Hand-picked: the PHP unit test, punctuation, vanity letters, extensions, national prefixes,
// numbers for another country than the ISO, invalid numbers, and missing or unknown ISOs.
$handPicked = [
    '202-555-0191', '(202) 555-0191', '+1 202 555 0191', '0044 20 7946 0958', '020 7946 0958', '07700 900123',
    '+44 20 7946 0958', '+33 1 23 45 67 89', '01 23 45 67 89', '06 12 34 56 78', '030 1234567', '+49 30 1234567',
    '1-800-FLOWERS', '1 800 356 9377', '202-555-0191 ext. 123', '202-555-0191 x123', '+44 20 7946 0958 #12',
    '011 54 9 11 1234 5678', '+54 9 11 1234-5678', '011 15-1234-5678', '+55 11 91234-5678', '(11) 91234-5678',
    '+91 98765 43210', '098765 43210', '03-1234-5678', '+81 3-1234-5678', '+86 10 1234 5678', '010 1234 5678',
    '06 1234 5678', '+39 06 1234 5678', '8 (495) 123-45-67', '+7 495 123-45-67', '+61 2 1234 5678', '(02) 1234 5678',
    '+41 44 668 18 00', '+52 1 55 1234 5678', '55 1234 5678', '+800 1234 5678', '+882 1234 567890',
    '123', '12', '1', '0', '', ' ', 'abc', '+', '++44', 'not a number', '+999 123456', '1234567890123456789012',
    '202-555-019', '+44', '+44 0', '911', '112', '+1 (202) 555-0191 ', ' 202.555.0191', 'tel:+1-202-555-0191',
    '+1-202-555-0191;ext=12', '٠١٢٣٤٥٦٧٨٩', '+١ ٢٠٢ ٥٥٥ ٠١٩١', '２０２５５５０１９１',
    '＋44 20 7946 0958', '٠١٢٣٤٥٦٧٨٩)', '२०२५५५०१९१', '1-800-ABC-DEFG', '+1 800 ABC DEFG', 'ABC',
    '202 555 0191,,12', '202 555 0191;12', '202 555 0191 - 503#', '202 555 0191 / x 12', '202-555-0191\\x12',
    '202 555 0191 ext 1234567890123456789012', '202 555 0191 ext. ١٢', '+44 20 7946 0958 доб 12', '0011 44 20 7946 0958',
    '011 0 44 20 7946 0958', '00 0 33 1 23 45 67 89', '+0 123 4567', '+00 44 20 7946 0958', '+44 (0) 20 7946 0958',
    'tel:+44-20-7946-0958;isub=123', 'tel:20-7946-0958;phone-context=+44', 'tel:7946-0958;phone-context=example.com',
    'tel:123;phone-context=', 'tel:123;phone-context=+', ';phone-context=+44tel:20 7946 0958', '20 7946 0958;phone-context=+44',
    '+44 20 7946 0958 (home)', 'Tel: +44 20 7946 0958.', '(+33) 6.12.34.56.78', '0033612345678', '33612345678',
    '+86 13912345678', '013912345678', '+7 701 123 4567', '87011234567', '+378 0549 123456', '+39 0549 123456',
    '+262 269 12 34 56', '+590 590 27 12 34', '+1 684 733 1234', '0000000', '+44 0000 000000', str_repeat('1', 251),
];
foreach ($handPicked as $tel) {
    foreach (['gb', 'US', 'fr', 'de', 'ar', 'br', 'in', 'jp', 'cn', 'it', 'ru', 'au', 'ch', 'mx', 'xx', 'zz', '001', '', null] as $iso) {
        $addPhone($tel, $iso);
    }
}
// Every region and type: the example number in national format and in E.164.
foreach ($regions as $region) {
    foreach ($phoneUtil->getSupportedTypesForRegion($region) as $type) {
        $example = $phoneUtil->getExampleNumberForType($region, $type);
        if ($example === null) {
            continue;
        }
        $addPhone($phoneUtil->format($example, PhoneNumberFormat::NATIONAL), strtolower($region));
        $addPhone($phoneUtil->format($example, PhoneNumberFormat::E164), 'US');
    }
}
foreach ($nonGeo as $code) {
    $example = $phoneUtil->getExampleNumberForNonGeoEntity($code);
    if ($example !== null) {
        $addPhone($phoneUtil->format($example, PhoneNumberFormat::INTERNATIONAL), 'FR');
    }
}
// One case per line.
file_put_contents($fixturesDir.'/phone.json', "[\n".implode(",\n", array_map($encode, $phoneCases))."\n]\n");
echo "wrote $fixturesDir/phone.json\n";

// ---------------------------------------------------------------------------------------------
// Countries and locales: rinvex/countries (longlist order, the names getTranslation() picks
// from, languages, the first PHP timezone), matriphe/iso-639's two- to three-letter codes,
// and the locale names of the settings page; then the helpers' output for every locale.
// ---------------------------------------------------------------------------------------------

$countries = [];
foreach (Rinvex\Country\CountryLoader::countries(true, true) as $country) {
    $names = array_map(fn ($t) => $t['common'], $country->getTranslations());
    $countries[] = [
        'alpha2' => $country->getIsoAlpha2(),
        'alpha3' => $country->getIsoAlpha3(),
        'name' => $country->getName(),
        // Keys only: CountryLoader::where("languages.$lang", '>', '0') matches every name.
        'languages' => array_keys(array_filter($country->getLanguages() ?? [], fn ($name) => $name > '0')),
        'timezone' => collect($country->getTimezones())->first(),
        // CountryLoader::where('alt_spellings', '') matches a country without any (null == '').
        'no_alt_spellings' => $country->getAltSpellings() === null,
        // ksort()ed, as getTranslations() returns them: the first is getTranslation()'s fallback.
        'names' => $names,
    ];
}
file_put_contents($dataDir.'/countries.json', "[\n".implode(",\n", array_map($encode, $countries))."\n]\n");
echo "wrote $dataDir/countries.json\n";

$alpha = [];
foreach ((new Matriphe\ISO639\ISO639)->allLanguages() as $language) {
    $alpha[$language[0]] ??= $language[1];
}

$listLangs = array_values(collect(config('lang-detector.languages'))->all());
$localeNames = [];
foreach (array_unique(array_merge($locales, $listLangs)) as $locale) {
    App::setLocale($locale);
    $localeNames[$locale] = LocaleHelper::getLocaleList()->pluck('name', 'lang')->all();
}
App::setLocale('en');
write_json($dataDir.'/locales.json', ['alpha' => $alpha, 'list' => $listLangs, 'names' => $localeNames]);

// Every locale Monica has, unknown ones, and the PHP tests' cases.
$localeInputs = array_values(array_unique(array_merge(
    $locales, $listLangs, array_keys($alpha), array_map('strtoupper', array_keys($alpha)),
    ['En', 'en-us', 'en_US', 'en-', 'fr-BE', 'xx', 'xx-YY', 'pt-br', 'ZH_tw', 'iw', '', 'eng', 'zh-Hant-TW']
)));
$countryFixture = ['locales' => []];
foreach ($localeInputs as $locale) {
    try {
        $fromLocale = CountriesHelper::getCountryFromLocale($locale);
    } catch (Throwable $e) {
        $fromLocale = null; // PHP fails when the locale names a country rinvex doesn't know
    }
    try {
        $country = LocaleHelper::getCountry($locale);
    } catch (Throwable $e) {
        $country = null; // PHP fails when no country matches
    }
    $countryFixture['locales'][] = [
        'locale' => $locale,
        'alpha' => LocaleHelper::getLocaleAlpha($locale),
        'country' => $country,
        'country_from_locale' => $fromLocale?->getIsoAlpha2(),
        'default_timezone' => $fromLocale ? CountriesHelper::getDefaultTimezone($fromLocale) : null,
    ];
}
$isos = ['fr', 'FR', 'us', 'GB', 'UK', 'xx', '', 'Nippon', 'JPN', 'jp'];
$names = ['France', 'france', 'United States', 'Japan', 'Côte d\'Ivoire', 'Ivory Coast', 'de', 'DE', 'Nippon', 'xx', ''];
foreach (array_merge($locales, ['xx', 'pt-BR', 'zh-TW']) as $locale) {
    App::setLocale('en');
    App::setLocale($locale);
    $countryFixture['all'][$locale] = CountriesHelper::getAll()->values()->all();
    foreach ($isos as $iso) {
        $countryFixture['get'][] = ['locale' => $locale, 'iso' => $iso, 'name' => CountriesHelper::get($iso)];
    }
    $countryFixture['locale_list'][$locale] = LocaleHelper::getLocaleList()->values()->all();
}
App::setLocale('en');
foreach (array_merge($names, $isos) as $name) {
    $countryFixture['find'][] = ['name' => $name, 'iso' => CountriesHelper::find($name), 'country' => CountriesHelper::getCountry($name)?->getIsoAlpha2()];
}
write_json($fixturesDir.'/countries.json', $countryFixture);

// ---------------------------------------------------------------------------------------------
// Money: moneyphp's subunits, and how ICU (through PHP's NumberFormatter) writes numbers and
// amounts in each locale: digits, separators, grouping, the fraction digits of each currency,
// and the text around the number for each currency and sign. The generator fills these the way
// the Rust side does and checks the result against MoneyHelper for every locale and currency.
// ---------------------------------------------------------------------------------------------

$currencyCodes = DB::table('currencies')->orderBy('id')->pluck('iso')->all();
$isoCurrencies = new Money\Currencies\ISOCurrencies();
$subunits = [];
foreach ($currencyCodes as $code) {
    $currency = new Money\Currency($code);
    $subunits[$code] = $isoCurrencies->contains($currency) ? $isoCurrencies->subunitFor($currency) : null;
}
$knownCodes = array_keys(array_filter($subunits, fn ($s) => $s !== null));

/** [prefix, number, suffix] of a formatted number: the number runs from its first to last digit. */
function split_number(string $formatted): array
{
    if (! preg_match('/^(.*?)(\p{Nd}(?:.*\p{Nd})?)(.*)$/us', $formatted, $m)) {
        fail("no digits in '$formatted'");
    }

    return [$m[1], $m[2], $m[3]];
}

/** Smallest number of integer digits that get a group separator, or 0 for none. */
function min_grouping(callable $format, string $group): int
{
    foreach ([4 => 1, 5 => 2] as $digits => $min) {
        if (str_contains(split_number($format((int) str_pad('1', $digits, '0')))[1], $group)) {
            return $min;
        }
    }

    return 0;
}

$moneyLocales = [];
$icuDigits = [];
foreach (array_merge($locales, ['xx']) as $locale) {
    $decimal = new NumberFormatter($locale, NumberFormatter::DECIMAL);
    $currencyFormatter = new NumberFormatter($locale, NumberFormatter::CURRENCY);
    $pattern = new NumberFormatter($locale, NumberFormatter::PATTERN_DECIMAL);
    foreach ([$decimal, $currencyFormatter] as $f) {
        if ($f->getAttribute(NumberFormatter::GROUPING_USED) && $f->getAttribute(NumberFormatter::GROUPING_SIZE) !== 3 || ! in_array($f->getAttribute(NumberFormatter::SECONDARY_GROUPING_SIZE), [0, -1, 3], true)) {
            fail("$locale groups digits other than by three");
        }
    }
    $digits = '';
    for ($i = 0; $i < 10; $i++) {
        $digits .= split_number($decimal->format($i))[1];
    }
    $entry = [
        'digits' => $digits,
        'decimal' => [
            'group' => $decimal->getSymbol(NumberFormatter::GROUPING_SEPARATOR_SYMBOL),
            'min_grouping' => min_grouping(fn ($n) => $decimal->format($n), $decimal->getSymbol(NumberFormatter::GROUPING_SEPARATOR_SYMBOL)),
            'negative' => array_values(array_diff_key(split_number($decimal->format(-1)), [1 => 0])),
        ],
        'currency' => [
            'separator' => $currencyFormatter->getSymbol(NumberFormatter::MONETARY_SEPARATOR_SYMBOL),
            'group' => $currencyFormatter->getSymbol(NumberFormatter::MONETARY_GROUPING_SEPARATOR_SYMBOL),
            'min_grouping' => min_grouping(fn ($n) => $currencyFormatter->formatCurrency($n, 'EUR'), $currencyFormatter->getSymbol(NumberFormatter::MONETARY_GROUPING_SEPARATOR_SYMBOL)),
            'affixes' => [],
        ],
        'pattern' => [
            'separator' => $pattern->getSymbol(NumberFormatter::DECIMAL_SEPARATOR_SYMBOL),
            'negative' => array_values(array_diff_key(split_number($pattern->formatCurrency(-1, 'EUR')), [1 => 0])),
            'fraction_digits' => new stdClass(),
        ],
    ];
    foreach ($knownCodes as $code) {
        [$prefix, $number, $suffix] = split_number($currencyFormatter->formatCurrency(1, $code));
        [$negativePrefix, , $negativeSuffix] = split_number($currencyFormatter->formatCurrency(-1, $code));
        $entry['currency']['affixes'][$code] = [$prefix, $suffix, $negativePrefix, $negativeSuffix];
        $fraction = explode($entry['currency']['separator'], $number)[1] ?? '';
        $count = mb_strlen($fraction);
        if (isset($icuDigits[$code]) && $icuDigits[$code] !== $count) {
            fail("$code has $count fraction digits in $locale, {$icuDigits[$code]} elsewhere");
        }
        $icuDigits[$code] = $count;
        // The pattern formatter keeps its own fraction digits for the locale's own currency.
        $plainDigits = fn ($n) => mb_strlen(explode($entry['pattern']['separator'], split_number($pattern->formatCurrency($n, $code))[1])[1] ?? '');
        $range = [$plainDigits(1), $plainDigits(0.123456789)];
        if ($range !== [$count, $count]) {
            $entry['pattern']['fraction_digits']->$code = $range;
        }
    }
    $moneyLocales[$locale === 'xx' ? 'root' : $locale] = $entry;
}
// One locale per line.
file_put_contents($dataDir.'/money.json', "{\n\"subunits\": ".$encode($subunits).",\n\"fraction_digits\": ".$encode($icuDigits).",\n\"locales\": {\n"
    .implode(",\n", array_map(fn ($name, $entry) => $encode($name).': '.$encode($entry), array_keys($moneyLocales), $moneyLocales))."\n}\n}\n");
echo "wrote $dataDir/money.json\n";

/** Round a decimal string half to even to $digits fraction digits: [negative, integer, fraction]. */
function round_decimal(string $value, int $digits): array
{
    $negative = $value[0] === '-';
    $value = ltrim($value, '-');
    [$int, $frac] = array_pad(explode('.', $value), 2, '');
    $frac = str_pad($frac, $digits, '0');
    $kept = $int.substr($frac, 0, $digits);
    $rest = substr($frac, $digits);
    if ($rest !== '' && ($rest[0] > '5' || ($rest[0] === '5' && (rtrim(substr($rest, 1), '0') !== '' || ((int) substr($kept, -1)) % 2 === 1)))) {
        $kept = bcadd($kept, '1');
    }
    $kept = str_pad($kept, $digits + 1, '0', STR_PAD_LEFT);

    return [$negative, substr($kept, 0, strlen($kept) - $digits), substr($kept, strlen($kept) - $digits)];
}

function group_digits(string $int, string $group, int $minGrouping): string
{
    if ($minGrouping === 0 || strlen($int) < 3 + $minGrouping) {
        return $int;
    }

    return strrev(implode(strrev($group), str_split(strrev($int), 3)));
}

function glyphs(string $s, string $digits): string
{
    $glyphs = mb_str_split($digits);

    return preg_replace_callback('/\d/', fn ($m) => $glyphs[(int) $m[0]], $s);
}

/** MoneyHelper's three locale-dependent outputs, from the tables, as Rust computes them. */
function fill_money(array $entry, array $digitsByCode, ?int $subunit, ?string $code, int $amount): array
{
    if ($code === null) {
        $negative = $amount < 0;
        $s = group_digits((string) abs($amount), $entry['decimal']['group'], $entry['decimal']['min_grouping']);
        $s = glyphs($s, $entry['digits']);

        return ['format' => $negative ? $entry['decimal']['negative'][0].$s.$entry['decimal']['negative'][1] : $s];
    }
    $base = (string) abs($amount);
    $base = strlen($base) > $subunit ? substr($base, 0, strlen($base) - $subunit).($subunit > 0 ? '.'.substr($base, -$subunit) : '') : '0.'.str_pad($base, $subunit, '0', STR_PAD_LEFT);
    [, $int, $frac] = round_decimal($base, $digitsByCode[$code]);
    $c = $entry['currency'];
    $number = glyphs(group_digits($int, $c['group'], $c['min_grouping']).($frac !== '' ? $c['separator'].$frac : ''), $entry['digits']);
    [$pp, $ps, $np, $ns] = $c['affixes'][$code];
    [$min, $max] = $entry['pattern']['fraction_digits']->$code ?? [$digitsByCode[$code], $digitsByCode[$code]];
    [, $plainInt, $plainFrac] = round_decimal($base, $max);
    $plainFrac = substr($plainFrac, 0, $min).rtrim(substr($plainFrac, $min), '0');
    $plain = glyphs($plainInt.($plainFrac !== '' ? $entry['pattern']['separator'].$plainFrac : ''), $entry['digits']);

    return [
        'format' => $amount < 0 ? $np.$number.$ns : $pp.$number.$ps,
        'value' => $amount < 0 ? $entry['pattern']['negative'][0].$plain.$entry['pattern']['negative'][1] : $plain,
    ];
}

$amounts = [0, 1, 5, 49, 50, 51, 99, 100, 150, 250, 999, 1000, 9999, 12345, 50000, 99999, 503829, 1234567, 100000000, 123456789012, -1, -5, -50, -150, -12345, -1234567];
$moneyFixture = ['cases' => [], 'plain' => [], 'parse' => []];
$fixtureCodes = ['EUR', 'USD', 'GBP', 'JPY', 'BRL', 'CHF', 'IQD', 'KWD', 'HUF', 'ISK', 'INR', 'AED', 'BYR'];
foreach ($moneyLocales as $name => $entry) {
    $locale = $name === 'root' ? 'xx' : $name;
    App::setLocale('en');
    App::setLocale($locale);
    foreach (array_merge([null], $currencyCodes) as $code) {
        foreach ($amounts as $amount) {
            $currency = null;
            if ($code !== null) {
                $currency = new \App\Models\Settings\Currency();
                $currency->iso = $code;
            }
            try {
                $actual = ['format' => MoneyHelper::format($amount, $currency)];
                if ($code !== null) {
                    $actual['value'] = MoneyHelper::getValue($amount, $currency);
                }
            } catch (Money\Exception\UnknownCurrencyException $e) {
                $actual = null;
            }
            if ($actual !== null) {
                $expected = fill_money($entry, $icuDigits, $subunits[$code] ?? null, $code, $amount);
                if ($expected !== $actual) {
                    fail("$locale $code $amount: tables give ".json_encode($expected, JSON_UNESCAPED_UNICODE).', MoneyHelper '.json_encode($actual, JSON_UNESCAPED_UNICODE));
                }
            }
            $sample = in_array($amount, [0, 1, 50, 150, 503829, 123456789012, -1, -150], true);
            if ($sample && ($code === null || in_array($code, $fixtureCodes, true)) || in_array($locale, ['en', 'fr', 'ar', 'fa'], true) && in_array($amount, [0, 503829, -150], true)) {
                $moneyFixture['cases'][] = ['locale' => $locale, 'iso' => $code, 'amount' => $amount, 'outputs' => $actual];
            }
        }
    }
}
App::setLocale('en');
$plainAmounts = array_merge($amounts, [null, 7, -7, 12345678901234567, -9223372036854775807]);
foreach (array_merge([null], $fixtureCodes) as $code) {
    $currency = null;
    if ($code !== null) {
        $currency = new \App\Models\Settings\Currency();
        $currency->iso = $code;
    }
    foreach ($plainAmounts as $amount) {
        try {
            $exchange = MoneyHelper::exchangeValue($amount, $currency);
        } catch (Throwable $e) {
            $exchange = null;
        }
        $row = ['iso' => $code, 'amount' => $amount, 'exchange' => $exchange];
        if ($code === null) {
            $row['value'] = MoneyHelper::getValue($amount, null);
            $row['format'] = MoneyHelper::format($amount, null);
        }
        $moneyFixture['plain'][] = $row;
    }
    foreach (['500.00', '5038.29', '500', '0', '', ' 12.5 ', '.5', '5.', '-5', '-.05', '-0.004', '0.005', '0.015', '0.0151', '1.999', '-1.995', '9.995', '99.999', '007.10', '-', '.', '1,5', '1e3', 'abc', '12abc', '+5', ' -3 ', "5\n", '1.2.3', '99999999999999999999', '1e30', '123456789.987654321', '٥'] as $input) {
        try {
            $output = MoneyHelper::parseInput($input, $currency);
        } catch (Throwable $e) {
            $output = null;
        }
        $moneyFixture['parse'][] = ['iso' => $code, 'input' => $input, 'output' => $output];
    }
}
// One case per line.
file_put_contents($fixturesDir.'/money.json', "{\n".implode(",\n", array_map(
    fn ($key) => $encode($key).": [\n".implode(",\n", array_map($encode, $moneyFixture[$key]))."\n]",
    ['cases', 'plain', 'parse']
))."\n}\n");
echo "wrote $fixturesDir/money.json\n";

// ---------------------------------------------------------------------------------------------
// Requests: the client IP from headers, and the country, currency and timezone of an IP, which
// PHP looks up through the geo fake (scripts/fakes/geo, which /etc/hosts puts in place of
// api.ipdata.co, ipinfo.io and www.geoplugin.net). Needs `amp orb services ensure`.
// ---------------------------------------------------------------------------------------------

$ipHeaders = ['incap-client-ip', 'cf-connecting-ip', 'client-ip', 'x-forwarded-for', 'x-forwarded', 'x-cluster-client-ip', 'forwarded-for', 'forwarded', 'x-real-ip'];
/** Make $headers and $remoteAddr the current request, for Whip ($_SERVER) and Laravel. */
$setRequest = function (array $headers, ?string $remoteAddr) use ($ipHeaders) {
    foreach ($ipHeaders as $header) {
        unset($_SERVER['HTTP_'.strtoupper(str_replace('-', '_', $header))]);
    }
    unset($_SERVER['HTTP_CF_IPCOUNTRY'], $_SERVER['REMOTE_ADDR']);
    $request = Request::create('/', 'GET', [], [], [], $remoteAddr === null ? [] : ['REMOTE_ADDR' => $remoteAddr]);
    if ($remoteAddr === null) {
        $request->server->remove('REMOTE_ADDR');
    } else {
        $_SERVER['REMOTE_ADDR'] = $remoteAddr;
    }
    foreach ($headers as $name => $value) {
        $_SERVER['HTTP_'.strtoupper(str_replace('-', '_', $name))] = $value;
        $request->headers->set($name, $value);
    }
    app()->instance('request', $request);
    Request::clearResolvedInstance('request');
};

$requestFixture = ['ip' => [], 'infos' => []];
$ipCases = [
    [[], '1.2.3.4'],
    [[], null],
    [[], 'not an ip'],
    [['cf-connecting-ip' => '5.6.7.8'], '1.2.3.4'],
    [['x-forwarded-for' => '9.9.9.9, 10.0.0.1'], '1.2.3.4'],
    [['x-forwarded-for' => ' 2001:db8::1 '], '1.2.3.4'],
    [['incap-client-ip' => '4.4.4.4', 'x-real-ip' => '3.3.3.3'], '1.2.3.4'],
    [['x-real-ip' => '3.3.3.3'], '1.2.3.4'],
    [['forwarded' => 'for=7.7.7.7'], '1.2.3.4'],
    [['forwarded' => 'for=7.7.7.7', 'cf-connecting-ip' => 'garbage'], '1.2.3.4'],
    [['x-forwarded-for' => 'unknown', 'cf-connecting-ip' => '8.8.4.4'], '1.2.3.4'],
    [['x-forwarded-for' => '0', 'x-real-ip' => '3.3.3.3'], '1.2.3.4'],
    [['client-ip' => ''], '1.2.3.4'],
    [['x-forwarded-for' => '01.2.3.4'], '1.2.3.4'],
    [['x-forwarded-for' => 'fe80::1%eth0'], null],
    [['x-forwarded-for' => '::ffff:1.2.3.4'], null],
];
foreach ($ipCases as [$headers, $remoteAddr]) {
    $setRequest($headers, $remoteAddr);
    $requestFixture['ip'][] = ['headers' => (object) $headers, 'remote_addr' => $remoteAddr, 'ip' => RequestHelper::ip()];
}
foreach ([null, 'test-token'] as $token) {
    config(['location.ipdata.token' => $token, 'location.ipstack_apikey' => null]);
    foreach ([null, 'XX', ''] as $cfCountry) {
        foreach (['81.2.69.142', '89.160.20.112', '2.2.2.2', '133.242.0.1', '8.8.8.8', '1.2.3.4', '2001:db8::1', 'test', '10.0.0.1'] as $ip) {
            $setRequest($cfCountry === null ? [] : ['cf-ipcountry' => $cfCountry], '127.0.0.1');
            $requestFixture['infos'][] = [
                'token' => $token,
                'cf_ipcountry' => $cfCountry,
                'ip' => $ip,
                'country' => RequestHelper::country($ip),
                'infos' => RequestHelper::infos($ip),
            ];
        }
    }
}
config(['location.ipdata.token' => null]);
write_json($fixturesDir.'/request.json', $requestFixture);
