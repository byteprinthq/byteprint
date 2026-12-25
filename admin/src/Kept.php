<?php

namespace Byteprint\Admin;

use Pterodactyl\Services\Extensions\ExtensionManifest;
use Pterodactyl\Services\Extensions\ExtensionManifestValidator;
use Pterodactyl\Services\Themes\ThemeDefinition;
use Pterodactyl\Services\Themes\ThemeSetting;
use ReflectionClass;

/**
 * The panel's own check of an extension's description, asked once for each text and then remembered. See early.php.
 * Remembered is only what the check let through, only for what lies in the folder of the extensions, and only as long as the text, the panel's
 * files that check it and PHP are the same. What the check refuses is checked again each time.
 */
class Kept extends ExtensionManifestValidator
{
    private const string FILE = 'byteprint-extensions.php';

    /** @var array<string, array{0: string, 1: string}>|null folder => [what it was made from, the description as the panel keeps it] */
    private ?array $kept = null;

    private ?string $stamp = null;

    private bool $new = false;

    public function fromDirectory(string $directory): ExtensionManifest
    {
        $place = rtrim($directory, '/\\');
        $file = $place.DIRECTORY_SEPARATOR.ExtensionManifest::FILENAME;
        $text = dirname($place) === rtrim((string) config('extensions.directory'), '/\\') && is_file($file) ? @file_get_contents($file) : false;
        if ($text === false) {
            return parent::fromDirectory($directory);
        }
        $composer = is_file($place.'/composer.json') ? (string) @file_get_contents($place.'/composer.json') : '';
        $made = hash('xxh128', implode("\0", [$this->stamp(), $place, strlen($text), $text, $composer]));

        $this->kept ??= $this->read();
        $id = basename($place);
        if (($this->kept[$id][0] ?? '') === $made) {
            $manifest = $this->wake($this->kept[$id][1]);
            if ($manifest !== null && $manifest->directory === $place) {
                return $manifest;
            }
        }

        $manifest = parent::fromDirectory($directory);
        $asleep = serialize($manifest);
        // A new version of the panel may put parts into a description that this does not know. Then it is not kept.
        if ($this->wake($asleep) != $manifest) {
            return $manifest;
        }
        $this->kept[$id] = [$made, $asleep];
        if (! $this->new) {
            $this->new = true;
            register_shutdown_function($this->write(...));
        }

        return $manifest;
    }

    private function wake(string $asleep): ?ExtensionManifest
    {
        try {
            $manifest = @unserialize($asleep, ['allowed_classes' => $this->parts()]);

            return $manifest instanceof ExtensionManifest ? $manifest : null;
        } catch (\Throwable) {
            return null;
        }
    }

    /** @return list<class-string> the classes a description is made of: the panel's, beside the description itself */
    private function parts(): array
    {
        return [ExtensionManifest::class, ThemeDefinition::class, ThemeSetting::class];
    }

    /** Changes with everything that has a say in the check, beside the description. */
    private function stamp(): string
    {
        return $this->stamp ??= implode('|', [
            '1', PHP_VERSION, (string) config('app.version'),
            ...array_map(static function (string $class): string {
                $file = class_exists($class) ? (string) (new ReflectionClass($class))->getFileName() : '';

                return $file === '' ? '' : filemtime($file).'.'.filesize($file);
            }, [ExtensionManifestValidator::class, ...$this->parts()]),
        ]);
    }

    /** @return array<string, array{0: string, 1: string}> */
    private function read(): array
    {
        try {
            $file = app()->bootstrapPath('cache/'.self::FILE);
            $kept = is_file($file) ? @include $file : [];

            return is_array($kept) ? array_filter($kept, static fn ($one): bool => is_array($one) && is_string($one[0] ?? null) && is_string($one[1] ?? null)) : [];
        } catch (\Throwable) {
            return [];
        }
    }

    private function write(): void
    {
        // Taken away meanwhile, or this very request brought an older Byteprint that has no such class.
        if (! class_exists(Quick::class) || (Quick::$gone ?? false)) {
            return;
        }
        $folder = rtrim((string) config('extensions.directory'), '/\\');
        $kept = array_filter($this->kept ?? [], static fn (string $id): bool => is_file($folder.'/'.$id.'/'.ExtensionManifest::FILENAME), ARRAY_FILTER_USE_KEY);
        ksort($kept);
        Quick::put(app()->bootstrapPath('cache/'.self::FILE), "<?php // Made by Byteprint, can be deleted at any time: the checked descriptions of the extensions.\nreturn ".var_export($kept, true).";\n");
    }
}
