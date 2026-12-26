<?php
// What extensions ask of the panel and of Wings, and whether they still get it. byp doctor, the inventory and the nightly check use this one file.
//   php needs.php facts [<needs.json>]              what this panel has: classes, columns, addresses, SDK, places. Kept in kit/panel.json as the last panel all was tried on
//   php needs.php read - <folder>...                what the extensions in these folders use, as far as this panel has it, with where
//   php needs.php check <facts.json> <needs.json>   of such a list, what this panel does not have any more
//   php needs.php wings <old> <new> <needs.json>    two folders with the source of Wings: which of its addresses and answers are gone
//   php needs.php doctor <facts.json> [<id>...]     for the extensions that are on: what is gone, and which class PHP refuses to load
//   php needs.php load <id,id> [<class to skip>...] loads every class of these extensions (doctor starts it as a process of its own)
// Instead of <facts.json> a dash: byp hands them over behind the end of this file.
// Runs in the folder of a panel, with its extensions off. It reads and never changes anything.
declare(strict_types=1);

ini_set('display_errors', 'stderr');
ini_set('memory_limit', '512M');
putenv('PTERODACTYL_EXTENSIONS_ENABLED=false');
$_ENV['PTERODACTYL_EXTENSIONS_ENABLED'] = $_SERVER['PTERODACTYL_EXTENSIONS_ENABLED'] = 'false';
$loader = require 'vendor/autoload.php';
$app = require 'bootstrap/app.php';
$app->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();

use Illuminate\Database\Eloquent\Model;
use Illuminate\Support\Facades\Route;
use Illuminate\Support\Facades\Schema;

const FACADE = 'Illuminate\Support\Facades\Facade';
const ONE = ['first', 'find', 'firstOrFail', 'findOrFail', 'sole', 'firstOrNew', 'firstOrCreate', 'updateOrCreate', 'create', 'make', 'firstWhere', 'fresh', 'forceCreate', 'createQuietly', 'last', 'pop', 'shift', 'findOr', 'firstOr'];
const MANY = ['get', 'all', 'paginate', 'simplePaginate', 'cursor', 'lazy', 'lazyById', 'findMany'];
const NAMES = ['where', 'orWhere', 'whereNot', 'whereIn', 'whereNotIn', 'whereNull', 'whereNotNull', 'whereBetween', 'whereDate', 'whereLike', 'orderBy', 'orderByDesc', 'pluck', 'value', 'select', 'addSelect', 'increment', 'decrement', 'max', 'min', 'sum', 'avg', 'groupBy', 'get', 'first', 'latest', 'oldest', 'whereColumn', 'on', 'join', 'leftJoin', 'distinct', 'count', 'keyBy', 'sortBy', 'firstWhere', 'only', 'whereIntegerInRaw'];
const KEYS = ['where', 'update', 'insert', 'create', 'forceCreate', 'insertGetId', 'updateOrInsert', 'updateOrCreate', 'upsert', 'forceFill', 'fill', 'firstOrCreate', 'firstOrNew', 'insertOrIgnore', 'updateQuietly', 'setAttribute', 'getAttribute', 'getRawOriginal', 'wasChanged', 'isDirty', 'getOriginal'];

/** What this panel has, for things that only a list can tell. */
final class Facts
{
    public array $columns = [];
    public array $routes = [];
    public array $names = [];
    public array $modules = [];
    public array $places = [];
    public array $marks = [];
    public string $text = '';

    public static function here(): self
    {
        $f = new self;
        foreach (Schema::getTables(Schema::getCurrentSchemaName()) as $table) {
            $f->columns[$table['name']] = Schema::getColumnListing($table['name']);
        }
        ksort($f->columns);
        foreach (Route::getRoutes() as $route) {
            foreach ($route->methods() as $method) {
                if ($method !== 'HEAD') $f->routes[$method.' /'.ltrim(preg_replace('/\{[^}]*\}/', '{}', $route->uri()), '/')] = true;
            }
            if ($route->getName()) $f->names[$route->getName()] = true;
        }
        $f->routes = array_keys($f->routes);
        $f->names = array_keys($f->names);
        sort($f->routes);
        sort($f->names);
        $f->front();

        return $f;
    }

    /** The parts, places and marks of the pages: from the built files, or from the source when nothing is built. */
    private function front(): void
    {
        $built = json_decode((string) @file_get_contents('public/assets/manifest.json'), true) ?: [];
        foreach (Pterodactyl\Services\Helpers\AssetHashService::EXTENSION_RUNTIME_IMPORTS as $module => $source) {
            $names = [];
            if (isset($built[$source])) {
                $code = (string) file_get_contents('public/assets/'.$built[$source]['file']);
                preg_match_all('/export\s*\{([^}]*)\}/', $code, $found);
                foreach (explode(',', implode(',', $found[1])) as $one) $names[] = trim(preg_replace('/^.*\sas\s/', '', $one));
                if (preg_match('/export\s+default|export\{[^}]*as default/', $code)) $names[] = 'default';
            } elseif (is_file($source)) {
                $names = self::exports($source);
            }
            $names = array_values(array_unique(array_filter($names)));
            sort($names);
            if ($names !== []) $this->modules[$module] = $names;
        }
        if ($built !== []) {
            foreach ([...glob('public/assets/*.js'), ...glob('public/assets/*.css')] as $file) $this->text .= file_get_contents($file)."\n";
        } else {
            $all = new RecursiveIteratorIterator(new RecursiveDirectoryIterator('resources/scripts', FilesystemIterator::SKIP_DOTS));
            foreach ($all as $file) if (preg_match('/(?<!\.spec)\.(tsx?|css)$/', $file->getFilename())) $this->text .= file_get_contents($file->getPathname())."\n";
        }
        // The list of the places: one array of names in the source, one text with commas in the built file.
        preg_match_all('/nav\.items\.before(?:[\'"`\s,]+[a-zA-Z]+(?:\.[a-zA-Z]+)+)+/', $this->text, $lists);
        foreach ($lists[0] as $list) {
            preg_match_all('/([a-zA-Z.]+)/', $list, $found);
            if (count($found[1]) > count($this->places)) $this->places = $found[1];
        }
    }

    /** What a module of the source gives away. A name that comes from a package cannot be followed; such a module is left out. */
    private static function exports(string $file, array $seen = []): array
    {
        if (isset($seen[$file])) return [];
        $seen[$file] = true;
        $code = preg_replace('~/\*.*?\*/|^\s*//.*$~ms', '', (string) file_get_contents($file));
        $names = [];
        preg_match_all('/export\s+(?:type\s+)?\{([^}]*)\}/', $code, $found);
        foreach (explode(',', implode(',', $found[1])) as $one) $names[] = trim(preg_replace('/^.*\sas\s|^\s*type\s/s', '', trim($one)));
        preg_match_all('/export\s+(?:declare\s+|async\s+|abstract\s+)*(?:const|let|function\*?|class|enum)\s+([A-Za-z_$][\w$]*)/', $code, $found);
        $names = array_merge($names, $found[1]);
        preg_match_all('/export\s+const\s+\{([^}]*)\}/s', $code, $found);
        foreach (explode(',', implode(',', $found[1])) as $one) $names[] = trim(preg_replace('/^.*:\s*/s', '', $one));
        if (preg_match('/export\s+default/', $code)) $names[] = 'default';
        preg_match_all('/export\s+\*\s+from\s+[\'"]([^\'"]+)[\'"]/', $code, $found);
        foreach ($found[1] as $from) {
            $path = str_starts_with($from, '@/') ? 'resources/scripts/'.substr($from, 2) : (str_starts_with($from, '.') ? dirname($file).'/'.$from : null);
            if ($path === null) return [];
            foreach (['', '.ts', '.tsx', '/index.ts', '/index.tsx'] as $end) {
                if (is_file($path.$end)) { array_push($names, ...self::exports($path.$end, $seen)); break; }
            }
        }

        return array_values(array_filter($names, fn (string $n): bool => preg_match('/^[\w$]+$/', $n) === 1));
    }
}

/** Reads the PHP of one extension and follows the types as far as they are written down. */
final class Reader
{
    public array $needs = [];
    private array $own = [];      // class => [props, methods, parent, uses]
    private array $spaces = [];
    private array $t = [];
    private array $pair = [];
    private array $use = [];
    private string $space = '';
    private string $class = '';
    private string $file = '';
    private array $vars = [];
    private array $guards = [];

