<?php

/**
 * Runs at the start of every request, before any extension, from one line in bootstrap/cache/packages.php that src/Quick.php keeps there.
 *
 * The panel checks the description of every extension by several hundred rules on every request, though it only changes when an extension is
 * installed. With 47 extensions that took more than half of the time of each answer. From here the panel's own check still decides, but its
 * result is kept until the description, the panel or PHP changes.
 *
 * Nothing here may ever stop the panel: whatever is not as expected, the panel does it all itself, as before.
 */

use Illuminate\Container\Container;
use Pterodactyl\Services\Extensions\ExtensionManifest;
use Pterodactyl\Services\Extensions\ExtensionManifestValidator;

return static function (): void {
    if (defined('BYTEPRINT_EARLY')) {
        return;
    }
    define('BYTEPRINT_EARLY', __DIR__);

    $panel = Container::getInstance();
    if (method_exists($panel, 'terminating')) {
        // Switched off: the provider was not started. Then the line goes too, and comes back when Byteprint is switched on again.
        $panel->terminating(static function () use ($panel): void {
            // The way back to a Byteprint from before this has no such file, and an error here would look as if that way had failed.
            if ($panel->isBooted() && ! class_exists(Byteprint\Admin\ByteprintProvider::class, false) && is_file(__DIR__.'/src/Quick.php')) {
                try {
                    require_once __DIR__.'/src/Quick.php';
                    Byteprint\Admin\Quick::drop($panel);
                } catch (Throwable) {
                }
            }
        });
    }
    $panel->extend(ExtensionManifestValidator::class, static function (object $check): object {
        try {
            // A class that no longer fits the one it builds on ends PHP for good, and nobody can catch that. So look before loading it.
            $class = new ReflectionClass(ExtensionManifestValidator::class);
            $way = $class->getMethod('fromDirectory');
            $takes = $way->getParameters();
            if ($check::class !== ExtensionManifestValidator::class || $class->isFinal() || $class->isReadOnly() || $class->getConstructor() !== null
                || $way->isFinal() || $way->isStatic() || ! $way->isPublic() || count($takes) !== 1 || (string) $takes[0]->getType() !== 'string'
                || $takes[0]->isPassedByReference() || (string) $way->getReturnType() !== ExtensionManifest::class || $class->hasMethod('keptByByteprint')) {
                return $check;
            }
            require_once __DIR__.'/src/Kept.php';

            return new Byteprint\Admin\Kept;
        } catch (Throwable) {
            return $check;
        }
    });
};
