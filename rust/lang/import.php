<?php

/**
 * Regenerates rust/lang/<locale>.json from Monica 4.x's resources/lang, the one copy of the
 * translations that both monica-frontend (trans, trans_choice) and vue-i18n read.
 *
 *   php rust/lang/import.php          rewrite the files
 *   php rust/lang/import.php --check  exit 1 when a file is missing or out of date
 *
 * Each file holds what Laravel's translator loads for that locale:
 * - every group file (app.php becomes "app", so app.main_nav_dashboard keeps its key),
 * - "*": the locale's JSON strings (resources/lang/<locale>.json), which Laravel looks up first,
 * - "webauthn::errors" and "webauthn::messages": asbiin/laravel-webauthn's strings with the
 *   overrides in resources/lang/vendor/webauthn merged over them, as Laravel merges them.
 *
 * resources/lang/vendor/confirmation is left out: no package registers the confirmation
 * namespace, so PHP never reads those files.
 */

$root = dirname(__DIR__, 2);
$source = "$root/resources/lang";
$check = in_array('--check', $argv, true);

$webauthnPackage = "$root/vendor/asbiin/laravel-webauthn/resources/lang";
if (! is_dir($webauthnPackage)) {
    fwrite(STDERR, "Missing $webauthnPackage: run composer install (scripts/legacy/install.sh) first.\n");
    exit(1);
}

$locales = array_map('basename', glob("$source/*.json"));
$locales = array_map(fn ($file) => substr($file, 0, -5), $locales);
sort($locales);

$stale = [];
foreach ($locales as $locale) {
    $messages = [];

    foreach (glob("$source/$locale/*.php") as $file) {
        $messages[basename($file, '.php')] = require $file;
    }

    $messages['*'] = json_decode(file_get_contents("$source/$locale.json"), true, 512, JSON_THROW_ON_ERROR);

    foreach (['errors', 'messages'] as $group) {
        $package = "$webauthnPackage/$locale/$group.php";
        $override = "$source/vendor/webauthn/$locale/$group.php";
        $lines = array_replace_recursive(
            is_file($package) ? require $package : [],
            is_file($override) ? require $override : [],
        );
        if ($lines !== []) {
            $messages["webauthn::$group"] = $lines;
        }
    }

    // FORCE_OBJECT keeps empty groups such as validation.custom as {}; no group holds a list.
    $json = json_encode(
        $messages,
        JSON_PRETTY_PRINT | JSON_UNESCAPED_UNICODE | JSON_UNESCAPED_SLASHES | JSON_FORCE_OBJECT | JSON_THROW_ON_ERROR,
    )."\n";

    $target = __DIR__."/$locale.json";
    if ($check) {
        if (! is_file($target) || file_get_contents($target) !== $json) {
            $stale[] = "rust/lang/$locale.json";
        }
    } else {
        file_put_contents($target, $json);
    }
}

if ($stale !== []) {
    fwrite(STDERR, "Out of date, run php rust/lang/import.php:\n  ".implode("\n  ", $stale)."\n");
    exit(1);
}

echo ($check ? 'Up to date: ' : 'Wrote ').count($locales)." locales to rust/lang\n";