    public function __construct(private readonly string $folder, private readonly array $about)
    {
        $this->spaces = array_map(fn ($s) => rtrim($s, '\\'), array_keys($about['autoload'] ?? []));
    }

    public function php(): void
    {
        $files = [];
        foreach (new RecursiveIteratorIterator(new RecursiveCallbackFilterIterator(new RecursiveDirectoryIterator($this->folder, FilesystemIterator::SKIP_DOTS),
            fn ($f) => ! in_array($f->getFilename(), ['tests', 'node_modules', 'vendor', '.dev', '.git', 'scripts', 'art', 'bench'], true))) as $f) {
            if ($f->getExtension() === 'php') $files[] = $f->getPathname();
        }
        sort($files);
        foreach ([true, false] as $first) foreach ($files as $file) $this->one($file, $first);
    }

    private function one(string $file, bool $first): void
    {
        $code = (string) file_get_contents($file);
        $this->file = ltrim(substr($file, strlen($this->folder)), '/');
        try {
            $all = PhpToken::tokenize($code, TOKEN_PARSE);
        } catch (ParseError $e) {
            $this->needs['php|'.$this->file] = ['kind' => 'php', 'name' => $e->getMessage(), 'at' => [$this->file.':'.$e->getLine()], 'bad' => true];

            return;
        }
        $this->t = array_values(array_filter($all, fn ($t) => ! $t->is([T_WHITESPACE, T_COMMENT, T_DOC_COMMENT, T_OPEN_TAG])));
        $this->pair = [];
        $open = [];
        foreach ($this->t as $i => $t) {
            if (in_array($t->text, ['(', '[', '{', '#['], true) || $t->is([T_CURLY_OPEN, T_DOLLAR_OPEN_CURLY_BRACES])) $open[] = $i;
            elseif (in_array($t->text, [')', ']', '}'], true)) { $o = array_pop($open); $this->pair[$o] = $i; }
        }
        $this->use = [];
        $this->space = $this->class = '';
        $this->vars = [];
        // Asked before used: such code knows what to do when the thing is not there.
        preg_match_all('/(?:class_exists|interface_exists|enum_exists)\(\s*\\\\?([\w\\\\]+)::class|(?:method_exists|property_exists)\([^,]+,\s*\'(\w+)\'|(?:hasColumn|hasTable|Route::has|has)\((?:[^)]*,\s*)?\'([\w.]+)\'/', $code, $g);
        $this->guards = array_filter(array_merge($g[1], $g[2], $g[3]));
        $first ? $this->learn() : $this->walk(0, count($this->t));
    }

    /** First round: which classes of its own it has, with the types of their fields and answers. */
    private function learn(): void
    {
        $n = count($this->t);
        for ($i = 0; $i < $n; $i++) {
            $i = $this->head($i);
            $t = $this->t[$i] ?? null;
            if ($t === null || $this->class === '') continue;
            // private readonly X $y, and promoted ones.
            if ($t->is(T_VARIABLE) && ($type = $this->typeBefore($i)) && $this->modified($i)) $this->own[$this->class]['props'][substr($t->text, 1)] = $type;
            if ($t->is(T_FUNCTION) && ($this->t[$i + 1] ?? null)?->is(T_STRING)) {
                $name = $this->t[$i + 1]->text;
                $end = $this->pair[$i + 2] ?? null;
                $this->own[$this->class]['methods'][$name] = $end !== null && ($this->t[$end + 1]->text ?? '') === ':' ? ($this->typeAt($end + 2) ?? '') : '';
            }
        }
    }

    /** namespace, use and class lines. Gives the place where reading goes on. */
    private function head(int $i): int
    {
        $t = $this->t[$i] ?? null;
        if ($t === null) return $i;
        if ($t->is(T_NAMESPACE) && ($this->t[$i + 1] ?? null)?->is([T_STRING, T_NAME_QUALIFIED])) { $this->space = $this->t[$i + 1]->text; return $i + 1; }
        if ($t->is(T_USE) && $this->class === '' && ($this->t[$i + 1] ?? null)?->is([T_STRING, T_NAME_QUALIFIED, T_NAME_FULLY_QUALIFIED])) {
            $base = ltrim($this->t[$i + 1]->text, '\\');
            $i += 2;
            if (($this->t[$i]->text ?? '') === '\\' || $this->t[$i]->is(T_NS_SEPARATOR)) $i++;
            if (($this->t[$i]->text ?? '') === '{') {
                for ($i++; $this->t[$i]->text !== '}'; $i++) {
                    if (! $this->t[$i]->is([T_STRING, T_NAME_QUALIFIED])) continue;
                    $full = $base.'\\'.$this->t[$i]->text;
                    if ($this->t[$i + 1]->is(T_AS)) $i += 2;
                    $this->use[strtolower(substr(strrchr('\\'.$this->t[$i]->text, '\\'), 1))] = $full;
                }
            } elseif ($this->t[$i]->is(T_AS)) {
                $this->use[strtolower($this->t[$i + 1]->text)] = $base;
            } else {
                $this->use[strtolower(substr(strrchr('\\'.$base, '\\'), 1))] = $base;
                $i--;
            }

            return $i;
        }
        if ($t->is([T_CLASS, T_INTERFACE, T_TRAIT, T_ENUM]) && ($this->t[$i + 1] ?? null)?->is(T_STRING) && ! ($this->t[$i - 1] ?? null)?->is([T_DOUBLE_COLON, T_NEW])) {
            $this->class = ($this->space === '' ? '' : $this->space.'\\').$this->t[$i + 1]->text;
            $this->own[$this->class] ??= ['props' => [], 'methods' => [], 'above' => []];
            for ($i += 2; $this->t[$i]->text !== '{'; $i++) {
                if ($this->t[$i]->is([T_STRING, T_NAME_QUALIFIED, T_NAME_FULLY_QUALIFIED]) && ! in_array($this->t[$i]->text, ['string', 'int'], true)) {
                    $above = $this->full($this->t[$i]->text);
                    $this->own[$this->class]['above'][$above] = $above;
                    $this->name($above, $i, 'extends');
                }
            }
        } elseif ($t->is(T_USE) && $this->class !== '' && ($this->t[$i - 1]->text ?? '') !== ')') {
            for ($i++; ! in_array($this->t[$i]->text, [';', '{'], true); $i++) {
                if (! $this->t[$i]->is([T_STRING, T_NAME_QUALIFIED, T_NAME_FULLY_QUALIFIED])) continue;
                $above = $this->full($this->t[$i]->text);
                $this->own[$this->class]['above'][$above] = $above;
                $this->name($above, $i, 'extends');
            }
        }

        return $i;
    }

    private function modified(int $i): bool
    {
        for ($k = $i - 1; $k > $i - 7 && $k > 0; $k--) {
            if ($this->t[$k]->is([T_PRIVATE, T_PROTECTED, T_PUBLIC, T_READONLY, T_STATIC])) return true;
            if (in_array($this->t[$k]->text, [',', '(', ';', '{', '}'], true)) return false;
        }

        return false;
    }

    private function typeBefore(int $i): ?string
    {
        $p = $this->t[$i - 1] ?? null;
        if ($p !== null && in_array($p->text, ['&', '...'], true)) $p = $this->t[--$i - 1] ?? null;
        // One of several: nobody can say which.
        if (in_array($this->t[$i - 2]->text ?? '', ['|', '&'], true)) return null;

        return $p?->is([T_STRING, T_NAME_QUALIFIED, T_NAME_FULLY_QUALIFIED]) ? $this->typeAt($i - 1) : null;
    }

    private function typeAt(int $i): ?string
    {
        if (($this->t[$i]->text ?? '') === '?') $i++;
        $t = $this->t[$i] ?? null;
        if ($t?->is(T_STATIC) || in_array($t?->text, ['self'], true)) return $this->class;
        if (! $t?->is([T_STRING, T_NAME_QUALIFIED, T_NAME_FULLY_QUALIFIED])) return null;

        return in_array(strtolower($t->text), ['int', 'string', 'bool', 'float', 'mixed', 'void', 'never', 'object', 'iterable', 'false', 'true', 'null', 'parent'], true) ? null : $this->full($t->text);
    }

