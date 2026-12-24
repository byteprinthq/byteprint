<?php

namespace Byteprint\Runtime\__NS__;

use Illuminate\Support\Collection;
use Illuminate\Support\HtmlString;
use Pterodactyl\Services\Extensions\ExtensionRepository;
use Pterodactyl\Services\Extensions\ExtensionSettings;

/** What your PHP gets as $byteprint. Also there as $blueprint, for code that comes from v1. */
class Library
{
    /** @var list<array{type: string, message: string}> */
    private array $alerts = [];

    public function __construct(private readonly ExtensionRepository $extensions, private readonly string $id, private readonly string $folder)
    {
    }

    // Values that stay

    public function dbGet(string $table, string $record, mixed $default = null): mixed
    {
        return $this->store($table)->get($this->key($table, $record)) ?? $default;
    }

    /** @param list<string> $records */
    public function dbGetMany(string $table, array $records = [], mixed $default = null): array
    {
        if ($records === []) {
            $all = $table === $this->id || $this->extension($table) ? $this->store($table)->all() : $this->store($table)->getByPrefix($table.'::');

            // Values of Byteprint itself and of other tables are not part of this one.
            return array_filter($all, fn (string $key): bool => ! str_contains($key, '::'), ARRAY_FILTER_USE_KEY);
        }

        return array_combine($records, array_map(fn (string $record): mixed => $this->dbGet($table, $record, $default), $records));
    }

    public function dbSet(string $table, string $record, mixed $value): void
    {
        $this->store($table)->set($this->key($table, $record), $value);
    }

    /** @param array<string, mixed> $records */
    public function dbSetMany(string $table, array $records): void
    {
        $values = [];
        foreach ($records as $record => $value) {
            $values[$this->key($table, (string) $record)] = $value;
        }
        $this->store($table)->setMany($values);
    }

    /** Keeps a password or token encrypted in the database. dbGet reads it like any other. */
    public function dbSetSecret(string $table, string $record, mixed $value): void
    {
        $this->store($table)->setSecret($this->key($table, $record), $value);
    }

    public function dbForget(string $table, string $record): bool
    {
        $there = array_key_exists($this->key($table, $record), $this->store($table)->all());
        $this->store($table)->forget($this->key($table, $record));

        return $there;
    }

    /** @param list<string> $records */
    public function dbForgetMany(string $table, array $records): bool
    {
        return in_array(true, array_map(fn (string $record): bool => $this->dbForget($table, $record), $records), true);
    }

    public function dbForgetAll(string $table): bool
    {
        return $this->dbForgetMany($table, array_map(strval(...), array_keys($this->dbGetMany($table))));
    }

    /** Takes back this extension's own migrations, never those of the panel or of others. For a script that cleans up on removal. */
    public function dropTables(): void
    {
        app('migrator')->reset([$this->folder.'/database/migrations']);
    }

    // Messages on the extension's admin page

    public function alert(string $type, string $message): void
    {
        $this->alerts[] = ['type' => in_array($type, ['info', 'warning', 'danger', 'success'], true) ? $type : 'info', 'message' => $message];
    }

    public function notify(string $text): void
    {
        $this->alert('info', $text);
    }

    /** Does nothing, as in v1 since the end of 2024. Use alert(). */
    public function notifyAfter(mixed $delay, mixed $text): void
    {
    }

    /** Does nothing, as in v1 since the end of 2024. Use alert(). */
    public function notifyNow(mixed $text): void
    {
    }

    /** @return list<array{type: string, message: string}> */
    public function takeAlerts(): array
    {
        [$alerts, $this->alerts] = [$this->alerts, []];

        return $alerts;
    }

    // Other extensions

    public function extension(string $identifier): bool
    {
        return in_array($identifier, $this->extensions(), true);
    }

    /** @return list<string> */
    public function extensions(): array
    {
        return $this->extensions->configuredEnabled()->map(fn ($manifest): string => $manifest->id)->values()->all();
    }

    public function extensionConfig(string $identifier): ?array
    {
        $manifest = $this->extensions->configuredEnabled()->first(fn ($manifest): bool => $manifest->id === $identifier);
        if ($manifest === null) {
            return null;
        }

        $all = json_decode((string) file_get_contents($manifest->path('extension.json')), true);

        return ['info' => [
            'name' => $manifest->name, 'identifier' => $manifest->id, 'description' => $all['description'] ?? '',
            'version' => $manifest->version, 'target' => $all['requires']['panel'] ?? '', 'author' => $all['author'] ?? '', 'icon' => $manifest->icon ?? '',
        ]];
    }

    public function extensionsConfigs(): Collection
    {
        return collect($this->extensions())->map(fn (string $id): ?array => $this->extensionConfig($id))->filter()->values();
    }

    /** What a shop on the internet says about an extension. Byteprint asks nobody, so there is never an answer. */
    public function extensionMetadata(string $identifier): ?array
    {
        return null;
    }

    // Files

    public function importStylesheet(string $url): HtmlString
    {
        return new HtmlString('<link rel="stylesheet" href="'.e($this->fresh($url)).'">');
    }

    public function importScript(string $url): HtmlString
    {
        return new HtmlString('<script src="'.e($this->fresh($url)).'"></script>');
    }

    public function fileRead(string $path): string
    {
        return is_file($path) && is_readable($path) ? (string) file_get_contents($path) : '';
    }

    public function fileMake(string $path): void
    {
        file_put_contents($path, '');
    }

    public function fileWipe(string $path): bool
    {
        if (is_link($path) || is_file($path)) {
            return unlink($path);
        }
        if (! is_dir($path)) {
            return false;
        }
        foreach (array_diff(scandir($path) ?: [], ['.', '..']) as $name) {
            $this->fileWipe($path.DIRECTORY_SEPARATOR.$name);
        }

        return rmdir($path);
    }

    private function fresh(string $url): string
    {
        return $url.(str_contains($url, '?') ? '&' : '?').'v='.filemtime($this->folder.'/extension.json');
    }

    private function store(string $table): ExtensionSettings
    {
        return $this->extensions->settings($table !== $this->id && $this->extension($table) ? $table : $this->id);
    }

    private function key(string $table, string $record): string
    {
        return $table === $this->id || $this->extension($table) ? $record : $table.'::'.$record;
    }
}
