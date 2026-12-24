"""Builds the test extensions into bench/extensions/*.byp (plain zips, same bytes every time)."""
import json
import pathlib
import zipfile

OUT = pathlib.Path(__file__).parent / "extensions"
OUT.mkdir(exist_ok=True)


def ns(i):
    return "".join(p.title() for p in i.split("-"))


def provider(i, register="", boot="$this->registerApiRoutes();"):
    n = ns(i)
    return (f"<?php\n\nnamespace {n};\n\nuse Pterodactyl\\Extensions\\ExtensionProvider;\n\n"
            f"class {n}Provider extends ExtensionProvider\n{{\n    public function register(): void\n    {{\n        {register}\n    }}\n\n"
            f"    public function boot(): void\n    {{\n        {boot}\n    }}\n}}\n")


def build(name, i, version="1.0.0", files=None, manifest=None, src=None, raw=None):
    n = ns(i)
    m = {"id": i, "name": i.replace("-", " ").title(), "version": version, "description": f"Test extension {name}.",
         "requires": {"panel": "^2.0.0", "sdk": ">=2.0.0 <3.0", "php": "^8.3"}, "author": "Bench",
         "provider": f"{n}\\{n}Provider", "autoload": {f"{n}\\": "src/"}}
    m.update(manifest or {})
    f = {"extension.json": raw or json.dumps(m, indent=4), f"src/{n}Provider.php": src or provider(i),
         "routes/client.php": "<?php\n\nuse Illuminate\\Support\\Facades\\Route;\n\n"
         f"Route::get('/status', fn () => ['extension' => '{i}', 'version' => '{version}'])->name('status');\n"}
    f.update(files or {})
    with zipfile.ZipFile(OUT / f"{name}.byp", "w", zipfile.ZIP_DEFLATED) as z:
        for path in sorted(f):
            z.writestr(zipfile.ZipInfo(path, (2026, 1, 1, 0, 0, 0)), f[path], zipfile.ZIP_DEFLATED)


def ui(prefix):
    return {"ui": {"entry": "dist/client.js", "mode": "native", "prefix": prefix}}


def table(name, body="$table->id(); $table->string('text');"):
    return ("<?php\n\nuse Illuminate\\Database\\Migrations\\Migration;\nuse Illuminate\\Database\\Schema\\Blueprint;\n"
            "use Illuminate\\Support\\Facades\\Schema;\n\nreturn new class extends Migration\n{\n    public function up(): void\n    {\n"
            f"        Schema::create('{name}', function (Blueprint $table): void {{ {body} }});\n    }}\n}};\n")


JS = "export default {};\n"
build("good", "good")
build("good-1.1.0", "good", "1.1.0")
build("good-1.2.0-crash", "good", "1.2.0", src=provider("good", register="throw new \\RuntimeException('Broken release');"))
build("needs-good", "needs-good", manifest={"requires": {"panel": "^2.0.0", "extensions": {"good": "^1.0"}}})
build("notes", "notes", files={"database/migrations/2026_01_01_000001_create_notes_table.php": table("bench_notes")})
build("notes-1.1.0", "notes", "1.1.0", files={
    "database/migrations/2026_01_01_000001_create_notes_table.php": table("bench_notes"),
    "database/migrations/2026_01_02_000001_create_note_tags_table.php": table("bench_note_tags")})
build("bad-migration", "bad-migration", files={"database/migrations/2026_01_01_000002_bad.php": table("users")})
build("root-one", "root-one", manifest={"routes": {"root": ["packs"]}})
build("root-two", "root-two", manifest={"routes": {"root": ["packs"]}})
build("wrong-panel", "wrong-panel", manifest={"requires": {"panel": "^3.0"}})
build("broken-manifest", "broken-manifest", raw='{"id": "broken-manifest", ')
build("throws", "throws", src=provider("throws", boot="throw new \\RuntimeException('Cannot start: no key');"))
build("syntax", "syntax", src="<?php\n\nnamespace Syntax;\n\nclass SyntaxProvider extends {\n")
build("kills", "kills", src=provider("kills", boot="exit(1);"))
build("clean-style", "clean-style", manifest=ui("cs"), files={"dist/client.js": JS, "dist/client.css":
      "@layer utilities{.cs\\:flex{display:flex}}.cs-card{color:var(--foreground)}.cs-card button:hover{opacity:.9}@media (width>=40rem){.cs-card{padding:1rem}}"})
build("repaints", "repaints", manifest=ui("rp"), files={"dist/client.js": JS, "dist/client.css":
      "button{background:red!important}:root{--primary:#f00}.rp-card{color:red}body .card,.rp-x{border:0}"})
with zipfile.ZipFile(OUT / "escapes.byp", "w") as z:
    z.writestr("extension.json", "{}")
    z.writestr("../../outside.php", "<?php")
print(len(list(OUT.glob("*.byp"))), "packages")