    private function full(string $name): string
    {
        if ($name[0] === '\\') return substr($name, 1);
        if (in_array(strtolower($name), ['self', 'static'], true)) return $this->class;
        [$head, $rest] = explode('\\', $name, 2) + [1 => null];
        if (strtolower($head) === 'namespace') return $this->space.'\\'.$rest;
        $head = $this->use[strtolower($head)] ?? (($this->space === '' ? '' : $this->space.'\\').$head);

        return $rest === null ? $head : "$head\\$rest";
    }

    private function mine(string $class): bool
    {
        foreach ($this->spaces as $space) if ($class === $space || str_starts_with($class, $space.'\\')) return true;

        return isset($this->own[$class]);
    }

    private function need(string $kind, string $name, int $i, ?bool $ok, array $more = []): void
    {
        $line = $this->t[$i]->line ?? 0;
        $key = "$kind|$name";
        $this->needs[$key] ??= ['kind' => $kind, 'name' => $name, 'at' => [], 'ok' => $ok];
        $this->needs[$key]['at'][$this->file.':'.$line] = $this->file.':'.$line;
        $last = preg_replace('/^.*(?:::|\\\\|\.)/', '', $name);
        foreach ($this->guards as $guard) if ($last === substr(strrchr('\\'.$guard, '\\'), 1) || $name === $guard) $this->needs[$key]['guarded'] = true;
        foreach ($more as $k => $v) {
            if ($k === 'given') $this->needs[$key]['given'] = min($this->needs[$key]['given'] ?? 99, $v);
            else $this->needs[$key][$k] = array_values(array_unique(array_merge($this->needs[$key][$k] ?? [], $v)));
        }
    }

    private function name(string $class, int $i, string $kind = 'class'): void
    {
        // A class of another extension is not the panel's; those ask before they use it.
        if ($class === '' || $this->mine($class) || ! str_contains($class, '\\') || ! isset(roots()[explode('\\', $class)[0]])) return;
        $this->need($kind, $class, $i, there($class));
    }

    /** Second round: everything between two places. */
    private function walk(int $i, int $end): void
    {
        for (; $i < $end; $i++) {
            $j = $this->head($i);
            if ($j !== $i) { $i = $j; continue; }
            $t = $this->t[$i];
            if ($t->is(T_FUNCTION) && ($this->t[$i + 1] ?? null)?->is(T_STRING)) {
                $this->vars = [];
                $this->above($this->t[$i + 1]->text, $i + 1);
                $i++;
                continue;
            }
            if ($t->is(T_FOREACH)) { $this->each($i); continue; }
            if ($this->starts($i)) { $i = $this->chain($i)[0] - 1; continue; }
            if ($t->is([T_STRING, T_NAME_QUALIFIED, T_NAME_FULLY_QUALIFIED]) && ($this->t[$i + 1]->text ?? '') !== '(' && ! in_array($this->t[$i - 1]->text ?? '', ['->', '?->', '::', 'function', 'const'], true)
                && ($this->t[$i + 1]->text ?? '') !== ':' && (isset($this->use[strtolower(explode('\\', $t->text)[0])]) || $t->text[0] === '\\')) {
                $this->name($this->full($t->text), $i);
            }
            if ($t->is([T_CONSTANT_ENCAPSED_STRING, T_ENCAPSED_AND_WHITESPACE])) $this->said($i);
        }
    }

    /** A method the extension writes anew: it has to fit the one above it, and the panel has to go on calling it. */
    private function above(string $method, int $i): void
    {
        foreach ($this->own[$this->class]['above'] ?? [] as $above) {
            if ($method === '__construct' || $this->mine($above) || ! there($above) || ! method_exists($above, $method)) continue;
            $this->need('replaces', "$above::$method", $i, true);
        }
    }

    private function starts(int $i): bool
    {
        $t = $this->t[$i];
        $before = $this->t[$i - 1]->text ?? '';
        if ($t->is(T_VARIABLE) || $t->is(T_NEW)) return ! in_array($before, ['::'], true);
        if (! $t->is([T_STRING, T_NAME_QUALIFIED, T_NAME_FULLY_QUALIFIED, T_STATIC]) || in_array($before, ['->', '?->', '::', 'function', 'const', 'new'], true)) return false;
        $next = $this->t[$i + 1]->text ?? '';

        return $next === '::' || ($next === '(' && ! $t->is(T_STATIC));
    }

    private function each(int &$i): void
    {
        $open = $i + 1;
        $end = $this->pair[$open];
        $as = $open;
        while ($as < $end && ! $this->t[$as]->is(T_AS)) $as++;
        [, $type] = $this->starts($open + 1) ? $this->chain($open + 1) : [0, null];
        if (! $this->starts($open + 1)) $this->walk($open + 1, $as);
        $last = $this->t[$end - 1];
        if ($last->is(T_VARIABLE)) $this->vars[$last->text] = $type !== null && preg_match('/^[CB]:/', $type) ? substr($type, 2) : null;
        $i = $end;
    }

    /** One expression such as $server->node->name or X::query()->first(). Gives where it ends and what it is. */
    private function chain(int $i): array
    {
        $t = $this->t[$i];
        $type = null;
        if ($t->is(T_NEW)) {
            $i++;
            while ($this->t[$i]->is([T_READONLY]) || $this->t[$i]->text === '#[') $i = $this->t[$i]->text === '#[' ? $this->pair[$i] + 1 : $i + 1;
            if ($this->t[$i]->is(T_CLASS)) return [$i, null];
            if ($this->t[$i]->is([T_STRING, T_NAME_QUALIFIED, T_NAME_FULLY_QUALIFIED, T_STATIC])) {
                $type = $this->full($this->t[$i]->text);
                $this->name($type, $i);
                if (($this->t[$i + 1]->text ?? '') === '(') {
                    if (! $this->mine($type) && there($type) && str_contains($type, '\\')) $this->call($type, '__construct', $i, $i + 1, 'method');
                    $this->walk($i + 2, $this->pair[$i + 1]);
                    $i = $this->pair[$i + 1];
                }
            }
            $i++;
        } elseif ($t->is(T_VARIABLE)) {
            $type = $this->vars[$t->text] ?? null;
            if ($t->text === '$this') $type = $this->class;
            elseif ($written = $this->typeBefore($i)) { 
                $type = $this->vars[$t->text] = $written;
                $this->name($written, $i - 1);
                // Several classes without a name in one file: the field nearest above is the one that counts.
                if ($this->modified($i)) $this->own[$this->class]['props'][substr($t->text, 1)] = $written;
            }
            elseif (($this->t[$i - 1] ?? null)?->is([T_STRING, T_NAME_QUALIFIED, T_NAME_FULLY_QUALIFIED, T_ARRAY, T_CALLABLE])) $type = $this->vars[$t->text] = null;
            if (($this->t[$i + 1]->text ?? '') === '=' && $t->text !== '$this') {
                $k = $i + 2;
                if (! $this->starts($k)) { $this->vars[$t->text] = null; return [$i + 2, null]; }
                [$end, $type] = $this->chain($k);
                $this->vars[$t->text] = in_array($this->t[$end]->text ?? '', [';', ')', '??', ','], true) || $this->t[$end]?->is(T_COALESCE) ? $type : null;

                return [$end, $type];
            }
            $i++;
        } elseif (($this->t[$i + 1]->text ?? '') === '(') {
            $type = $this->helper(strtolower(ltrim($t->text, '\\')), $i);
            $this->walk($i + 2, $this->pair[$i + 1]);
            $i = $this->pair[$i + 1] + 1;
        } else {
            $type = strtolower($t->text) === 'parent' ? (array_values(array_filter($this->own[$this->class]['above'] ?? [], fn ($a) => class_exists($a)))[0] ?? null) : $this->full($t->text);
            if ($type !== null) $this->name($type, $i);
            $i++;
        }
        while (true) {
            $t = $this->t[$i] ?? null;
            if ($t === null) return [$i, $type];
            if ($t->text === '[') { $this->walk($i + 1, $this->pair[$i]); $i = $this->pair[$i] + 1; $type = $type !== null && ($type[1] ?? '') === ':' ? substr($type, 2) : null; continue; }
            if ($t->text === '(') { $this->walk($i + 1, $this->pair[$i]); $i = $this->pair[$i] + 1; $type = null; continue; }
            if (! $t->is([T_OBJECT_OPERATOR, T_NULLSAFE_OBJECT_OPERATOR, T_DOUBLE_COLON])) return [$i, $type];
            $static = $t->is(T_DOUBLE_COLON);
            $m = $this->t[$i + 1];
            if ($m->text === '{') { $this->walk($i + 2, $this->pair[$i + 1]); $i = $this->pair[$i + 1] + 1; $type = null; continue; }
            if ($m->text === 'class') return [$i + 2, null];
            $called = ($this->t[$i + 2]->text ?? '') === '(';
            if ($m->is(T_VARIABLE)) { $i += 2; $type = null; continue; }
            if ($called) {
                $open = $i + 2;
                $next = $type === null ? null : $this->call($type, $m->text, $i + 1, $open, $static ? 'static' : 'method');
                // make(X::class) gives an X, whoever is asked.
                if (in_array($m->text, ['make', 'get', 'makeWith', 'resolve'], true) && ($this->t[$open + 2]->text ?? '') === '::' && ($this->t[$open + 3]->text ?? '') === 'class') $next = $this->full($this->t[$open + 1]->text);
                // each(fn ($x) => ...) of a list: the first field is one of them.
                if ($type !== null && ($type[1] ?? '') === ':') {
                    for ($k = $open + 1; $k < $open + 5; $k++) if (($this->t[$k] ?? null)?->is([T_FN, T_FUNCTION]) && ($this->t[$k + 1]->text ?? '') === '(' && $this->t[$k + 2]->is(T_VARIABLE)) $this->vars[$this->t[$k + 2]->text] = $type[0] === 'C' ? substr($type, 2) : $type;
                }
                $this->walk($open + 1, $this->pair[$open]);
                $type = $next;
                $i = $this->pair[$open] + 1;
            } else {
                $type = $type === null ? null : $this->field($type, $m->text, $i + 1, $static);
                $i += 2;
            }
        }
    }

