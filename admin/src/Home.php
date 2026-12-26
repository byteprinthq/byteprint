<?php

namespace Byteprint\Admin;

use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Http\Response;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;
use Pterodactyl\Models\Egg;
use Pterodactyl\Services\Extensions\ExtensionManifest;
use Pterodactyl\Services\Extensions\ExtensionPermissionRegistry;
use Pterodactyl\Services\Extensions\ExtensionRepository;
use Pterodactyl\Services\Extensions\ExtensionSettingsRegistry;

/** What the page Byteprint shows. It only reads: whatever changes something goes through the panel's own addresses or through byp. */
class Home
{
    /** Games with extensions of their own, and how their eggs are recognised by name, start line or image. */
    private const array GAMES = [
        'minecraft' => '/minecraft|bukkit|spigot|paper(mc)?\b|purpur|fabric|neoforge|forge|sponge|velocity|waterfall|bungee|bedrock|pocketmine|nukkit/',
        'rust' => '/rustdedicated|^rust\b/',
        'ark' => '/shootergame|arkascended|\bark\b/',
        'zomboid' => '/zomboid/',
        'satisfactory' => '/satisfactory|factoryserver/',
        'fivem' => '/fxserver|fivem|redm|citizenfx/',
    ];

    public function notes(ExtensionRepository $extensions, ExtensionSettingsRegistry $settings): JsonResponse
    {
        $own = $extensions->settings('byteprint');

        return new JsonResponse([
            'panel' => config('app.version'),
            'php' => PHP_VERSION,
            'state' => $own->get('state'),
            'begun' => $own->get('begun') ?: null,
            'doctor' => $own->get('doctor'),
            // Switched off by the guard. Once it is on again, or gone, there is nothing left to say.
            'stopped' => $this->stopped($own->get('stopped'), $extensions),
            // Extensions with pages of their own under Admin: they open from here.
            'pages' => (object) $extensions->configuredEnabled()->map(fn (ExtensionManifest $one): array => $this->pages($one, 'admin'))->filter()->all(),
            // Those with a form on the page Extensions of the panel.
            'forms' => $extensions->configuredEnabled()->keys()->filter(fn (string $id): bool => rescue(fn (): bool => $settings->get($id) !== null, false, false))->values()->all(),
            'games' => $this->games(),
            'waiting' => $this->waiting($extensions),
            'icons' => hash('xxh3', $extensions->discovered()->map(fn (ExtensionManifest $one): string => "$one->id $one->version")->implode(',')),
        ]);
    }

    private function stopped(mixed $notes, ExtensionRepository $extensions): array
    {
        $on = $extensions->configuredEnabled();

        return array_values(array_filter(is_array($notes) ? $notes : [], static fn ($one): bool => is_array($one) && isset($one['id']) && $extensions->discovered()->has($one['id']) && ! $on->has($one['id'])));
    }

    /** What others offer. Asked by the panel, never by the browser. */
    public function shelf(Shelf $shelf): JsonResponse
    {
        return new JsonResponse($shelf->read());
    }

    public function one(string $id, ExtensionRepository $extensions, ExtensionPermissionRegistry $rights): JsonResponse
    {
        $one = $extensions->discovered()->get($id);
        abort_if($one === null, 404);
        $about = json_decode((string) $this->text($one, 'extension.json'), true) ?: [];
        $plans = json_decode((string) $this->text($one, 'plans.json'), true);
        $games = is_array($plans) ? ($plans['games'] ?? null) : null;
        $links = [];
        foreach (['website', 'source'] as $kind) {
            $link = $about[$kind] ?? null;
            if (is_string($link) && preg_match('~^https://[^\s"<>]{3,300}$~D', $link)) {
                $links[$kind] = $link;
            }
        }

        return new JsonResponse([
            'license' => is_string($about['license'] ?? null) ? mb_substr($about['license'], 0, 80) : null,
            'links' => (object) $links,
            'pictures' => $this->pictures($one),
            'server' => $this->pages($one, 'server'),
            'account' => $this->pages($one, 'account'),
            'games' => is_array($games) ? array_values(array_filter($games, is_string(...))) : $games,
            'plans' => $extensions->configuredEnabled()->has('plans'),
            'rights' => array_values($rights->all()[ExtensionPermissionRegistry::group($id)]['keys'] ?? []),
            'needs' => array_keys((array) ($about['requires']['extensions'] ?? [])),
            'needed' => $extensions->configuredEnabled()->filter(fn (ExtensionManifest $other): bool => isset($this->needs($other)[$id]))->map(fn (ExtensionManifest $other): string => $other->name)->values()->all(),
            'news' => $this->news($one),
            'tables' => $this->tables($one),
            'folder' => $one->directory,
            'settings' => DB::table('extension_settings')->where('extension', $id)->count(),
        ]);
    }

    /** The icons of all that is installed in one answer: forty answers of the panel take far longer than one. */
    public function icons(ExtensionRepository $extensions): Response
    {
        $icons = $extensions->discovered()->map(function (ExtensionManifest $one): ?string {
            $bytes = preg_match('/\.(png|webp|jpe?g)$/iD', (string) $one->icon) === 1 ? $this->text($one, $one->icon, 65536) : null;
            $bytes ??= $this->text($one, 'art/icon.png', 65536);
            $kind = $bytes === null ? null : (@getimagesizefromstring($bytes)['mime'] ?? null);

            return in_array($kind, ['image/png', 'image/webp', 'image/jpeg'], true) ? "data:$kind;base64,".base64_encode($bytes) : null;
        })->filter()->all();

        // The address changes with every version, so the browser may keep it.
        return new Response(json_encode((object) $icons, JSON_THROW_ON_ERROR), 200, ['Content-Type' => 'application/json', 'Cache-Control' => 'private, max-age=604800']);
    }

