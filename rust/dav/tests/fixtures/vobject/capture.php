<?php

// PHPUnit bootstrap that appends every document sabre/vobject serializes to the file
// named by VOBJECT_CAPTURE, one base64 line each. See README.md.

declare(strict_types=1);

$root = dirname(__DIR__, 5);
require $root.'/vendor/autoload.php';

$log = getenv('VOBJECT_CAPTURE') ?: sys_get_temp_dir().'/vobject-capture.log';

// Load a copy of Sabre\VObject\Component whose serialize() records documents, before
// Composer's autoloader would load the original.
$source = file_get_contents($root.'/vendor/sabre/vobject/lib/Component.php');
$hook = <<<'PHP'
    public function serialize()
    {
        $out = $this->serializeUncaptured();
        if ($this instanceof Document) {
            file_put_contents(LOG_FILE, base64_encode($out)."\n", FILE_APPEND);
        }

        return $out;
    }

    public function serializeUncaptured()
    {
PHP;
$hook = str_replace('LOG_FILE', var_export($log, true), $hook);
$source = preg_replace('/    public function serialize\(\)\n    \{\n/', $hook."\n", $source, 1, $count);
if ($count !== 1) {
    throw new RuntimeException('Sabre\VObject\Component::serialize() not found');
}
$copy = sys_get_temp_dir().'/vobject-capture-Component.php';
file_put_contents($copy, $source);
require $copy;