    private function helper(string $name, int $i): ?string
    {
        $open = $i + 1;
        $text = $this->text($open + 1);
        $class = ($this->t[$open + 2]->text ?? '') === '::' && ($this->t[$open + 3]->text ?? '') === 'class' ? $this->full($this->t[$open + 1]->text) : null;
        if ($name === 'config' && $text !== null && $this->pair[$open] === $open + 2) $this->need('config', $text, $i, config()->has($text));
        if (in_array($name, ['route', 'to_route'], true) && $text !== null) $this->need('route', $text, $i, Route::has($text));

        return match ($name) {
            'app', 'resolve' => $class ?? ($this->pair[$open] === $open + 1 ? 'Illuminate\Foundation\Application' : null),
            'request' => $this->pair[$open] === $open + 1 ? 'Illuminate\Http\Request' : null,
            'auth' => 'Illuminate\Contracts\Auth\Factory',
            'user' => null,
            'collect' => 'Illuminate\Support\Collection',
            'now', 'today' => 'Illuminate\Support\Carbon',
            default => null,
        };
    }

    private function text(int $i): ?string
    {
        $t = $this->t[$i] ?? null;

        return $t?->is(T_CONSTANT_ENCAPSED_STRING) ? stripslashes(substr($t->text, 1, -1)) : null;
    }

    /** Records one call and says what it gives back. */
    private function call(string $type, string $method, int $i, int $open, string $kind): ?string
    {
        if (($type[1] ?? '') === ':') return $this->listed($type, $method, $i, $open);
        if (isset($this->own[$type]) || $this->mine($type)) {
            if (isset($this->own[$type]['methods'][$method])) return $this->own[$type]['methods'][$method] ?: null;
            foreach ($this->own[$type]['above'] ?? [] as $above) {
                if ($this->mine($above)) { $got = $this->call($above, $method, $i, $open, $kind); if ($got !== null) return $got; continue; }
                if (there($above) && offers($above, $method)) {
                    $got = $this->call($above, $method, $i, $open, $kind);

                    return $got === null ? null : (preg_replace('/^([CB]:)?'.preg_quote($above, '/').'$/', '${1}'.addcslashes($type, '\\$'), $got));
                }
            }

            return null;
        }
        if (! str_contains($type, '\\') || ! there($type)) return null;
        $real = $kind === 'static' ? facade($type) : $type;
        $model = is_a($real, Model::class, true);
        if (in_array($method, ['user'], true) && preg_match('/Request|Auth/', $type)) return 'Pterodactyl\Models\User';
        if (is_a($type, 'Illuminate\Support\Facades\DB', true) && $method === 'table' && ($table = $this->text($open + 1)) !== null) {
            $table = preg_split('/\s+as\s+/i', $table)[0];
            $this->need('table', $table, $i, Schema::hasTable($table));

            return "T:$table";
        }
        [$given, $named] = $this->given($open);
        $has = offers($real, $method);
        // Something else can answer by itself: nobody can say from outside whether it does.
        if (! $has && ! $model && (method_exists($real, '__call') || method_exists($real, '__callStatic'))) return null;
        $this->need($kind === 'static' && $real !== $type ? 'facade' : 'method', "$type::$method", $i, $has, ['given' => $given, 'named' => $named]);
        if ($model) {
            $this->strings("$real", $method, $open);
            if (method_exists($real, $method)) {
                $way = self::relation($real, $method);
                if ($way !== null) return 'B:'.$way[0];
            }
            if (in_array($method, ONE, true)) return $real;
            if (in_array($method, MANY, true)) return "C:$real";
            if (! method_exists($real, $method) || in_array($method, ['query', 'newQuery', 'where', 'with', 'on'], true)) return "B:$real";
        }
        if (! $has || ! method_exists($real, $method)) return null;
        $back = (new ReflectionMethod($real, $method))->getReturnType();
        $back = $back instanceof ReflectionNamedType ? $back->getName() : null;

        return match (true) {
            $back === 'static' || $back === 'self' || $back === '$this' => $real,
            $back !== null && (class_exists($back) || interface_exists($back)) => $back,
            default => null,
        };
    }

    /** Questions to the database and lists of models. */
    private function listed(string $type, string $method, int $i, int $open): ?string
    {
        [$what, $of] = explode(':', $type, 2);
        if ($what !== 'C') $this->strings($type, $method, $open);
        if ($what === 'T') return in_array($method, ['get', 'first', 'find', 'value', 'pluck', 'count', 'exists', 'insert', 'update', 'delete', 'insertGetId'], true) ? null : $type;
        if ($what === 'B' && ! method_exists('Illuminate\Database\Eloquent\Builder', $method) && ! method_exists('Illuminate\Database\Query\Builder', $method) && method_exists($of, 'scope'.ucfirst($method))) $this->need('scope', "$of::$method", $i, true);
        if ($what !== 'T' && ! $this->mine($of) && in_array($method, ['with', 'whereHas', 'load', 'has', 'withCount'], true)) {
            foreach ($this->words($open) as [$word, $at]) if (preg_match('/^\w+/', $word, $m)) $this->need('relation', "$of::$m[0]", $at, method_exists($of, $m[0]));
        }
        if (in_array($method, ONE, true)) return $of;
        if (in_array($method, MANY, true)) return "C:$of";
        if ($what === 'B') return in_array($method, ['count', 'exists', 'update', 'delete', 'pluck', 'value', 'insert', 'max', 'min', 'sum', 'doesntExist'], true) ? null : $type;

        return in_array($method, ['filter', 'where', 'whereIn', 'sortBy', 'sortByDesc', 'values', 'keyBy', 'reject', 'take', 'unique', 'load', 'each', 'slice', 'skip', 'concat', 'merge', 'getCollection', 'items'], true) ? $type : null;
    }

