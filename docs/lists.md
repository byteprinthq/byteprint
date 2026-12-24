# Your own extension list

A list lets people install extensions by name, look through them and get updates. It is one file, `list.json`, with the
packages next to it. There is no server to run: any place that serves files over https will do.

The one of Byteprint is `https://raw.githubusercontent.com/byteprinthq/list/main/list.json`, made in
[byteprinthq/list](https://github.com/byteprinthq/list). The install line chooses it for you. The addresses here use `example.com`; put yours in.

## Make one

Copy your packages into a folder, then let `byp` write the list:

    mkdir my-list
    cp my-extension/my-extension-1.0.0.byp my-list
    byp make-list my-list

`byp make-list` checks every package the way `byp validate` does. When one has a problem, it says which and writes
nothing. Name, version, panel, author and SHA-256 come from the packages.

Look at it before anyone else does. No panel is needed:

    byp search --directory my-list/list.json
    byp show my-extension --directory my-list/list.json

## Put it online

Upload the whole folder. The list and the packages have to stay together.

- **GitHub Pages**: put the folder in a repository, then Settings, Pages, and choose the branch. The list is then at
  `https://<name>.github.io/<repository>/my-list/list.json`.
- **Your own web server**: any folder it serves over https.

Plain `http://` is refused, except on your own machine. Owners choose your list once:

    byp search --directory https://example.com/my-list/list.json --remember

After that `byp search`, `byp show`, `byp install <name>` and `byp update` use it. `byp` uses one list at a time.

## A new version

1. Make the package with a higher `version`, and copy it into the folder. Older ones can stay.
2. Say what is new, see below.
3. Run `byp make-list my-list` again and upload the folder.

Never change a package without a new version. People who have it would get no update, and `byp make-list` warns you.

**What is new** comes from `CHANGELOG.md` next to `extension.json` or `conf.yml`, from the part whose heading has the
version. A date in the heading is used too:

    ## 1.1.0 - 2026-12-22

    - Remembers the colour you chose

Or write `notes` into `list.json` yourself. Owners see them in `byp show` and before an update in `byp update --dry-run`.

## Withdraw a version

Is a version broken or unsafe? Write the reason into its entry in `list.json` and upload the file:

    "withdrawn": "Deletes notes when a server is moved. Fixed in 1.1.1."

From then on `byp` does not install that version, not even from a file, and never offers it as an update. Owners who have
it see the reason in `byp update` and `byp doctor`, with the command to get away from it. Nothing is turned off by itself.

You can delete the package file. Keep the entry, or the people who have that version are not told. `byp make-list` keeps it.

## What is in list.json

    {"format": 1,
     "extensions": [{"id": "my-extension", "version": "1.0.0", "file": "my-extension-1.0.0.byp", "sha256": "…"}],
     "kits": [{"id": "starter", "name": "Starter", "description": "…", "extensions": ["my-extension"]}]}

Each version has its own entry. `id`, `version`, `file` and `sha256` are needed, everything else can be left out:

| Field | What it is | Who writes it |
|---|---|---|
| `id`, `name`, `version`, `description` | As in `extension.json` | `byp make-list` |
| `type` | `theme` for a theme | `byp make-list` |
| `panel` | The panel versions it works with, such as `^2.0` | `byp make-list` |
| `file` | A file next to the list, or a full https address | `byp make-list`; an https address of yours stays |
| `sha256` | The checksum of the file. Another file is refused | `byp make-list` |
| `author`, `website`, `source`, `license` | From `extension.json` or `info` in `conf.yml`. Links start with `https://` or `http://` | The package, or you |
| `keywords` | Words to find it by: `["chat", "alerts"]` | The package, or you. Yours stay |
| `icon` | A picture next to the list, or an https address. For websites that show the list | You |
| `date` | The day of this version, `2026-12-22` | `CHANGELOG.md`, else the day it was first listed. Yours stays |
| `notes` | What is new in this version | `CHANGELOG.md`, or you. Yours stay |
| `withdrawn` | Why nobody should use this version | You |
| `kits` | Whole setups for `byp kit <id>` | You |

Anything else you write into it stays as well. A list can be up to 5 MB, a package up to 50 MB.

## Letting others send in extensions

Keep the folder in a public repository. Say in its README how to take part:

1. Fork the repository and copy your `.byp` file into the folder.
2. Run `byp make-list` on the folder.
3. Open a pull request with both changes, and link to the source of your extension.

**Before you accept one.** An extension can read everything the panel can, and people trust your list. The checks of
`byp` find mistakes, not bad intentions.

- Is the source public, and is it what the package holds? A `.byp` file is a ZIP: open it and compare.
- Read the PHP. Look for addresses it calls, commands it runs (`exec`, `shell_exec`, `proc_open`), and anything that is
  packed or made unreadable. Do not accept what you cannot read.
- Read `database/migrations`: it should only touch tables of its own.
- Does every route in PHP check who is asking?
- Install it on a test panel: `byp lab`, then `byp install <file> --lab`.
- Is the `id` new, or does the pull request come from the person it belongs to?
- Does the licence allow you to offer the file?
- Run `byp make-list` yourself and see that `list.json` stays the same. Then the checksums are right.

Do the same for every update, not only for the first version.

## A bad extension

**You found one.** Turn it off with `byp off <name>`. Tell the person who runs the list: which version, what it does and
how you saw it. If it is a security hole, tell them in private first. Say in your README where to report, for example
the issues of the repository and an address for private reports.

**You run the list.** Withdraw the version the same day, even while you are still looking into it, and upload the list. Then
tell the author. If it was made to do harm, withdraw every version and say so in the reason, so that owners know they have
to change their passwords and keys.
