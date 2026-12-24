# Extensions with conf.yml

The shortest way to an extension: one file says what there is, and next to it lie your views, PHP and React files.
`byp` makes a real v2 extension out of it. If you know Blueprint from v1, you know this already.

    byp init my-extension
    cd my-extension
    byp dev

`byp dev` installs it on your test panel and does it again after every save. `byp build` does it once, `byp package`
makes the file you share. The finished extension lies in `.byteprint`; never change anything in there.

New to this? [Your first extension](first-extension.md) goes from nothing to a finished file, step by step.

`byp init` asks what to start with, or say it with `--template`:

| Start | You get |
|---|---|
| `barebones` | `conf.yml` and an empty page under Admin |
| `page` | A page under Admin |
| `form` | A page under Admin with a form that saves |
| `components` | A page for every server and a card on the dashboard, in React, with its API |
| `console` | A command that also runs by itself every hour |
| `full` | All of it, with settings |

A new look for the whole panel is a theme and has no `conf.yml`: `byp create my-look --template theme`, see [themes.md](themes.md).
The name `byteprint` is taken by Byteprint itself.

## conf.yml

`byp help conf` prints all of it with notes. Leave out what you do not need.

| Entry | What it does |
|---|---|
| `info.name`, `identifier`, `version` | Needed. The identifier starts with a small letter, has small letters, digits and hyphens, and never changes |
| `info.description`, `author`, `website`, `icon` | Shown to administrators. The icon is a PNG, JPEG, WebP or a name from lucide.dev |
| `info.source`, `license`, `keywords` | For an [extension list](lists.md). Keywords stand between commas. A `CHANGELOG.md` beside `conf.yml` comes along |
| `info.target` | The panel it is made for, such as `2.0`. `{is_target}` looks at it |
| `info.flags` | `ignorePlaceholders` leaves words such as `{identifier}` alone. The other flags of v1 do nothing; `byp validate` says what to do instead |
| `admin.view` | A Blade view, shown as the extension's own page under Admin |
| `admin.controller` | What happens on that page: `index`, `update`, `post`, `put`, `delete` |
| `admin.css`, `admin.wrapper` | Styles and HTML for the whole admin area |
| `dashboard.components` | A folder with React components and `Components.yml` |
| `dashboard.css`, `dashboard.wrapper` | Styles and HTML for every page |
| `data.directory` | Files only your PHP reads. They come with the extension and are replaced by an update |
| `data.public` | Files everyone can open |
| `data.console` | A folder with commands and `Console.yml` |
| `requests.app` | Your PHP classes |
| `requests.views` | More Blade views |
| `requests.routers.client`, `server`, `admin`, `application`, `web` | Your API, see below. Only `routers: "file.php"` means `web` |
| `database.migrations` | Tables. They are made when the extension is installed |
| `settings` | A settings form without any code |
| `permissions` | Rights a server owner can give to others |
| `requires.extensions` | Extensions that have to be there first |

`dashboard.css` or `admin.css` that repaints the panel is refused when somebody installs it, unless they add `--allow-design`.
A new look belongs in [a theme](themes.md).

## The page under Admin

Write plain HTML in the view. The usual classes of v1 (`box`, `row`, `col-md-6`, `form-control`, `btn btn-primary`,
`table`) are there and take the colours of the theme that is on. Scripts in the view run. jQuery is not there.

A form without an `action` is sent to your controller, and the page shows itself again afterwards:

    <form method="POST">
      @csrf
      <input class="form-control" name="message" value="{{ $message }}">
      <button class="btn btn-primary" name="_method" value="PATCH">Save</button>
    </form>

`byp init my-extension --template form` writes the controller for it.

If the extension has pages for servers, its admin page also asks **on which eggs they show**.

## Components.yml

    Navigation:
      Routes:
        - { Name: "Shop", Path: "/shop", Type: "server", Component: "Shop", AdminOnly: "false" }

    Dashboard:
      Serverlist:
        BeforeContent: "Welcome"

    Places:
      server.backups.before: "Hint"

- **Routes** are pages. `Type` is `server`, `account` or `admin`. Without a `Name` a page is not in the menu.
  `Icon` and, for servers, `Permission` are possible too.
- **The places of v1** (`Dashboard.Serverlist.BeforeContent`, `Server.Terminal.CommandRow` …) all work. Where v2 has no such
  place, the closest one is used: `CommandRow` and `AfterInformation` are below the console, `DropdownItems` of backups below the list.
- **Places** takes all 159 places of v2. `byp parts places` lists them; Admin, Byteprint, Build shows them on the pages.
- A place can have several components: `["One", "Two"]`.

Components are React with TypeScript. Take what you need from `@pterodactyl/sdk`: `Card`, `Button`, `Dialog`, `http`,
`useCurrentServer` and many more. Tailwind classes work as they are, also `bg-card` or `text-muted-foreground` with the
colours of the theme. They only have an effect inside your own components.

Packages from npm: put a `package.json` with `dependencies` into the components folder.

## Your API

