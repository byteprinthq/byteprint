<?php

namespace Byteprint\Runtime\__NS__;

use Illuminate\Contracts\View\View;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\Storage;
use Pterodactyl\Models\Egg;
use Pterodactyl\Models\Server;
use Symfony\Component\HttpFoundation\Response;
use Symfony\Component\Mime\MimeTypes;
use Throwable;

/** The extension's own page under Admin, and the files it shares. */
class PageController
{
    private const string EGGS = 'byteprint::eggs';

    public function __construct(private readonly Library $library)
    {
    }

    public function page(Request $request, ?string $target = null, ?string $id = null): Response
    {
        $does = ['GET' => 'index', 'HEAD' => 'index', 'PATCH' => 'update', 'POST' => 'post', 'PUT' => 'put', 'DELETE' => 'delete'][$request->method()] ?? abort(405);
        $answer = $this->run($does, ['target' => $target, 'id' => $id]);

        // After saving, a page answers with "go back to the page": show it again right away.
        if ($answer instanceof RedirectResponse || $answer === null) {
            $answer = $this->run('index', []);
        }
        if ($answer instanceof Response) {
            return $answer;
        }
        $html = $answer instanceof View ? $answer->render() : (string) $answer;

        return response()->json(['html' => $html, 'alerts' => $this->library->takeAlerts()]);
    }

    public function wrapper(string $place): Response
    {
        $html = view()->exists('ext-__ID__::byteprint.'.$place) ? view('ext-__ID__::byteprint.'.$place)->render() : '';

        return response()->json(['html' => $html]);
    }

    /** Which eggs the server pages are for. Nothing chosen means all of them. */
    public function eggs(Request $request): Response
    {
        if ($request->isMethod('PUT')) {
            $chosen = $request->validate(['eggs' => ['present', 'array'], 'eggs.*' => ['integer']])['eggs'];
            $this->library->dbSet('__ID__', self::EGGS, array_values(array_map(intval(...), $chosen)));
        }

        return response()->json([
            'chosen' => $this->library->dbGet('__ID__', self::EGGS, []),
            'eggs' => Egg::query()->orderBy('name')->get(['id', 'name']),
        ]);
    }

    public function shown(Server $server): Response
    {
        $chosen = $this->library->dbGet('__ID__', self::EGGS, []);

        return response()->json(['shown' => $chosen === [] || in_array($server->egg_id, $chosen, true)]);
    }

    /** Files that came with the extension. */
    public function shared(string $path): Response
    {
        $folder = realpath(dirname(__DIR__).'/public');
        $file = $folder === false ? false : realpath($folder.'/'.$path);
        abort_unless($file !== false && str_starts_with($file, $folder.DIRECTORY_SEPARATOR) && is_file($file) && ! str_ends_with(mb_strtolower($file), '.php'), 404);

        return response()->file($file, ['Content-Type' => $this->type($file), 'Cache-Control' => 'public, max-age=3600']);
    }

    /** Files the extension wrote while running. People may have sent them, so a browser must not run them. */
    public function stored(string $path): Response
    {
        $disk = Storage::disk('byteprint:__ID__');
        try {
            abort_unless($disk->fileExists($path), 404);
        } catch (Throwable) {
            abort(404);
        }

        return response($disk->get($path), 200, [
            'Content-Type' => $this->type($path),
            'Content-Security-Policy' => "default-src 'none'; style-src 'unsafe-inline'; sandbox",
        ]);
    }

    private function type(string $path): string
    {
        return MimeTypes::getDefault()->getMimeTypes(mb_strtolower(pathinfo($path, PATHINFO_EXTENSION)))[0] ?? 'application/octet-stream';
    }

    /** @param array<string, mixed> $values */
    private function run(string $does, array $values): mixed
    {
        $conf = require __DIR__.'/conf.php';
        if ($conf['controller'] !== null) {
            require_once dirname(__DIR__).'/admin/controller.php';
            abort_unless(method_exists($conf['controller'], $does), 405);

            return app()->call([app($conf['controller']), $does], $values);
        }
        abort_unless($does === 'index', 405);

        return view()->exists('ext-__ID__::admin.index') ? view('ext-__ID__::admin.index') : '';
    }
}