    /** Names of columns in a question to the database. */
    private function strings(string $type, string $method, int $open): void
    {
        $table = str_starts_with($type, 'T:') ? substr($type, 2) : self::table(($type[1] ?? '') === ':' ? substr($type, 2) : $type);
        if ($table === null) return;
        if (in_array($method, NAMES, true)) {
            $all = in_array($method, ['select', 'addSelect', 'groupBy', 'get', 'pluck', 'whereColumn', 'on', 'join', 'leftJoin', 'first'], true);
            foreach ($this->words($open, ! $all) as [$word, $at]) $this->column($table, $word, $at);
        }
        if (in_array($method, KEYS, true)) {
            $depth = 0;
            for ($k = $open; $k < $this->pair[$open]; $k++) {
                if (in_array($this->t[$k]->text, ['(', '['], true)) $depth++;
                if (in_array($this->t[$k]->text, [')', ']'], true)) $depth--;
                if ($depth === 2 && $this->t[$k + 1]?->is(T_DOUBLE_ARROW) && ($word = $this->text($k)) !== null) $this->column($table, $word, $k);
            }
        }
    }

    /** Plain words among the arguments, not deeper than one list. @return list<array{string, int}> */
    private function words(int $open, bool $first = false): array
    {
        $words = [];
        $depth = 0;
        for ($k = $open; $k < $this->pair[$open]; $k++) {
            $text = $this->t[$k]->text;
            if ($k > $open && $text === '(') { $k = $this->pair[$k]; continue; }
            if (in_array($text, ['(', '['], true)) $depth++;
            if ($text === ']') $depth--;
            if ($first && $depth === 1 && $text === ',') break;
            if ($depth <= 2 && ($word = $this->text($k)) !== null && ! $this->t[$k + 1]->is(T_DOUBLE_ARROW)) $words[] = [$word, $k];
        }

        return $words;
    }

    private function column(string $table, string $word, int $i): void
    {
        $word = preg_split('/\s+as\s+|->/i', $word)[0];
        if (str_contains($word, '.')) [$table, $word] = explode('.', $word, 2);
        if (preg_match('/^[a-zA-Z_]\w*$/', $word) && preg_match('/^\w+$/', $table)) $this->need('column', "$table.$word", $i, in_array($word, columns($table), true));
    }

    private function field(string $type, string $name, int $i, bool $static): ?string
    {
        if (($type[1] ?? '') === ':') return null;
        if ($this->mine($type)) {
            if (isset($this->own[$type]['props'][$name])) return $this->own[$type]['props'][$name];
            foreach ($this->own[$type]['above'] ?? [] as $above) if (! $this->mine($above) && there($above) && property_exists($above, $name)) return $this->field($above, $name, $i, $static);

            return null;
        }
        if (! there($type) || ! str_contains($type, '\\')) return null;
        if ($static) {
            $this->need('constant', "$type::$name", $i, defined("$type::$name") || (enum_exists($type) && defined("$type::$name")));

            return enum_exists($type) ? $type : null;
        }
        if (is_a($type, Model::class, true)) {
            if (method_exists($type, $name) && ($way = self::relation($type, $name)) !== null) {
                $this->need('relation', "$type::$name", $i, true);

                return ($way[1] ? 'C:' : '').$way[0];
            }
            $studly = Illuminate\Support\Str::studly($name);
            $table = self::table($type);
            if ($table !== null && ! in_array($name, columns($table), true) && ! property_exists($type, $name) && $name !== 'pivot') {
                $made = method_exists($type, "get{$studly}Attribute") || method_exists($type, lcfirst($studly));
                $this->need($made ? 'made' : 'column', $made ? "$type::$name" : "$table.$name", $i, $made);

                return null;
            }
            if ($table !== null) $this->need('column', "$table.$name", $i, true);

            return null;
        }
        if (property_exists($type, $name)) {
            $p = new ReflectionProperty($type, $name);
            $this->need('field', "$type::$name", $i, $p->isPublic() || $this->class !== '');
            $back = $p->getType();

            return $back instanceof ReflectionNamedType && ! $back->isBuiltin() ? $back->getName() : null;
        }
        if (! method_exists($type, '__get') && ! is_a($type, 'stdClass', true)) $this->need('field', "$type::$name", $i, false);

        return null;
    }

    /** @return array{int, list<string>} how many arguments, and the ones given by name */
    private function given(int $open): array
    {
        $end = $this->pair[$open];
        if ($end === $open + 1) return [0, []];
        $count = 1;
        $named = [];
        for ($k = $open + 1; $k < $end; $k++) {
            if ($this->t[$k]->text === '...') return [99, []];
            if (isset($this->pair[$k])) { $k = $this->pair[$k]; continue; }
            if ($this->t[$k]->text === ',' && $k + 1 < $end) $count++;
            if ($this->t[$k]->is(T_STRING) && $this->t[$k + 1]->text === ':' && in_array($this->t[$k - 1]->text, ['(', ','], true)) $named[] = $this->t[$k]->text;
        }

        return [$count, $named];
    }

    /** Addresses of the panel and of Wings, and commands, in plain text. */
    private function said(int $i): void
    {
        $t = $this->t[$i];
        $text = trim($t->text, '\'"');
        // "/api/servers/$server->uuid/files" is several pieces: put them together once, at the first.
        if ($t->is(T_ENCAPSED_AND_WHITESPACE)) {
            if (($this->t[$i - 1]->text ?? '') !== '"') return;
            for ($k = $i + 1; ($this->t[$k]->text ?? '"') !== '"'; $k++) {
                if (isset($this->pair[$k]) && $this->t[$k]->text !== '[') { $k = $this->pair[$k]; $text .= '{}'; } elseif ($this->t[$k]->is(T_VARIABLE)) $text .= '{}';
                elseif ($this->t[$k]->is(T_ENCAPSED_AND_WHITESPACE)) $text .= $this->t[$k]->text;
            }
        }
        if (preg_match('~^/api/(servers|system|update|transfers|deauthorize-user)\b[^?\s]*~', $text, $m)) $this->need('wings', rtrim(preg_replace('/\{\}+/', '{}', $m[0]), '/'), $i, null);
        elseif (preg_match('~^/api/(client|application|admin|remote)\b[^?\s]*~', $text, $m) && ! str_contains($text, '/extensions/')) $this->need('address', address($m[0]), $i, null);
        elseif (preg_match('/^p:[a-z-]+:[a-z:-]+$/', $text)) $this->need('command', $text, $i, isset(Illuminate\Support\Facades\Artisan::all()[$text]));
    }

    /** @return array{class-string, bool}|null the model behind a relation, and whether there are many */
    private static function relation(string $model, string $name): ?array
    {
        static $known = [];
        if (array_key_exists("$model::$name", $known)) return $known["$model::$name"];
        $back = (new ReflectionMethod($model, $name))->getReturnType();
        if (! $back instanceof ReflectionNamedType || ! is_a($back->getName(), 'Illuminate\Database\Eloquent\Relations\Relation', true)) return $known["$model::$name"] = null;
        try {
            $way = (new $model)->$name();

            return $known["$model::$name"] = [$way->getRelated()::class, (bool) preg_match('/Many/', $way::class)];
        } catch (Throwable) {
            return $known["$model::$name"] = null;
        }
    }

    private static function table(string $model): ?string
    {
        try {
            return is_a($model, Model::class, true) ? (new $model)->getTable() : null;
        } catch (Throwable) {
            return null;
        }
    }