    /** A picture an extension brings along, or the one its entry in the list names. */
    public function picture(Request $request, string $id, string $name, ExtensionRepository $extensions, Shelf $shelf): Response
    {
        $one = $extensions->discovered()->get($id);
        $bytes = null;
        $own = $name === 'icon' && preg_match('/\.(png|webp|jpe?g)$/iD', (string) $one?->icon) === 1 ? [$one->icon] : ["art/$name.webp", "art/$name.png"];
        foreach ($one === null ? [] : $own as $file) {
            $bytes ??= $this->text($one, $file, Shelf::PICTURE);
        }
        $bytes ??= $shelf->picture($id, $name);
        $kind = $bytes === null ? null : (@getimagesizefromstring($bytes)['mime'] ?? null);
        abort_unless(in_array($kind, ['image/png', 'image/webp', 'image/jpeg'], true), 404);

        return new Response($bytes, 200, ['Content-Type' => $kind, 'Cache-Control' => 'private, max-age=604800', 'X-Content-Type-Options' => 'nosniff']);
    }

    /** @return list<array{path: string, label: string}> */
    private function pages(ExtensionManifest $one, string $area): array
    {
        return collect($one->screens)
            ->filter(fn (array $screen): bool => $screen['area'] === $area && isset($screen['nav']) && ! str_contains($screen['path'], '$'))
            ->map(fn (array $screen): array => ['path' => $screen['path'], 'label' => $screen['nav']['label'] ?? $one->name])
            ->values()->all();
    }

    /**
     * Those that can do nothing before somebody gives them a key, a first entry or a choice.
     *
     * @return list<string>
     */
    private function waiting(ExtensionRepository $extensions): array
    {
        $has = fn (string $extension, string $key): bool => DB::table('extension_settings')->where(['extension' => $extension, 'key' => $key])->exists();
        $first = [
            'zrzurbot' => fn (): bool => $has('zrzurbot', 'token'),
            'node' => fn (): bool => $has('node', 'link'),
            'signup' => fn (): bool => $has('signup', 'options'),
            'signin' => fn (): bool => DB::table('signin_providers')->where('enabled', true)->exists(),
            'shop' => fn (): bool => DB::table('shop_products')->exists(),
            'subdomains' => fn (): bool => DB::table('subdomains_domains')->exists(),
        ];

        // One that keeps its things another way by now is simply not said to wait.
        return $extensions->configuredEnabled()->keys()->filter(fn (string $id): bool => isset($first[$id]) && ! rescue($first[$id], true, false))->values()->all();
    }

    /** The games people really play here, most servers first. */
    private function games(): array
    {
        $count = [];
        foreach (Egg::query()->withCount('servers')->get() as $egg) {
            $servers = (int) $egg->getAttribute('servers_count');
            if ($servers === 0) {
                continue;
            }
            $text = strtolower($egg->name."\n".$egg->startup."\n".implode(' ', (array) $egg->docker_images));
            foreach (self::GAMES as $game => $words) {
                if (preg_match($words, $text)) {
                    $count[$game] = ($count[$game] ?? 0) + $servers;
                    break;
                }
            }
        }
        arsort($count);

        return array_keys($count);
    }

    /** @return array<string, mixed> */
    private function needs(ExtensionManifest $one): array
    {
        return (array) (json_decode((string) $this->text($one, 'extension.json'), true)['requires']['extensions'] ?? []);
    }

    /** @return list<string> the names of its pictures, the main one first */
    private function pictures(ExtensionManifest $one): array
    {
        $names = array_map(fn (string $file): string => basename($file, '.webp'), glob($one->path('art').'/*.webp') ?: []);
        $names = array_values(array_filter($names, fn (string $name): bool => $name !== 'icon' && preg_match('/^[a-z0-9-]{1,40}$/D', $name) === 1));
        // The page first, the phone and other languages last.
        $place = fn (string $name): int => ['page' => 0, 'admin' => 1, 'phone' => 8, 'arabic' => 9][$name] ?? 5;
        usort($names, fn (string $a, string $b): int => [$place($a), $a] <=> [$place($b), $b]);

        return array_slice($names, 0, 12);
    }

    /** The newest part of its CHANGELOG.md. */
    private function news(ExtensionManifest $one): ?string
    {
        $parts = preg_split('/^## .*$/m', (string) $this->text($one, 'CHANGELOG.md'), 3);

        return isset($parts[1]) && trim($parts[1]) !== '' ? mb_substr(trim($parts[1]), 0, 4000) : null;
    }

    /** @return list<string> the tables it made in the database of the panel */
    private function tables(ExtensionManifest $one): array
    {
        $names = [];
        foreach (glob($one->path('database', 'migrations').'/*.php') ?: [] as $file) {
            if (preg_match_all('/Schema::create\(\s*[\'"]([A-Za-z0-9_]{1,64})[\'"]/', (string) file_get_contents($file), $found)) {
                $names = [...$names, ...$found[1]];
            }
        }
        $names = array_values(array_unique($names));
        sort($names);

        return array_values(array_filter($names, fn (string $name): bool => rescue(fn (): bool => Schema::hasTable($name), false, false)));
    }

    /** A file of the extension, never one outside its folder. */
    private function text(ExtensionManifest $one, string $file, int $most = 262144): ?string
    {
        $root = realpath($one->directory);
        $path = realpath($one->directory.'/'.$file);
        if ($root === false || $path === false || ! str_starts_with($path, $root.DIRECTORY_SEPARATOR) || ! is_file($path) || filesize($path) > $most) {
            return null;
        }

        return file_get_contents($path) ?: null;
    }
}
