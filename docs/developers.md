# Build an extension

You need `byp` and a Pterodactyl v2 panel **for testing** (never the one people use). `byp lab` starts one on
your machine with Docker. You do not need the panel's source code, and for most templates no Node either.

The easiest way, and the one to take if you know Blueprint: [Extensions with conf.yml](conf.md). This page is about
extensions written directly for the panel, without `conf.yml`.

A new look, or a rebuilt panel: [Build a theme](themes.md).

## Your first one, in three commands

    byp create my-extension
    cd my-extension
    byp dev

The first line asks what to start from; without a terminal it takes `message`. `byp dev` installs the folder on your test
panel and does it again after every save; with `--lab` on the practice panel of `byp lab`. Change `dist/client.js`, save,
reload the browser. If a save breaks the panel, the last working version comes back and the terminal says why.

## What to start from

`byp create my-extension --template <kind>`

| Kind | You get |
|---|---|
| `message` | A message on the dashboard and a settings form for administrators |
| `page` | A page of its own on every server, with a menu entry |
| `full` | A page that asks its own API, written in PHP |
| `backend` | PHP only |
| `react` | A page and a message in React and TypeScript, built for you by `byp` |
| `theme`, `layout` | [A theme](themes.md) |

A finished small example is in [`extensions/announcements`](../extensions/announcements).

## The files

| File | What it is |
|---|---|
| `extension.json` | Name, version, what it needs, its pages |
| `src/…Provider.php` | Starts with the panel: settings, routes, events |
| `dist/client.js` | What people see. Runs as it is written |
| `dist/client.css` | Your styles, if you need any. Without a build, `client.js` loads them, see below |
| `routes/client.php` | Your API at `/api/client/extensions/<id>/…`, for signed-in users |
| `database/migrations/` | Your tables, if you need any. Make the folder yourself; the panel runs what is in it when the extension is installed |

`id` never changes after the first release. `version` goes up with every release (`1.0.0`, `1.0.1`).

    "requires": {"panel": "^2.0", "extensions": {"other-extension": "^1.0"}}

`panel` is what `byp ready` tells owners. What you list under `extensions` is installed with yours when
the extension list has it.

## Showing something

The panel shares its parts, so your page looks like the panel and follows its theme:

```js
import { createElement as h } from 'react';
import { Card, definePterodactylExtension } from '@pterodactyl/sdk';

export default definePterodactylExtension({
    setup({ slots, screens, config }) {
        slots.register('dashboard.before', () => h(Card, { title: 'Hello' }, 'It works.'));
    },
});
```

`h(Card, { title: 'Hello' }, 'It works.')` is what `<Card title="Hello">It works.</Card>` becomes. If you
prefer JSX or TypeScript, start with `--template react`: `byp dev` and `byp package` build it for you.

**You can import:** `react`, `react/jsx-runtime`, `react-dom`, `react-dom/client`,
`@tanstack/react-query`, `@pterodactyl/sdk`, `@pterodactyl/sdk/api`, `@pterodactyl/sdk/theme`, and your own files.
A browser cannot load anything else by name; `byp validate` warns you.

**Your own styles.** `--template react` brings `src/styles.css` along by itself. Without a build, put this at the top of
`dist/client.js`:

```js
const styles = document.createElement('link');
styles.rel = 'stylesheet';
styles.href = new URL('./client.css', import.meta.url).href;
document.head.append(styles);
```

**Parts:** `Card`, `Alert`, `Button`, `Badge`, `Stat`, `ListRow`, `PageHeading`, `ServerContentBlock`,
`Input`, `TextArea`, `Switch`, `Select`, `Dialog`, `Spinner`, `CopyOnClick`, `toast`.

**Places on existing pages** (`slots.register(place, Component)`): `dashboard.before`,
`server.console.after`, `server.files.toolbar`, `account.overview.before`, `panel.overview.before` and more.
`byp parts places` shows all 159.

**See them on the pages:** Admin, Byteprint, Build, *Show places*. Every place is marked where it is, only in your
browser. Click one to copy its line.

**A page of your own:** add it to `extension.json`, then
`screens.register('main', () => Promise.resolve({ default: Page }))`.

    "ui": {"entry": "dist/client.js", "mode": "native", "prefix": "myext",
           "screens": [{"id": "main", "area": "server", "path": "my-page", "nav": {"label": "My page"}}]}

`area` is `server`, `account` or `admin`.

**Which server is open, who is signed in:** `useCurrentServerRequired()`, `useCurrentUser()`.
**Asking your API:** `http.get('/api/client/extensions/<id>/…')`, as in the `full` template.

## Settings

Describe them in PHP and the panel draws the form under Admin, Extensions (`message` template):

```php
use Pterodactyl\Services\Extensions\ExtensionSettingDefinition;
use Pterodactyl\Services\Extensions\ExtensionSettingsDefinition;

public function boot(): void
{
    $this->registerSettings(new ExtensionSettingsDefinition($this->settings(), [
        ExtensionSettingDefinition::make('title', 'title', 'Welcome', ['nullable', 'string', 'max:80'])
            ->label('Title')->frontend(),
    ]));
    $this->registerApiRoutes(); // only if you have routes/client.php
}
```

