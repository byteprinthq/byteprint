<?php

namespace Byteprint\Admin;

use Illuminate\Contracts\Cache\Repository;
use Illuminate\Support\Facades\Cache;
use Illuminate\Support\Facades\Http;
use Pterodactyl\Services\Extensions\ExtensionRepository;
use Throwable;

/**
 * The extension list byp uses. The panel asks for it at most every six hours, and only when an administrator opens the page; a picture once a week.
 * Kept in files, because pictures have no place in the memory of a cache server.
 */
class Shelf
{
    public const int PICTURE = 1048576;

    private const string LIST = 'https://raw.githubusercontent.com/byteprinthq/list/main/list.json';

    private const int LARGEST = 2097152;

    public function __construct(private readonly ExtensionRepository $extensions) {}

    /** @return array{at: ?int, why: ?string, kits: list<array<string, mixed>>, extensions: list<array<string, mixed>>} */
    public function read(): array
    {
        $address = $this->address();
        if ($address === null) {
            return ['at' => null, 'why' => 'local', 'kits' => [], 'extensions' => []];
        }
        $key = 'byteprint:list:'.sha1($address);
        $kept = $this->keep()->get($key);
        if (is_array($kept) && $kept['at'] > time() - 21600) {
            return $kept;
        }
        $failed = $key.':failed';
        if (! $this->keep()->has($failed)) {
            $list = json_decode((string) $this->fetch($address, self::LARGEST), true);
            if (is_array($list) && ($list['format'] ?? null) === 1 && is_array($list['extensions'] ?? null)) {
                $new = ['at' => time(), 'why' => null, 'kits' => $this->kits($list['kits'] ?? []), 'extensions' => $this->entries($list['extensions'], $address)];
                $this->keep()->put($key, $new, 2592000);

                return $new;
            }
            // Not asked again on every look.
            $this->keep()->put($failed, true, 120);
        }

        // An older answer is better than none.
        return is_array($kept) ? $kept : ['at' => null, 'why' => 'away', 'kits' => [], 'extensions' => []];
    }

    public function picture(string $id, string $name): ?string
    {
        $entry = collect($this->read()['extensions'])->firstWhere('id', $id);
        $icon = $entry['icon'] ?? null;
        if ($icon === null) {
            return null;
        }
        // The other pictures lie beside the icon. A project keeps its icon as PNG, whatever the list says.
        $address = preg_replace('~/[^/]+$~D', $name === 'icon' ? '/icon.png' : "/$name.webp", $icon);
        $key = 'byteprint:picture:'.sha1($address);
        $kept = $this->keep()->get($key);
        if (is_string($kept)) {
            return $kept === '' ? null : base64_decode($kept);
        }
        $bytes = $this->fetch($address, self::PICTURE) ?? ($name === 'icon' && $address !== $icon ? $this->fetch($icon, self::PICTURE) : null);
        $this->keep()->put($key, $bytes === null ? '' : base64_encode($bytes), $bytes === null ? 3600 : 604800);

        return $bytes;
    }

    private function keep(): Repository
    {
        return Cache::store('file');
    }

    /** Null when the list is a file on the machine: the panel does not read files of the machine for this page. */
    private function address(): ?string
    {
        $said = $this->extensions->settings('byteprint')->get('state')['list'] ?? null;
        if (! is_string($said) || $said === '') {
            return self::LIST;
        }

        return str_starts_with($said, 'https://') ? $said : null;
    }

    private function fetch(string $address, int $most): ?string
    {
        try {
            $answer = Http::timeout(8)->connectTimeout(4)->withOptions(['stream' => true, 'allow_redirects' => ['max' => 3, 'protocols' => ['https']]])->get($address);
            if (! $answer->successful()) {
                return null;
            }
            $body = $answer->toPsrResponse()->getBody();
            $bytes = '';
            $end = microtime(true) + 10;
            while (! $body->eof()) {
                $bytes .= $body->read(65536);
                if (strlen($bytes) > $most || microtime(true) > $end) {
                    return null;
                }
            }

            return $bytes;
        } catch (Throwable) {
            return null;
        }
    }

    /** @return list<array<string, mixed>> the newest version of each that was not withdrawn, only what the page shows */
    private function entries(array $all, string $list): array
    {
        $found = [];
        foreach ($all as $one) {
            if (! is_array($one) || ! is_string($one['id'] ?? null) || ! preg_match('/^[a-z0-9-]{1,64}$/D', $one['id']) || ! is_string($one['version'] ?? null) || is_string($one['withdrawn'] ?? null)) {
                continue;
            }
            if (isset($found[$one['id']]) && version_compare($found[$one['id']]['version'], $one['version'], '>=')) {
                continue;
            }
            $text = fn (string $key, int $most): ?string => is_string($one[$key] ?? null) ? mb_substr($one[$key], 0, $most) : null;
            $source = $text('source', 300);
            $found[$one['id']] = [
                'id' => $one['id'], 'version' => mb_substr($one['version'], 0, 40), 'name' => $text('name', 80) ?? $one['id'], 'description' => $text('description', 400),
                'theme' => ($one['type'] ?? null) === 'theme', 'author' => $text('author', 80), 'date' => $text('date', 10), 'notes' => $text('notes', 4000),
                'keywords' => array_slice(array_values(array_filter((array) ($one['keywords'] ?? []), is_string(...))), 0, 20),
                'source' => $source !== null && str_starts_with($source, 'https://') ? $source : null,
                'icon' => $this->icon($one['icon'] ?? null, $list),
            ];
        }
        ksort($found);

        return array_values($found);
    }

    /** Only from where the list itself is, or from GitHub: a list must not send the panel to other machines. */
    private function icon(mixed $icon, string $list): ?string
    {
        if (! is_string($icon) || $icon === '' || strlen($icon) > 400) {
            return null;
        }
        if (! str_contains($icon, '://')) {
            $icon = preg_match('~^[\w./-]+$~D', $icon) && ! str_contains($icon, '..') ? preg_replace('~/[^/]*$~D', '/', $list).ltrim($icon, '/') : '';
        }
        $host = parse_url($icon, PHP_URL_HOST);

        return str_starts_with($icon, 'https://') && ($host === 'raw.githubusercontent.com' || $host === parse_url($list, PHP_URL_HOST)) ? $icon : null;
    }

    /** @return list<array<string, mixed>> */
    private function kits(mixed $all): array
    {
        $kits = [];
        foreach (is_array($all) ? $all : [] as $kit) {
            if (is_array($kit) && is_string($kit['id'] ?? null) && preg_match('/^[a-z0-9-]{1,64}$/D', $kit['id']) && is_array($kit['extensions'] ?? null)) {
                $kits[] = ['id' => $kit['id'], 'name' => mb_substr((string) ($kit['name'] ?? $kit['id']), 0, 80), 'extensions' => array_values(array_filter($kit['extensions'], is_string(...)))];
            }
        }

        return $kits;
    }
}
