<?php

namespace Byteprint\Admin;

use Illuminate\Contracts\Foundation\Application;
use Pterodactyl\Contracts\Extensions\SetsExtensionEnabled;
use Pterodactyl\Contracts\Themes\ActivatesThemes;
use Pterodactyl\Services\Extensions\ExtensionRepository;

/**
 * The panel catches everything an extension throws. One thing nobody can catch: PHP refuses to load a class, because the one it builds on
 * looks different in a new version of the panel or of PHP. Then PHP ends at once, and it does so again on every page.
 * This looks at how each request ended. If PHP stopped in the file of an extension, that extension is switched off by the panel's own way
 * and a note says why, so the next page opens. Its settings and data stay.
 *
 * Limits: extensions load by the alphabet, after the ones they need. One that stops PHP while an earlier one than "byteprint" starts is not
 * seen from here; `byp doctor --find` finds it from outside.
 */
class Guard
{
    private const int FINAL = E_ERROR | E_PARSE | E_CORE_ERROR | E_COMPILE_ERROR;

    /** Those say nothing about the extension fitting: too much work, not the wrong class. */
    private const string OTHER = '/^(Allowed memory size|Maximum execution time|Out of memory|Maximum call stack|Uncaught )/';

    public static function watch(Application $app): void
    {
        register_shutdown_function(static function () use ($app): void {
            $end = error_get_last();
            if ($end !== null && $end['type'] & self::FINAL && preg_match(self::OTHER, $end['message']) !== 1) {
                try {
                    self::ended($app, $end['message'], $end['file']);
                } catch (\Throwable $e) {
                    error_log('[byteprint] '.$e->getMessage());
                }
            }
        });
    }

    private static function ended(Application $app, string $message, string $file): void
    {
        $extensions = $app->make(ExtensionRepository::class);
        $root = str_replace('\\', '/', realpath($extensions->directory()) ?: $extensions->directory()).'/';
        $file = str_replace('\\', '/', $file);
        $id = str_starts_with($file, $root) ? explode('/', substr($file, strlen($root)))[0] : '';
        $extensions->flushDiscovery();
        $on = $extensions->configuredEnabled();
        if ($id === '' || $id === 'byteprint' || ! $on->has($id)) {
            return;
        }
        $reason = mb_substr(strtok($message, "\n").' ('.substr($file, strlen($root)).')', 0, 600);
        // On its own page only that page is missing. The panel notes it, and nothing has to be switched off.
        if (! $app->runningInConsole() && preg_match('~/extensions/'.preg_quote($id, '~').'(/|$)~', (string) $app->make('request')->getPathInfo()) === 1) {
            $extensions->recordFailure($id, $reason);

            return;
        }
        // The active theme gives way first, then what needs this one, then this one.
        $off = [];
        $down = static function (string $one) use (&$down, &$off, $on, $app): void {
            if (isset($off[$one])) {
                return;
            }
            $off[$one] = $on->get($one)->name;
            foreach ($on as $other) {
                if (isset($other->dependencies()[$one])) {
                    $down($other->id);
                }
            }
            if ($on->get($one)->isTheme()) {
                rescue(fn () => $app->make(\Pterodactyl\Services\Themes\ThemeRepository::class)->active() === $one && $app->make(ActivatesThemes::class)->activate('classic'));
            }
            $app->make(SetsExtensionEnabled::class)->setEnabled($one, false);
        };
        $down($id);
        $own = $extensions->settings('byteprint');
        $kept = array_filter((array) $own->get('stopped'), static fn ($note): bool => is_array($note) && ($note['id'] ?? '') !== $id);
        $own->set('stopped', array_slice([['id' => $id, 'names' => array_values($off), 'version' => $on->get($id)->version, 'reason' => $reason, 'panel' => config('app.version'), 'php' => PHP_VERSION, 'time' => time()], ...$kept], 0, 20));
    }
}