In `dist/client.js` the value is `config.title`, where `config` comes from `setup({ config, slots, screens })`.

`->frontend()` sends the value to every browser. **Never use it for a key or
password.** Those get `->secret()` and stay on the server.

## When it is removed

One rule for every extension:

1. **Nothing of yours stays on the panel.** The panel deletes settings and rights itself. Tables, files and what you put on a
   schedule are yours to delete, when the panel says that the extension is being removed. Each migration needs a `down` that
   drops what `up` made.
2. **What you made at a service outside is the owner's decision**: DNS records, chat commands, webhooks. Offer a button that
   takes them away, and say on that page, before the removal, what stays there if nobody presses it.

```php
Event::listen(function (ExtensionRemoving $event): void {
    if ($event->manifest->id === $this->id()) {
        rescue(fn () => $this->app->make('migrator')->reset([$this->extensionPath('database', 'migrations')]));
    }
});
```

This goes into `boot()`, with `use Illuminate\Support\Facades\Event;` and `use Pterodactyl\Events\Extensions\ExtensionRemoving;`.
`Schema::drop` alone is wrong: the panel would think that the migration still counts, and a new install would be without tables.
It only runs while the extension is on. `byp remove` looks into the database, says which tables stayed and how to catch up.
Before that it saves the database, so `byp undo --with-database` can bring everything back.
With `conf.yml` it is a script: [recipes.md](recipes.md#cleaning-up-on-removal).

## Rules that keep panels safe

- Check permissions in PHP. Hiding a button protects nothing.
- Show text as text. Never use `dangerouslySetInnerHTML` with something a person typed.
- Use the panel's colours: `var(--foreground)`, `var(--card)`, `var(--accent)`. Start every class of
  yours with your `prefix`. `byp` stops styles that repaint the whole panel, such as `button { … }`.
- A migration only creates and changes your own tables.
- Use what the panel offers extensions first: `@pterodactyl/sdk`, `Pterodactyl\Contracts\…`, `ExtensionProvider`, its events. That stays
  until a new main version. Models, columns, services, controllers and routes are its inside and may change with any version. Ask before
  you use one (`method_exists`, `Schema::hasColumn`) where your extension can do without it.
- Do not extend a class of the panel's inside. When its methods change, PHP stops the whole page and nobody can catch that.
- What listens to the panel (`Event::listen`, `Server::updated`) never throws: put the work in `rescue(…)`. Otherwise your fault stops
  somebody saving a server.
- Lists that change, such as versions of a game or download addresses, are read from their source. Keep the last good answer for
  the day the source does not answer.
- Ask other services only when it is needed, and say so in your README.

## Share it

    byp validate
    byp package

First write what it does under `description` in `extension.json`. Both files land in your extension's
folder. It is the same package twice: `.byp` and `.pteroext`, the panel's own name for it. It installs with
Byteprint and without it. The last line is the entry for an extension list.

## On GitHub

Make a release whose tag is the version, such as `v1.2.0` or `my-extension-v1.2.0`, and attach the `.byp` file. `version` in
`extension.json` or `conf.yml` has to be the same number. Then anybody installs it with

    byp install https://github.com/name/project

and `byp update` finds your next release. What you write about the release is shown before the update. If a release holds several extensions, people paste the link of the file they want, and updates
follow the file whose name starts with the name of the extension.

## An extension list

A list lets people install your extensions by name and get updates. It is one JSON file at an https address, with the
packages next to it, and anyone can run one. `byp` writes it for you:

    byp make-list my-list        reads every package in the folder my-list and writes list.json

How to put it online, say what is new, withdraw a version and take in extensions of others: [Your own extension list](lists.md).

So that people find yours, `extension.json` can also hold `author`, `website`, `source`, `license` and `keywords`
(`["chat", "alerts"]`). What is new in a version goes into `CHANGELOG.md` under a heading such as `## 1.1.0`.

A package that does not match its SHA-256 is refused. Use a list with `--directory <address> --remember`.

## Settings for scripts

These do the same as a flag, for a script or a test server: `BYP_PANEL` (`--panel`), `BYP_URL` (`--url`), `BYP_DIRECTORY`
(`--directory`). `BYP_NODE=docker` builds with Node in Docker even when this machine has its own. `BYP_HOME` is the folder for restore points,
settings and the practice panel: otherwise `/var/lib/byteprint`, or `.byteprint` in your own folder on Windows and when you
build without sudo.

## When it does not work

| What you see | Why |
|---|---|
| "is installed, still off" | The panel refused to turn it on; the line above says why |
| Installed, but nothing to see | Open the browser console. Often a wrong place name or an import the panel does not share |
| "repaints the whole panel" | A style without your prefix |
| 404 from your API | `$this->registerApiRoutes()` is missing in `boot()` |