    /** What the pages use: parts of the SDK, places, marks of the panel in styles, addresses. */
    public function pages(): void
    {
        $files = [];
        if (is_dir($this->folder.'/dist')) {
            foreach (new RecursiveIteratorIterator(new RecursiveDirectoryIterator($this->folder.'/dist', FilesystemIterator::SKIP_DOTS)) as $f) if (in_array($f->getExtension(), ['js', 'css'], true)) $files[] = $f->getPathname();
        }
        sort($files);
        foreach ($files as $path) {
            $code = (string) file_get_contents($path);
            $this->file = ltrim(substr($path, strlen($this->folder)), '/');
            $this->t = [];
            $this->guards = [];
            if (str_ends_with($path, '.js')) {
                preg_match_all('/import\s*(?:[\w$]+\s*,\s*)?\{([^}]*)\}\s*from\s*["\']([^"\'.\/][^"\']*)["\']/', $code, $found, PREG_SET_ORDER);
                foreach ($found as [, $names, $module]) {
                    foreach (explode(',', $names) as $one) if (($one = trim(preg_replace('/\sas\s.*$/s', '', $one))) !== '') $this->page('part', "$module: $one");
                }
                preg_match_all('/import\s*(?:[\w$]+|\*\s*as\s*[\w$]+)\s*(?:,\s*\{[^}]*\}\s*)?from\s*["\']([^"\'.\/][^"\']*)["\']/', $code, $found);
                foreach (array_unique($found[1]) as $module) $this->page('module', $module);
                preg_match_all('/\.register\(\s*["\'`]([a-z]+(?:\.[a-zA-Z]+)+)["\'`]/', $code, $found);
                foreach (array_unique($found[1]) as $place) $this->page('place', $place);
                preg_match_all('~["\'`](/api/(?:client|application|admin)/[^"\'`?\s]*)~', $code, $found);
                foreach (array_unique($found[1]) as $one) if (! str_contains($one, '/extensions/') && substr_count($one, '${') === substr_count($one, '}')) $this->page('address', address(preg_replace('/\$\{[^}]*\}/', '{}', $one)));
            }
            preg_match_all('/\[(data-(?:ui|part|slot|nav-item|entry))\s*[~|^$*]?=\s*\\\\?["\']?([\w.:-]+)/', $code, $found, PREG_SET_ORDER);
            foreach ($found as [, $mark, $value]) $this->page('mark', "$mark=$value");
        }
        foreach ($this->about['ui']['views'] ?? [] as $view) { $this->file = 'extension.json'; $this->page('view', $view); }
        foreach ($this->about['ui']['screens'] ?? [] as $screen) if (isset($screen['parent'])) { $this->file = 'extension.json'; $this->page('parent', $screen['parent']); }
    }

    private function page(string $kind, string $name): void
    {
        $this->needs["$kind|$name"] ??= ['kind' => $kind, 'name' => $name, 'at' => [], 'ok' => null];
        $this->needs["$kind|$name"]['at'][$this->file] = $this->file;
    }
}

/** /api/client/servers/{}/files/list from whatever the code puts in between. */
function address(string $text): string
{
    return rtrim(preg_replace('~\{\}+|:[a-z]\w*(?=/|$)~', '{}', $text), '/');
}

/** The first word of every name the panel and its packages have. */
function roots(): array
{
    static $known = null;

    return $known ??= array_fill_keys(array_map(fn (string $space): string => explode('\\', $space)[0], array_keys($GLOBALS['loader']->getPrefixesPsr4())), true);
}

/** All public and protected names of the panel's own classes, so that later "was there and is gone" can be told from "never was". */
function surface(): array
{
    $all = [];
    foreach (new RecursiveIteratorIterator(new RecursiveDirectoryIterator('app', FilesystemIterator::SKIP_DOTS)) as $file) {
        // Scribe only writes the panel's own manual; it is not part of an installed panel.
        if ($file->getExtension() !== 'php' || str_contains($file->getPathname(), 'Scribe')) continue;
        $class = 'Pterodactyl\\'.str_replace('/', '\\', substr($file->getPathname(), 4, -4));
        if (! there($class)) continue;
        $r = new ReflectionClass($class);
        $names = [];
        foreach ($r->getMethods() as $m) if (! $m->isPrivate() && $m->isUserDefined() && str_starts_with((string) $m->getDeclaringClass()->getName(), 'Pterodactyl\\')) $names[] = $m->getName();
        foreach ($r->getProperties() as $m) if ($m->isPublic() && str_starts_with($m->getDeclaringClass()->getName(), 'Pterodactyl\\')) $names[] = '$'.$m->getName();
        foreach ($r->getReflectionConstants() as $m) if ($m->isPublic() && str_starts_with($m->getDeclaringClass()->getName(), 'Pterodactyl\\')) $names[] = '='.$m->getName();
        sort($names);
        $all[substr($class, 12)] = implode(' ', array_unique($names));
    }
    ksort($all);

    return $all;
}

/** Whether the last panel all was tried on had this name. */
function had(string $class, string $name, array $before): bool
{
    $real = facade($class);
    foreach ([$class, $real] as $one) if (str_starts_with($one, 'Pterodactyl\\') && in_array($name, explode(' ', $before['classes'][substr($one, 12)] ?? ''), true)) return true;

    return in_array($class.'::'.ltrim($name, '$='), $before['outside'] ?? [], true);
}

function there(string $class): bool
{
    static $known = [];
    try {
        return $known[$class] ??= class_exists($class) || interface_exists($class) || trait_exists($class) || enum_exists($class);
    } catch (Throwable) {
        return $known[$class] = false;
    }
}

function columns(string $table): array
{
    static $known = [];

    return $known[$table] ??= Schema::getColumnListing($table);
}

function facade(string $class): string
{
    static $known = [];
    if (isset($known[$class])) return $known[$class];
    if (! is_a($class, FACADE, true)) return $known[$class] = $class;
    try {
        $root = $class::getFacadeRoot();

        return $known[$class] = is_object($root) ? $root::class : $class;
    } catch (Throwable) {
        return $known[$class] = $class;
    }
}

function offers(string $class, string $method): bool
{
    if ($method === '__construct' || method_exists($class, $method)) return true;
    if (method_exists($class, 'hasMacro') && (new ReflectionMethod($class, 'hasMacro'))->isStatic() && $class::hasMacro($method)) return true;
    if (is_a($class, Model::class, true)) {
        return method_exists($class, 'scope'.ucfirst($method)) || method_exists('Illuminate\Database\Eloquent\Builder', $method) || method_exists('Illuminate\Database\Query\Builder', $method);
    }
    // Managers hand on what they do not know to the thing they manage.
    foreach (['driver', 'store', 'connection', 'channel', 'disk', 'guard'] as $way) {
        if (! method_exists($class, $way) || ! method_exists($class, '__call')) continue;
        try {
            $inner = app($class)->$way();
            if (is_object($inner) && (method_exists($inner, $method) || method_exists($inner, '__call'))) return true;
        } catch (Throwable) {
            return true;
        }
    }

    return false;
}

/** Whether a call still fits: enough arguments, and the ones given by name still have that name. */
function fits(string $name, array $need): ?string
{
    [$class, $method] = explode('::', $name) + [1 => ''];
    $class = facade($class);
    if (! method_exists($class, $method)) return null;
    $m = new ReflectionMethod($class, $method);
    if (($need['given'] ?? 99) < $m->getNumberOfRequiredParameters()) return sprintf('wants %d values now, not %d', $m->getNumberOfRequiredParameters(), $need['given']);
    $names = array_map(fn ($p) => $p->getName(), $m->getParameters());
    $lost = $m->isVariadic() ? [] : array_diff($need['named'] ?? [], $names);

    return $lost === [] ? null : 'has no value called '.reset($lost).' any more';
}

/** Whether this panel has it: null when it does, otherwise what is wrong. */
function wrong(array $need, Facts $now, ?array $before): ?string
{
    [$kind, $name] = [$need['kind'], $need['name']];
    $was = fn (string $list, string $what): bool => $before === null || in_array($what, $before[$list] ?? [], true);
    $gone = 'is gone';
    [$class, $part] = str_contains($name, '::') ? explode('::', $name, 2) : [$name, ''];
    // The type a value really has can offer more than the one that is written down. So only what was there before counts as gone.
    $mark = ['field' => '$', 'constant' => '='][$kind] ?? '';
    if ($before !== null && in_array($kind, ['method', 'facade', 'scope', 'relation', 'made', 'field', 'constant', 'replaces'], true) && ! had($class, $kind === 'scope' ? 'scope'.ucfirst($part) : $mark.$part, $before)) return null;

    return match ($kind) {
        'php' => 'cannot be read by PHP '.PHP_VERSION,
        'class', 'extends' => there($name) ? null : $gone,
        'method', 'facade', 'scope' => ! there($class) ? null : (offers(facade($class), $part) ? fits($name, $need) : $gone),
        'replaces' => ! there($class) || method_exists($class, $part) ? null : 'is not called any more',
        'relation', 'made' => ! there($class) ? null : ($kind === 'relation' ? (method_exists($class, $part) ? null : $gone) : (method_exists($class, 'get'.Illuminate\Support\Str::studly($part).'Attribute') || method_exists($class, Illuminate\Support\Str::camel($part)) || in_array($part, columns((new $class)->getTable()), true) ? null : $gone)),
        'field' => ! there($class) || property_exists($class, $part) ? null : $gone,
        'constant' => ! there($class) || defined($name) ? null : $gone,
        'table' => ($before !== null && ! isset($before['columns'][$name])) || isset($now->columns[$name]) ? null : $gone,
        'column' => (function () use ($name, $before, $now, $gone) {
            [$table, $column] = explode('.', $name);
            if ($before !== null && ! in_array($column, $before['columns'][$table] ?? [], true)) return null;

            return ! isset($now->columns[$table]) || in_array($column, $now->columns[$table], true) ? null : $gone;
        })(),
        'route' => ! $was('names', $name) || in_array($name, $now->names, true) ? null : $gone,
        'address' => reachable($name, $before['routes'] ?? $now->routes) && ! reachable($name, $now->routes) ? $gone : null,
        'config' => config()->has($name) ? null : (($need['ok'] ?? null) === true ? $gone : null),
        'command' => isset(Illuminate\Support\Facades\Artisan::all()[$name]) ? null : $gone,
        'module' => $now->modules === [] || isset($now->modules[$name]) || ! isset($before['modules'][$name]) ? null : $gone,
        'part' => (function () use ($name, $now, $gone) {
            [$module, $part] = explode(': ', $name);

            return ! isset($now->modules[$module]) || in_array($part, $now->modules[$module], true) ? null : $gone;
        })(),
        'place' => $now->places === [] || ! $was('places', $name) || in_array($name, $now->places, true) ? null : $gone,
        'mark' => $now->text === '' || ! in_array($name, $before['marks'] ?? [], true) || marked($name, $now->text) ? null : $gone,
        default => null,
    };
}

