# What install.sh used to do

`install.sh`, `update.sh` and `remove.sh` do not run on v2. This page shows how to do the same jobs. Every example is
installed on a real panel before a new version of Byteprint comes out.

The examples are one extension. Start it like this, then add the files you need:

```sh
byp init my-recipes --template barebones
```

| Your script did | Do this |
|---|---|
| Made tables, filled them | [A migration](#tables-and-first-data) |
| Copied files into the panel's folders | [Files on `{fs}`](#files-that-are-there-from-the-start), or `data.public` if they never change |
| Added a line to crontab | [`Interval` in Console.yml](#work-that-runs-by-itself) |
| Asked questions, wrote to `.env` | `settings` in `conf.yml`, see [conf.md](conf.md) |
| Changed something after an update | [A second migration](#something-once-after-an-update) |
| Deleted its things in `remove.sh` | [`When: "remove"`](#cleaning-up-on-removal) |
| Changed pages of the panel with `sed` | `Places` in Components.yml, or [a theme](themes.md) for a part you draw yourself |
| Changed PHP of the panel with `sed` | Not possible. Listen to the panel's events in your own class, or leave it out |
| Ran `yarn`, `composer` or `php artisan` | Not needed. Put npm packages into `package.json` in your components folder |

## The parts of conf.yml

Fill in these lines in `conf.yml`. They are there already, but empty:

```yaml
data:
  directory: "private"
  console: "console"

requests:
  app: "app"
  routers:
    client: "routes/client.php"

database:
  migrations: "migrations"
```

## Tables and first data

A migration runs once, when the extension is installed. So first data belongs right after the table.

`migrations/2026_01_01_000000_my_recipes_tips.php`:

```php
<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Schema;

return new class extends Migration {
    public function up(): void
    {
        Schema::create('my_recipes_tips', function (Blueprint $table): void {
            $table->id();
            $table->string('text');
            $table->timestamps();
        });

        DB::table('my_recipes_tips')->insert(['text' => 'Make a backup first.', 'created_at' => now(), 'updated_at' => now()]);
    }

    public function down(): void
    {
        Schema::dropIfExists('my_recipes_tips');
    }
};
```

Begin table names with the name of your extension. `$byteprint` and `{fs}` are not there yet in a migration.

## Files that are there from the start

What lies in `data.directory` and `data.public` comes with the extension, and an update replaces it. A file that people may
change belongs on the disk `{fs}`. Copy it there when it is first needed:

`private/welcome.txt`:

```text
Welcome to our panel.
```

`app/Welcome.php`:

```php
<?php

namespace {appcontext};

use Illuminate\Support\Facades\Storage;

class Welcome
{
    public static function text(): string
    {
        $disk = Storage::disk('{fs/private}');
        if (! $disk->exists('welcome.txt')) {
            $disk->put('welcome.txt', file_get_contents('{root/data}/welcome.txt'));
        }

        return $disk->get('welcome.txt');
    }
}
```

`routes/client.php`:

```php
<?php

use {appcontext}\Welcome;
use Illuminate\Support\Facades\DB;
use Illuminate\Support\Facades\Route;

Route::get('/welcome', fn () => ['text' => Welcome::text(), 'tips' => DB::table('my_recipes_tips')->pluck('text')]);
```

`{fs/private}` is only for your PHP. What lies on `{fs}` can be opened by everyone.

## Work that runs by itself

`console/Console.yml`:

```yaml
- { Signature: "tidy", Description: "Deletes tips older than a year", Path: "tidy.php", Interval: "daily" }
- { Signature: "clean-up", Description: "Deletes everything this extension made", Path: "clean-up.php", When: "remove" }
```

`console/tidy.php`:

```php
<?php

use Illuminate\Support\Facades\DB;

$gone = DB::table('my_recipes_tips')->where('created_at', '<', now()->subYear())->delete();
$this->info("Deleted: {$gone}");
```

Try it at once with `php artisan my-recipes:tidy` in the panel's folder, or with Docker
`docker compose exec panel php artisan my-recipes:tidy`. The panel starts it from then on. Nobody has to change crontab.

## Something once after an update

Add another migration with a later date. It runs once for everyone who updates, and for new owners right after the first one.
Never change a migration that you have shared: it does not run a second time.

`migrations/2026_02_01_000000_my_recipes_second_tip.php`:

```php
<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Support\Facades\DB;

return new class extends Migration {
    public function up(): void
    {
        DB::table('my_recipes_tips')->insert(['text' => 'Try it on a test panel.', 'created_at' => now(), 'updated_at' => now()]);
    }

    public function down(): void
    {
        DB::table('my_recipes_tips')->where('text', 'Try it on a test panel.')->delete();
    }
};
```

## Cleaning up on removal

The panel deletes the values and rights of an extension when it is removed. Tables and files are left to you, and
[nothing of yours should stay](developers.md#when-it-is-removed). `When: "remove"` in the list above runs a script right before:

`console/clean-up.php`:

```php
<?php

use Illuminate\Support\Facades\Storage;

$byteprint->dropTables();

Storage::disk('{fs}')->deleteDirectory('/');
Storage::disk('{fs/private}')->deleteDirectory('/');
```

`dropTables` calls `down` in your own migrations and forgets that they ran, so a new install makes the tables again.
Do not delete tables in any other way. After `Schema::drop` a new install would be without them, and Laravel's own ways to
reset migrations can take the tables of the whole panel along.

- It runs with `byp remove` and when an administrator removes the extension in the panel, not with an update and not with `byp undo`.
- It does not run when the extension is turned off, because then the panel loads nothing of it.
- If it fails, the extension is removed all the same, and the reason is in the panel's log.
- `byp undo` after `byp remove` brings the extension back, with new tables and first data. What people had saved is only in the
  copy of the database: `byp undo --with-database` takes the whole panel back to it. Files on the disks do not come back.
