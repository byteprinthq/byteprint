<?php

namespace Byteprint\Admin;

use FilesystemIterator;
use RecursiveDirectoryIterator;
use RecursiveIteratorIterator;

/**
 * Gives the published files of the extensions an old date. The panel's web server names no lifetime for them, so a browser keeps each for a tenth
 * of its age and asks again for every new one at every visit. They lie in a folder named after their content and never change there: a new version
 * has a new address. `byp` does the same after each change; this is for what somebody switches on in the panel itself.
 */
class Dates
{
    private const int OLD = 1451606400; // 2016-01-01

    public static function settle(): void
    {
        foreach (glob(rtrim((string) config('extensions.assets_directory'), '/\\').'/*/*', GLOB_ONLYDIR) ?: [] as $build) {
            if (preg_match('/^[a-f0-9]{64}$/', basename($build)) !== 1 || is_link($build) || is_link(dirname($build))) {
                continue;
            }
            try {
                foreach (new RecursiveIteratorIterator(new RecursiveDirectoryIterator($build, FilesystemIterator::SKIP_DOTS)) as $file) {
                    if ($file->isFile() && ! $file->isLink() && $file->getMTime() !== self::OLD) {
                        @touch($file->getPathname(), self::OLD);
                    }
                }
            } catch (\Throwable) {
                // It was just taken away. The next look comes soon.
            }
        }
    }
}