/** Who promises that it stays: "sdk" is what the panel offers extensions and changes only with a new main version, "panel" its inside, "laravel" what it is built with, "wings" the program on the node. */
function whose(string $kind, string $name): string
{
    return match (true) {
        in_array($kind, ['part', 'module', 'place'], true), $kind === 'mark' && str_starts_with($name, 'data-') => 'sdk',
        $kind === 'wings' => 'wings',
        in_array($kind, ['mark', 'table', 'column', 'route', 'address', 'config', 'command', 'view'], true) => 'panel',
        preg_match('~^Pterodactyl\\\\(Contracts|Events)\\\\|^Pterodactyl\\\\(Extensions\\\\(ExtensionProvider|Fields)|Facades\\\\(Extensions|Fields)|Services\\\\Extensions\\\\ExtensionSettings?Definition|Exceptions\\\\DisplayException)(::|$)~', $name) === 1 => 'sdk',
        str_starts_with($name, 'Pterodactyl\\') => 'panel',
        default => 'laravel',
    };
}

function reachable(string $address, array $routes): bool
{
    $plain = '~^[A-Z]+ '.str_replace('\{\}', '[^/ ]+', preg_quote($address, '~')).'(/|$)~';
    foreach ($routes as $route) {
        if (preg_match($plain, $route)) return true;
        if (preg_match('~^[A-Z]+ '.str_replace('\{\}', '[^/ ]+', preg_quote(substr(strstr($route, ' '), 1), '~')).'$~', 'GET '.$address)) return true;
    }

    return false;
}

/** @return array{list<string>, list<string>} the addresses Wings answers at, and the names in its answers about files and use */
function daemon(string $folder): array
{
    $code = (string) file_get_contents("$folder/router/router.go");
    $under = ['router' => '', 'protected' => ''];
    $routes = [];
    preg_match_all('/(?:(\w+)\s*:?=\s*)?(\w+)\.(Group|GET|POST|PUT|PATCH|DELETE)\("([^"]*)"/', $code, $found, PREG_SET_ORDER);
    foreach ($found as [, $name, $on, $what, $path]) {
        $path = preg_replace('/:\w+/', '{}', ($under[$on] ?? '').$path);
        $what === 'Group' ? $under[$name] = $path : $routes[] = "$what $path";
    }
    $said = '';
    foreach (['server/filesystem/stat.go', 'server/resources.go', 'system/system.go', 'environment/stats.go'] as $file) $said .= @file_get_contents("$folder/$file");
    preg_match_all('/json:"(\w+)/', $said, $names);

    return [$routes, array_values(array_unique($names[1]))];
}

/** The value of a mark is written somewhere in the pages: data-ui="card", or "data-ui":"card", or a part named card. */
function marked(string $mark, string $text): bool
{
    [$name, $value] = explode('=', $mark, 2);

    // data-ui is the name of a part in small letters: list-row is ListRow.
    $words = $name === 'data-ui' ? '|\b'.str_replace('-', '', ucwords($value, '-')).'\b|\b'.lcfirst(str_replace('-', '', ucwords($value, '-'))).'\b' : '';

    return str_contains($text, $name) && preg_match('/["\'`]'.preg_quote($value, '/').'["\'`]'.$words.'/', $text) === 1;
}

/** @return array<string, array> the needs of one extension, sorted */
function needs(string $folder): array
{
    $about = json_decode((string) file_get_contents($folder.'/extension.json'), true) ?: [];
    $reader = new Reader($folder, $about);
    $reader->php();
    $reader->pages();
    ksort($reader->needs);

    return array_map(function (array $n): array { $n['at'] = array_values($n['at']); return $n; }, $reader->needs);
}

/**
 * Loads every class in a process of its own: what PHP cannot forgive there would take the panel down here.
 * @return array<string, array{string, string}> class => [extension, why]
 */
function unloadable(array $ids): array
{
    $bad = [];
    for ($round = 0; $round < 200; $round++) {
        $p = proc_open([PHP_BINARY, '-d', 'log_errors=0', __FILE__, 'load', implode(',', $ids), ...array_keys($bad)], [0 => ['file', '/dev/null', 'r'], 1 => ['pipe', 'w'], 2 => ['file', '/dev/null', 'w']], $pipes);
        if (! is_resource($p)) return $bad;
        $last = null;
        while (($line = fgets($pipes[1])) !== false) {
            $one = json_decode($line, true);
            if (! is_array($one)) continue;
            if (isset($one[2])) $bad[$one[1]] = [$one[0], $one[2]];
            $last = $one;
        }
        $code = proc_close($p);
        if ($code === 0 || $last === null) return $bad;
        $bad[$last[1]] ??= [$last[0], 'PHP stops here'];
    }

    return $bad;
}

/**
 * Classes without a name (new class implements X { … }) are only looked at by PHP when the line runs. Each is given a name here, to look at it now.
 * @return array<string, string> its name => the code that declares it
 */
function nameless(string $file): array
{
    $t = PhpToken::tokenize((string) file_get_contents($file));
    [$head, $all, $depth] = ['', [], 0];
    foreach ($t as $i => $one) {
        if ($one->text === '{' || $one->is([T_CURLY_OPEN, T_DOLLAR_OPEN_CURLY_BRACES])) $depth++;
        elseif ($one->text === '}') $depth--;
        elseif ($depth === 0 && $one->is([T_NAMESPACE, T_USE])) {
            for ($j = $i; isset($t[$j]) && $t[$j]->text !== ';'; $j++) $head .= $t[$j]->text;
            $head .= ";\n";
        } elseif ($one->is(T_NEW)) {
            for ($j = $i + 1, $kind = ''; isset($t[$j]) && $t[$j]->is([T_WHITESPACE, T_READONLY, T_FINAL, T_COMMENT]); $j++) if ($t[$j]->is(T_READONLY)) $kind = 'readonly ';
            if (! isset($t[$j]) || ! $t[$j]->is(T_CLASS)) continue;
            // What it is made with, new class($a, $b), says nothing about what it is.
            for ($j++, $round = 0; isset($t[$j]) && ($round > 0 || $t[$j]->is(T_WHITESPACE) || $t[$j]->text === '('); $j++) $round += ['(' => 1, ')' => -1][$t[$j]->text] ?? 0;
            for ($body = '', $deep = 0; isset($t[$j]); $j++) {
                $body .= $t[$j]->text;
                if ($t[$j]->text === '{' || $t[$j]->is([T_CURLY_OPEN, T_DOLLAR_OPEN_CURLY_BRACES])) $deep++;
                elseif ($t[$j]->text === '}' && --$deep === 0) break;
            }
            $name = 'Nameless_'.substr(md5($file), 0, 8).'_'.$one->line;
            $all[$name] = "$kind class $name $body";
        }
    }

    return array_map(fn (string $code): string => $head.$code, $all);
}

