<?php

namespace Byteprint\Admin;

use Illuminate\Contracts\Foundation\Application;

/**
 * Keeps the line that starts early.php in bootstrap/cache/packages.php, the panel's list of packages. That list is made new by the panel at each
 * start of its container and by `php artisan package:discover`; the first request afterwards puts the line back. The line looks for the file
 * first, so a panel without Byteprint does not notice it.
 */
class Quick
{
    private const string MARK = '/* byteprint: early */';

    public static function keep(Application $app): void
    {
        if (defined('BYTEPRINT_EARLY')) {
            return;
        }
        try {
            $list = $app->getCachedPackagesPath();
            $early = dirname(__DIR__).'/early.php';
            $text = is_file($list) ? (string) @file_get_contents($list) : '';
            if (! is_file($early) || preg_match('/^<\?php\s+return\b/', $text) !== 1 && ! str_starts_with($text, '<?php '.self::MARK)) {
                return;
            }
            $file = var_export($early, true);
            $line = '<?php '.self::MARK." if (is_file($file)) { try { (require $file)(); } catch (\\Throwable) {} }\n";
            // The list as the panel made it, without a line from before that led somewhere else.
            $own = str_starts_with($text, '<?php '.self::MARK) ? '<?php '.substr($text, (int) strpos($text, "\n") + 1) : $text;
            $whole = $line.preg_replace('/^<\?php\s+/', '', $own);
            if ($whole === $text) {
                self::forget($list);

                return;
            }
            self::put($list, $whole);
        } catch (\Throwable $e) {
            error_log('[byteprint] '.$e->getMessage());
        }
    }

    /** Set when this request took everything away: then nothing is written after it. */
    public static bool $gone = false;

    /** Takes the line and the remembered descriptions away again. */
    public static function drop(Application $app): void
    {
        self::$gone = true;
        try {
            $list = $app->getCachedPackagesPath();
            $text = is_file($list) ? (string) @file_get_contents($list) : '';
            if (str_starts_with($text, '<?php '.self::MARK)) {
                self::put($list, '<?php '.substr($text, (int) strpos($text, "\n") + 1));
            }
            @unlink($app->bootstrapPath('cache/byteprint-extensions.php'));
        } catch (\Throwable $e) {
            error_log('[byteprint] '.$e->getMessage());
        }
    }

    /** Writes a file at once and whole, or not at all. Only as the user the folder belongs to, so that the panel can always write it again. */
    public static function put(string $file, string $text): bool
    {
        $folder = dirname($file);
        if (! is_writable($folder) || ($new = @tempnam($folder, '.byp')) === false) {
            return false;
        }
        if (dirname($new) !== $folder || fileowner($new) !== fileowner($folder) || file_put_contents($new, $text) !== strlen($text)
            || ! chmod($new, is_file($file) ? fileperms($file) & 0777 : 0640) || ! rename($new, $file)) {
            @unlink($new);

            return false;
        }
        self::forget($file);

        return true;
    }

    /** PHP may still know the file as it was. */
    private static function forget(string $file): void
    {
        clearstatcache(true, $file);
        if (function_exists('opcache_invalidate')) {
            @opcache_invalidate($file, true);
        }
    }
}
