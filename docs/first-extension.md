# Your first extension, step by step

At the end you have **Server Notes**: people write notes on a page of their server, an administrator says how long notes
are kept, and old ones are deleted by themselves. You get a table, an API, a server page, an admin page and a command, and
one file to share. You need Node 22.12 or newer (or Docker) and a panel to try things on.

No panel yet? `byp lab` starts a practice panel on your machine. It needs Docker. Add `--lab` to the commands
below, for example `byp build --lab`. Never learn on the panel your customers use.

## 1. Start

```sh
byp init server-notes --template barebones
cd server-notes
byp build
```

The extension is on your panel. Open **Admin, Server Notes**: it says that there is nothing to show yet.

`byp build` installs it once. `byp dev` does the same after every save, until you press Ctrl and C. Use the one you like better;
after each step below comes one or the other.

## 2. A table

Fill in this line in `conf.yml`. It is there already, but empty:

```yaml
database:
  migrations: "migrations"
```

Then make a new file, `migrations/2026_01_01_000000_server_notes.php`:

```php
<?php

use Illuminate\Database\Migrations\Migration;
use Illuminate\Database\Schema\Blueprint;
use Illuminate\Support\Facades\Schema;

return new class extends Migration {
    public function up(): void
    {
        Schema::create('server_notes', function (Blueprint $table): void {
            $table->id();
            $table->string('server_uuid', 36)->index();
            $table->string('text');
            $table->timestamps();
        });
    }

    public function down(): void
    {
        Schema::dropIfExists('server_notes');
    }
};
```

```sh
byp build
```

A migration runs once. To change the table later, add another file with a later date.

## 3. An API

Fill in:

```yaml
requests:
  app: "app"
  routers:
    server: "routes/server.php"
```

Make `routes/server.php`:

```php
<?php

use {appcontext}\NotesController;
use Illuminate\Support\Facades\Route;

Route::get('/notes', [NotesController::class, 'index']);
Route::post('/notes', [NotesController::class, 'store']);
```

And `app/NotesController.php`:

```php
<?php

namespace {appcontext};

use Illuminate\Http\JsonResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;
use Pterodactyl\Models\Server;

class NotesController
{
    public function index(Server $server): JsonResponse
    {
        $notes = DB::table('server_notes')->where('server_uuid', $server->uuid)->latest('id')->limit(50)->get(['id', 'text']);

        return response()->json(['notes' => $notes]);
    }

    public function store(Request $request, Server $server): JsonResponse
    {
        $data = $request->validate(['text' => ['required', 'string', 'max:200']]);
        DB::table('server_notes')->insert(['server_uuid' => $server->uuid, 'text' => $data['text'], 'created_at' => now(), 'updated_at' => now()]);

        return response()->json(['saved' => true], 201);
    }
}
```

```sh
byp build
```

`{appcontext}` is the namespace of your classes; Byteprint fills it in. The addresses begin with
`/api/client/servers/{server}/extensions/server-notes`. The panel has already checked that the person may see this server.

## 4. A page for every server

Fill in:

```yaml
dashboard:
  components: "components"
```

Make `components/Components.yml`:

```yaml
Navigation:
  Routes:
    - { Name: "Notes", Path: "/notes", Type: "server", Component: "Notes" }
```

And `components/Notes.tsx`:

```tsx
import { useState } from 'react';
import { Button, Card, Input, ServerContentBlock, http, useCurrentServerUuid } from '@pterodactyl/sdk';
import { useMutation, useQuery } from '@tanstack/react-query';

type Note = { id: number; text: string };

export default function Notes() {
    const address = `/api/client/servers/${useCurrentServerUuid()}/extensions/{identifier}/notes`;
    const [text, setText] = useState('');
    const notes = useQuery({ queryKey: [address], queryFn: () => http.get<{ notes: Note[] }>(address).then(({ data }) => data.notes) });
    const save = useMutation({
        mutationFn: () => http.post(address, { text }),
        onSuccess: () => {
            setText('');
            notes.refetch();
        },
    });

    return (
        <ServerContentBlock title='Notes'>
            <Card title='Notes'>
                <form
                    className='mb-4 flex gap-2'
                    onSubmit={(event) => {
                        event.preventDefault();
                        save.mutate();
                    }}
                >
                    <Input aria-label='New note' value={text} maxLength={200} required onChange={(event) => setText(event.target.value)} />
                    <Button type='submit' disabled={save.isPending}>Save</Button>
                </form>
                {save.isError && <p className='text-destructive'>The note was not saved. Try again.</p>}
                {notes.data?.map((note) => <p key={note.id}>{note.text}</p>)}
                {notes.data?.length === 0 && <p className='text-muted-foreground'>No notes yet.</p>}
            </Card>
        </ServerContentBlock>
    );
}
```