$words = array_slice($argv, 2);
$say = fn ($what) => print (json_encode($what, JSON_UNESCAPED_SLASHES | JSON_UNESCAPED_UNICODE | JSON_INVALID_UTF8_SUBSTITUTE)."\n");
$known = function (string $file): ?array {
    $text = (string) file_get_contents($file === '-' ? __FILE__ : $file);

    return json_decode($file === '-' ? explode("\n__halt_compiler();", $text)[1] ?? '' : $text, true) ?: null;
};
// The names that Byteprint gives back for all.
$bridge = config('extensions.directory').'/byteprint/src/Bridge.php';
if (is_file($bridge) && ! class_exists('Byteprint\Admin\Bridge', false)) {
    require_once $bridge;
    Byteprint\Admin\Bridge::build();
}
$version = ['panel' => config('app.version'), 'sdk' => config('extensions.sdk_version'), 'php' => PHP_VERSION, 'laravel' => app()->version()];

switch ($argv[1] ?? '') {
    case 'facts':
        $f = Facts::here();
        $outside = $marks = [];
        foreach ($words === [] ? [] : $known($words[0])['extensions'] as $list) {
            foreach ($list as $need) {
                if (($need['ok'] ?? null) !== true) continue;
                if ($need['kind'] === 'mark') $marks[$need['name']] = true;
                elseif (in_array($need['kind'], ['method', 'facade', 'field', 'constant', 'replaces', 'relation'], true) && ! str_starts_with($need['name'], 'Pterodactyl')) $outside[$need['name']] = true;
            }
        }
        ksort($outside);
        ksort($marks);
        $say($version + ['columns' => $f->columns, 'routes' => $f->routes, 'names' => $f->names, 'modules' => $f->modules, 'places' => $f->places, 'classes' => surface(), 'marks' => array_keys($marks), 'outside' => array_keys($outside)]);
        break;

    case 'read':
        $now = Facts::here();
        array_shift($words);
        $all = [];
        foreach ($words as $folder) {
            $list = [];
            foreach (needs(rtrim($folder, '/')) as $need) {
                // Tables of their own, short names inside a question, words from an answer.
                if (in_array($need['kind'], ['table', 'column'], true) && $need['ok'] !== true) continue;
                if ($need['kind'] === 'mark') $need['ok'] = marked($need['name'], $now->text);
                if ($need['kind'] === 'part') { [$module, $part] = explode(': ', $need['name']); $need['ok'] = in_array($part, $now->modules[$module] ?? [], true); }
                if ($need['kind'] === 'place') $need['ok'] = in_array($need['name'], $now->places, true);
                if ($need['kind'] === 'address') $need['ok'] = reachable($need['name'], $now->routes);
                if (isset($need['given'])) { if (($why = fits($need['name'], $need)) !== null) $need += ['why' => $why]; }
                $list[] = $need + ['of' => whose($need['kind'], $need['name'])];
            }
            $all[basename($folder)] = $list;
        }
        $say($version + ['extensions' => $all]);
        break;

    case 'check':
        $now = Facts::here();
        $before = $known($words[0]);
        $gone = [];
        foreach ($known($words[1])['extensions'] as $id => $list) {
            foreach ($list as $need) {
                if (($need['ok'] ?? null) === false || isset($need['guarded'])) continue;
                if ($need['kind'] === 'mark') $before['marks'][] = $need['name'];
                if ($need['kind'] === 'wings') continue;
                if (($why = wrong($need, $now, $before)) !== null && $need['kind'] !== 'php') $gone[] = ['id' => $id, 'kind' => $need['kind'], 'name' => $need['name'], 'why' => $why, 'at' => $need['at'][0]];
            }
        }
        $say($version + ['gone' => $gone]);
        break;

    case 'wings':
        [[$old, $said], [$new, $says]] = [daemon($words[0]), daemon($words[1])];
        $gone = [];
        // Without a single address the source looks different now, and that is worth knowing too.
        if ($new === []) $gone[] = ['id' => 'wings', 'kind' => 'wings', 'name' => 'router/router.go', 'why' => 'cannot be read any more', 'at' => ''];
        else foreach ($known($words[2])['extensions'] as $id => $list) {
            foreach ($list as $need) {
                if ($need['kind'] === 'wings' && reachable($need['name'], $old) && ! reachable($need['name'], $new)) $gone[] = ['id' => $id, 'kind' => 'wings', 'name' => $need['name'], 'why' => 'is gone from Wings', 'at' => $need['at'][0]];
            }
        }
        foreach (array_diff($said, $says) as $name) $gone[] = ['id' => 'wings', 'kind' => 'wings', 'name' => $name, 'why' => 'is no longer in the answers about files and use', 'at' => ''];
        $say(['gone' => $gone]);
        break;

    case 'doctor':
        $now = Facts::here();
        $before = $known(array_shift($words));
        $gone = [];
        $on = $words ?: app(Pterodactyl\Services\Extensions\ExtensionRepository::class)->configuredEnabled()->keys()->all();
        foreach (unloadable($on) as $class => [$id, $why]) $gone[] = ['id' => $id, 'kind' => 'load', 'name' => $class, 'why' => $why, 'at' => ''];
        foreach ($on as $id) {
            $folder = config('extensions.directory')."/$id";
            if (! is_file("$folder/extension.json")) continue;
            foreach (needs($folder) as $need) {
                if (isset($need['guarded'])) continue;
                if (($why = wrong($need, $now, $before)) !== null) $gone[] = ['id' => $id, 'kind' => $need['kind'], 'name' => $need['name'], 'why' => $why, 'at' => $need['at'][0]];
            }
        }
        $say($version + ['gone' => $gone]);
        break;

    case 'load':
        $ids = explode(',', (string) array_shift($words));
        // The classes of the others too: an extension may build on one it requires.
        $mine = [];
        foreach (glob(config('extensions.directory').'/*/extension.json') as $file) {
            $about = json_decode((string) file_get_contents($file), true) ?: [];
            foreach ($about['autoload'] ?? [] as $space => $src) {
                $loader->addPsr4($space, dirname($file)."/$src");
                if (in_array(basename(dirname($file)), $ids, true)) $mine[$space] = [dirname($file).'/'.rtrim($src, '/'), basename(dirname($file))];
            }
        }
        $now = [];
        register_shutdown_function(function () use (&$now, $say): void {
            $e = error_get_last();
            if ($now !== [] && $e !== null && $e['type'] & (E_ERROR | E_PARSE | E_COMPILE_ERROR | E_CORE_ERROR)) { $say([...$now, preg_replace('/([\w\\\\]+\\\\)?Nameless_\w+/', 'a class in it', explode("\n", $e['message'])[0])]); }
        });
        foreach ($mine as $space => [$folder, $id]) {
            if (! is_dir($folder)) continue;
            foreach (new RecursiveIteratorIterator(new RecursiveDirectoryIterator($folder, FilesystemIterator::SKIP_DOTS)) as $file) {
                $path = substr($file->getPathname(), strlen($folder) + 1);
                if (! str_ends_with($path, '.php') || preg_match('~(^|/)(vendor|tests|node_modules)/~', $path)) continue;
                $class = $space.str_replace('/', '\\', substr($path, 0, -4));
                // Only files that hold the class of their name; pages and routes would run.
                if (in_array($class, $words, true) || ! preg_match('/^\s*(?:(?:final|abstract|readonly)\s+)*(?:class|interface|trait|enum)\s+'.preg_quote(basename($path, '.php'), '/').'\b/m', (string) file_get_contents($file->getPathname()))) continue;
                $now = [$id, $class];
                $say($now);
                try {
                    class_exists($class) || interface_exists($class) || trait_exists($class) || enum_exists($class);
                } catch (Throwable $e) {
                    $say([$id, $class, $e->getMessage()]);
                }
                foreach (nameless($file->getPathname()) as $name => $code) {
                    $line = $class.', line '.substr($name, strrpos($name, '_') + 1);
                    if (in_array($line, $words, true)) continue;
                    $say($now = [$id, $line]);
                    // What it builds on may belong to an extension that is not here. Only what PHP cannot forgive counts.
                    try { eval($code); } catch (Throwable) {}
                }
            }
        }
        $now = [];
        break;

    default:
        fwrite(STDERR, "facts, read, check, doctor or load\n");
        exit(2);
}
