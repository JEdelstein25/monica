<?php

/*
 * Regenerates ascii.json, the tables of voku/portable-ascii's `ASCII::to_ascii` (Laravel's
 * `Str::ascii`) that `Contact::initials` reads: the replacements for the languages of Monica's
 * locales, and the Unidecode tables of `to_transliterate`.
 *
 * From the repository root:
 *   scripts/legacy/tinker.sh --execute "require 'rust/core/src/models/contact/data/generate.php';"
 */

use App\Helpers\LocaleHelper;
use voku\helper\ASCII;

$ascii = new ReflectionClass(ASCII::class);
$call = function (string $method, ...$args) use ($ascii) {
    $method = $ascii->getMethod($method);
    $method->setAccessible(true);

    return $method->invoke(null, ...$args);
};

// The arguments `to_ascii` passes with Laravel's defaults: no extra symbols, the language's
// replacements rather than the original-replace array.
$base = $call('charsArrayWithSingleLanguageValues', false, false);

$prepare = $ascii->getMethod('prepareAsciiMaps');
$prepare->setAccessible(true);
$prepare->invoke(null);
$mapsProperty = $ascii->getProperty('ASCII_MAPS');
$mapsProperty->setAccessible(true);
$maps = $mapsProperty->getValue();
$maxKeys = $call('getData', 'ascii_language_max_key');

$languages = [];
foreach (glob(base_path('resources/lang/*'), GLOB_ONLYDIR) as $directory) {
    if (basename($directory) === 'vendor') {
        continue;
    }
    $language = $call('get_language', LocaleHelper::getLang(basename($directory)));
    if ($language === '' || isset($languages[$language])) {
        continue;
    }
    $languages[$language] = [
        'has_map' => isset($maps[$language]),
        'max_key' => $maxKeys[$language] ?? 0,
        'map' => (object) $call('charsArrayWithOneLanguage', $language, false, false),
    ];
}
ksort($languages);

// `to_transliterate`'s Unidecode tables, by bank (code point >> 8): 256 replacements each, ''
// where voku keeps the character (no entry, an empty one, or `[?]`).
$transliterate = [];
foreach (glob(dirname((new ReflectionClass(ASCII::class))->getFileName()).'/data/x*.php') as $file) {
    $table = include $file;
    $bank = [];
    for ($i = 0; $i < 256; $i++) {
        $replacement = $table[$i] ?? '';
        $bank[] = in_array($replacement, ['[?]', '[?] '], true) ? '' : $replacement;
    }
    $transliterate[hexdec(substr(basename($file, '.php'), 1))] = $bank;
}
ksort($transliterate);

file_put_contents(
    __DIR__.'/ascii.json',
    json_encode(['base' => (object) $base, 'languages' => $languages, 'transliterate' => (object) $transliterate], JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES)."\n"
);
echo count($base).' base replacements, languages: '.implode(' ', array_keys($languages))."\n";