```sh
byp build
```

Open a server: **Notes** is in its menu. Write one. The parts from `@pterodactyl/sdk` look like the rest of the panel
and follow its theme.

## 5. An admin page

Put this into `admin/view.blade.php`, in place of what is there:

```html
<form method="POST">
  @csrf
  <div class="box">
    <div class="box-header with-border"><h3 class="box-title">Notes</h3></div>
    <div class="box-body">
      <p>There are {{ $count }} notes.</p>
      <label for="days">Delete notes after this many days</label>
      <input class="form-control" id="days" name="days" type="number" min="1" max="3650" value="{{ $days }}">
    </div>
    <div class="box-footer"><button class="btn btn-primary" name="_method" value="PATCH">Save</button></div>
  </div>
</form>
```

Fill in:

```yaml
admin:
  controller: "admin/controller.php"
```

Make `admin/controller.php`:

```php
<?php

namespace {appcontext}\Admin;

use {runtime}\Library;
use Illuminate\Contracts\View\View;
use Illuminate\Http\RedirectResponse;
use Illuminate\Http\Request;
use Illuminate\Support\Facades\DB;

class PageController
{
    public function __construct(private Library $byteprint)
    {
    }

    public function index(): View
    {
        return view('ext-{identifier}::admin.index', [
            'count' => DB::table('server_notes')->count(),
            'days' => $this->byteprint->dbGet('{identifier}', 'days', 90),
        ]);
    }

    public function update(Request $request): RedirectResponse
    {
        $data = $request->validate(['days' => ['required', 'integer', 'between:1,3650']]);
        $this->byteprint->dbSet('{identifier}', 'days', (int) $data['days']);
        $this->byteprint->alert('success', 'Saved.');

        return redirect()->route('extensions.{identifier}.admin.page');
    }
}
```

```sh
byp build
```

`$byteprint` remembers values for you, see [the library](library.md).

## 6. Something that runs by itself

Fill in:

```yaml
data:
  console: "console"
```

Make `console/Console.yml`:

```yaml
- { Signature: "tidy", Description: "Deletes old notes", Path: "tidy.php", Interval: "daily" }
```

And `console/tidy.php`:

```php
<?php

use Illuminate\Support\Facades\DB;

$days = (int) $byteprint->dbGet('{identifier}', 'days', 90);
$gone = DB::table('server_notes')->where('created_at', '<', now()->subDays($days))->delete();
$this->info("Deleted: {$gone}");
```

```sh
byp build
```

The panel runs it every day. To try it now, run `php artisan server-notes:tidy` in the panel's folder, or with Docker
`docker compose exec panel php artisan server-notes:tidy`.

## 7. Share it

In `conf.yml`, say under `description` what it does and under `author` who you are. Then:

```sh
byp validate
byp package
```

`validate` runs the checks an install runs. `package` makes `server-notes-1.0.0.byp`, the file you give to others. They put it on their panel with:

```sh
byp install server-notes-1.0.0.byp
```

For the next version, change `version` in `conf.yml` and run `byp package` again.

## Go on

- [Everything conf.yml can do](conf.md)
- [Recipes](recipes.md): first data, files, clean-up on removal
- `byp init --ci` adds a GitHub workflow that checks and packs your extension after every push
- `byp parts places` lists all places on the panel where you can add something
- [Build a theme](themes.md)