| Router | Address | Who gets in |
|---|---|---|
| `client` | `/api/client/extensions/{identifier}` | Everyone who is signed in |
| `server` | `/api/client/servers/{server}/extensions/{identifier}` | Who may see that server, also people it is shared with. The panel checks only that |
| `admin` | `/api/admin/extensions/{identifier}` | Administrators |
| `application` | `/api/application/extensions/{identifier}` | An application API key |
| `web` | `/extensions/{identifier}` | **Everyone, also without signing in** |

`AdminOnly` and `Permission` in `Components.yml` only decide who sees a page. Your API has to ask for itself who may do
something: `$request->user()->can('file.update', $server)` or `$request->user()->root_admin`.

Hidden files such as `.env` are never packed.

The addresses of `client`, `application` and `web` are the ones of v1. One thing is stricter: on v2 an application key needs the right to read
everything for `GET`, and to change everything for the rest. In v1 any application key got in.

## Console.yml

    - { Signature: "tidy", Description: "Deletes old things", Path: "tidy.php", Interval: "daily" }

Runs as `php artisan my-extension:tidy`. In the script `$this` is the command and `$byteprint` the library. `Interval` is a word
(`everyMinute`, `everyFiveMinutes`, `hourly`, `daily`, `weekdays`, `mondays`, `weekly`, `monthly`, `yearly` …), cron
(`*/5 * * * *`) or empty. `When: "remove"` runs it once, right before the extension is removed: see
[cleaning up](recipes.md#cleaning-up-on-removal).

## $byteprint

There in every view and script; in a class ask for `{runtime}\Library`. `$blueprint` is the same thing.

| | |
|---|---|
| `dbGet('{identifier}', 'key', $default)`, `dbSet(…, $value)`, `dbForget(…)` | One value. Text, numbers, lists |
| `dbGetMany`, `dbSetMany`, `dbForgetMany`, `dbForgetAll` | Several |
| `dbSetSecret('{identifier}', 'token', $value)` | Kept encrypted |
| `alert('success', 'Saved.')` | A message on the admin page: `info`, `success`, `warning`, `danger` |
| `extension('name')`, `extensions()`, `extensionConfig('name')`, `extensionsConfigs()` | What else is installed |
| `importStylesheet($url)`, `importScript($url)` | A tag that loads the new file after an update |
| `fileRead`, `fileMake`, `fileWipe` | Files |

Everything that `settings` in `conf.yml` asks for is read with `dbGet` as well. All of it, with notes: [library.md](library.md).

## Words that are filled in

| Word | Becomes |
|---|---|
| `{identifier}`, `{identifier^}`, `{identifier!}` | my-extension, My-extension, MY-EXTENSION |
| `{name}`, `{name!}`, `{author}`, `{version}` | From `conf.yml` |
| `{appcontext}` | The namespace of your classes in `requests.app` |
| `{viewcontext}` | `view('{viewcontext}.name')` is `name.blade.php` in `requests.views` |
| `{runtime}` | The namespace of `Library` and `AdminFormRequest` |
| `{webroot/public}`, `{webroot/fs}` | The address of `data.public` and of the public disk |
| `{fs}`, `{fs/private}` | Disks: `Storage::disk('{fs}')->put('a.txt', $text)` |
| `{root/public}`, `{root/data}`, `{root/fs}` | The folders of `data.public`, `data.directory` and the public disk. In PHP files, not in views |
| `{root}` | The folder of the **whole panel**, not of your extension. Never write or delete there |
| `{mode}` | `develop` with `byp dev` and `byp build`, `local` in the file `byp package` makes |
| `{is_target}` | `true` if `info.target` is a 2.x version or empty, otherwise `false` |
| `{target}`, `{engine}` | The version of Byteprint that made it, and the word `byteprint` |
| `{random}`, `{timestamp}` | A number, and the time, both from when it was built |

`!{name}` stays `{name}`. In JavaScript and TypeScript short words such as `{name}` are usually code, so there they are only filled
in directly after a quote: `'{name}'`. `{identifier}` and the ones with a slash are always filled in. v1 filled in all of them; where a bare
`{name}` looks like it was meant that way, `byp convert` and `byp validate` say in which file and line.

**{fs} is public**: everyone can open what lies there. What people upload is served so that a browser does not run it.
With Docker, files on both disks are gone when the container is made anew, unless `storage/app` is a volume.
Values from `dbSet` always stay.

## Check and pack it on GitHub

    byp init --ci

adds `.github/workflows/byteprint.yml` to the extension in this folder; with a name, `byp init my-extension --ci` starts one that has it.
After every push GitHub runs `byp validate` and `byp package` and keeps the `.byp` file. No panel is needed for either.
Fill in the two marked lines first: the address you installed `byp` from, without `/install.sh`, and the long number beside
`byp-linux-x86_64` in the file `SHA256SUMS` at that same address. The workflow stops if the file is not the one you chose.

## Code of v1 in components

`@blueprint/ui` has `UiAlert`, `UiBadge` and `UiDivider`, drawn with the panel's own parts. `@blueprint/extensions/my-extension/File` is
a file in your components folder. `byp help conf` and `byp convert` name what else of v1 is there.

## What is different from v1

- `install.sh`, `update.sh` and `remove.sh` do not run. They were there to change the panel's files, which nothing may do on v2.
  [Recipes](recipes.md) shows how to do each of their jobs.
- Nobody's extension can break the build of somebody else's: each has its own.
- An install that fails puts the last working version back.
