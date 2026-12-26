# For server owners

You need a Pterodactyl **v2** panel on Linux, installed on the machine or in Docker.

## Start

    curl -fsSL https://github.com/byteprinthq/byteprint/releases/latest/download/install.sh | sh

That brings `byp`, the page **Admin, Byteprint**, every extension of the list and the theme Roost, behind one restore point:
`byp undo` takes all of it back, `byp theme classic` only the look. Less: `--kit starter`, `--kit minecraft`, `--no-theme` or `--only-tool`,
after ` -s -- ` behind `sh`. What cannot be installed is named and left out, and the rest goes on. Too little memory or disk is seen before
anything is changed. A theme is never put over one you chose, and an update never changes the theme.

What it costs: the panel checks every installed extension for every answer, also those that are switched off. With all of them an answer takes
more than twice the work it takes with five. On a small machine take out what you do not use: `byp remove <name>`.

A panel that took everything gets what the list has new with `byp update`, switched off until you switch it on. All other panels only get
updates of what they have.

Then type `byp` whenever you want something. The arrow keys move, Enter chooses, Escape goes back.
Everything in the menu is also a command:

| Command | What it does |
|---|---|
| `byp install <link, name or file>` | Check an extension, install it and turn it on, with everything it needs |
| `byp search [words]` / `byp show <name>` | Look through the extension list / everything about one of them |
| `byp kit` / `byp kit <name>` | See the kits / install one. `byp kit everything` is all of the list |
| `byp off <name>` / `byp on <name>` | Pause it, or turn it back on |
| `byp update [name]` | Update one or all. With `--dry-run` it only says what is new |
| `byp undo [name]` | Go back to before the last change. With a number from `byp history`: to that point |
| `byp undo --cut-off` | Go back over everything that was cut off half way, by a power cut or a lost connection. The install line, run again, does that by itself and starts anew |
| `byp remove <name>` | Take it out. In a terminal it says what goes for good and asks once |
| `byp list`, `byp info`, `byp history` | What is there and what happened |
| `byp ready <version>` | Which extensions work with that panel version |
| `byp doctor` | Find a problem and the command that fixes it |
| `byp backup [folder]` | Everything in one file |
| `byp backup restore <file>` | Bring the panel back to that file |
| `byp self-update` | Get the newest `byp` |

`--dry-run` checks without changing anything. `--json` answers for scripts. Exit codes: 0 done,
1 stopped or failed, 2 wrong use, 3 another `byp` is changing this panel. Only one can do that at a time: `--wait` waits
for it, 15 minutes at most.

## Byteprint in your panel

The install line adds a section of its own to the admin area: **Admin, Byteprint**. If it is missing: `byp admin`.

- **Overview**: every extension by what it is for, with a search. What needs you comes first, in plain words and with the button or the
  command that solves it. "Not set up yet" stands on what waits for a key or a first entry from you.
- **The page of an extension**: press its name. What it is, its settings, for which games and people it is there, its version and what is
  new, and where its data lies.
- **Get more**: what the list has and you do not, what fits your games first.
- **Themes**, and the studio of the theme when it has one, as Roost does.
- **History**: what `byp` changed.
- **Build**: everything for people who make extensions and themes.

Only administrators can open it. With several panels on one machine the commands on it name the panel. Adding, updating and undoing need
`byp` on the machine itself; the section gives you the command. That way nobody who gets into the website can do
these through Byteprint. Take it out: `byp remove byteprint`.

## Extensions from GitHub

Copy the address of the project and put it behind `byp install`:

    byp install https://github.com/name/project

That takes the newest finished release. The address of an older release, or of one `.byp` file in it, works as well. A theme
is shown to everybody at once with `byp theme https://github.com/name/project`. `byp` compares the file with the checksum
GitHub names, checks it like any other and remembers the project, so that `byp update` finds new versions there.
The address of a branch, a folder or a file in the source is refused, because it could mean another version than the newest.

`byp` remembers the number of the project on GitHub too, not only its name. A name can go to somebody else, a number cannot. When
an installed extension would come from another project, another owner, or from a file or list instead of its project, `byp` asks
first. `--yes` does not answer that question. If you trust the new place, say it with `--new-source`. When GitHub does not
answer, `byp` says so and takes the extension from nowhere else.

## A file or a name

`byp install chat` always means the extension `chat` of your list, also when a folder of that name lies where you are. A path is
written as one: `./chat`, `/root/chat`, or a file with its ending, `chat-1.0.0.byp`. The same goes for `byp theme` and `byp kit`,
whose files end in `.json`.

## Extensions by name

The install line chooses the list of Byteprint, [byteprinthq/list](https://github.com/byteprinthq/list). To use one of somebody you trust instead, choose it once:

    byp search --directory https://example.com/list.json --remember

Then `byp search chat` finds extensions, `byp show <name>` says what one does, what is new and whether it fits your panel,
and `byp install <name>` gets it. When a version is withdrawn from the list, `byp update` and `byp doctor` tell you why, and it is
not installed any more, not from a file or from GitHub either. To run a list of your own: [Your own extension list](lists.md).

## The same setup on every panel

    byp kit save my-setup.json        on the first panel
    byp kit my-setup.json             on the next one

The file holds names and versions, no settings, passwords or data. A kit installs completely or not
at all, and one `byp undo` takes all of it back.

## Change the look

    byp theme                    the themes you have, with their colours
    byp theme my-look.byp        install a theme and show it to everyone, in one step
    byp theme classic            back to the panel's own look

A theme can change the colours or the whole layout. Your extensions follow it. `byp undo` takes one step back.
Where a theme is set up depends on it: under Admin, Themes, Settings, or on a page of its own, as Roost has with Admin, Loupe.
`byp theme` names the place. If you still see the old look, press Stop preview under Admin, Themes.

## Backup

    byp backup /root                          one file, for example byteprint-backup-2026-12-22-185407.tar.gz
    byp backup restore <file>                 bring it back
    byp backup restore <file> --dry-run       check the file and see what would be overwritten

In the file: the database, the keys (`APP_KEY` and `HASHIDS_SALT`) with the panel's `.env`, all extensions and
everything people uploaded. Not in it: the files of the game servers, your compose file, the web server's
configuration and certificates. Keep a copy of the compose file beside it.

**The file holds secrets**, everything needed to read your panel's data. Keep it on another machine, where only you
can read it. Restore only files you made yourself: extensions in them run on your panel.

A restore says what it overwrites and asks. Then it makes a fresh backup of the panel as it is, puts the file in
place and looks whether the panel runs. If not, it goes back. Two things have a question of their own:

- **Other keys** (`--with-key`), for example on a new machine. Without its key nobody can read the passwords and
  tokens in the database, so there is no restore without it. Only the two keys are written to `.env`. Address,
  database, cache and mail stay as they are on this machine. If the keys are set in the compose file, `byp` cannot
  change them there and tells you what to do.
- **Another panel version** (`--other-version`). An older database is brought up to date with the panel's own
  migrations. For a newer one, install that panel version first.

On a new machine: install the panel as its own guide says, with its tables, then `byp backup restore <file>`.

## Where your data lives in Docker

A container is made anew with every upgrade. Only what is on a mount stays.

| In the container | What it is | Lost without a mount |
|---|---|---|
| `/app/var` | The keys | Passwords and tokens in the database cannot be read any more |
| `/app/extensions` | Extensions | All of them |
| `/app/public/assets/extensions` | Their page files | Their pages stay empty until `byp doctor --fix` |
| `/app/storage/app` | Uploads: logo, pictures, files in settings | All of them |

The database has a container and a mount of its own. **The panel's example compose file has no line for
`/app/storage/app`.** `byp doctor` tells you what is missing, with the line to add. Copy the folder out
first, as it says: an empty mount would hide what is there.

## From 1.x to 2.x

    sudo byp move --look          only looks: what is in the way, what stays behind
    sudo byp move                 prepares, rehearses, asks, then switches
    sudo byp move back            the old panel again, also after a move that was cut off
    sudo byp move away            deletes what is left over, when all is well

It works for a panel in a folder and for one in Docker that runs `ghcr.io/pterodactyl/panel` from a compose file, both from 1.12 on
and with MySQL or MariaDB. Game servers go on running all the time.

What `byp move` does:

1. It looks, like `--look`. If something has to go first, it says what and stops. PHP and its parts are never installed for you: you
   get the lines for your system.
2. It puts 2.x beside the running panel, in `/var/www/pterodactyl-2.x`, with your `.env` unchanged, uploads, and the files `.env` names.
3. It copies the database into a second one, moves that copy, compares it, and opens the sign-in page with it. The rehearsal cannot reach
   your nodes, mail, queue or cache. The copy is deleted afterwards.
4. It asks. Up to here your panel did not notice anything.
5. The switch: the web server gets the part for `/assets/`, the panel closes, a safety copy of the database is made, the database moves,
   the folders change places, and the page has to open. If anything is not as before, the old panel comes back by itself with the reason.

**The database user.** Most panels have one that may not make a second database. Then `byp` asks the database as its administrator on the
same machine, the way `sudo mariadb` does. If the database is somewhere else, `byp` prints two lines to run there first.

**What does not come along:** Blueprint and its extensions, themes, and files somebody changed by hand. They are made for 1.x and stay in the old
folder. `--look` names them. Rows they have in the database stay. For 2.x, `byp admin` brings Byteprint's page, all extensions of the list and
the theme Roost in one step. After `byp move back` these stay with the 2.x that was tried, and so do `byp`'s restore points for them.

**What is kept:** the old panel in `/var/www/pterodactyl-1.x`, and the safety copy in `byp`'s own folder, readable only for root. It holds
passwords and tokens in the panel's own encryption, so treat it like a backup.

**Going back later** brings the panel back as it was before the switch. What people did since then is not in it; `byp` says so, asks, and keeps
the new panel and a copy of its database.
In Docker, uploads and the settings of nginx come out of a copy with checksums. `byp` reads them again in the old panel's container before
that one starts, and it stops with the reason if a file is missing or different.
That copy needs room. `byp` looks for it while the new panel still runs, and changes nothing if there is too little. If the copy cannot be
finished all the same, `byp` opens the new panel again and says why.

Each step is written down before it is taken. After a power cut, `byp` says in every command that a move was cut off, and `byp move back` puts it right.
Closing the terminal does not stop it.
If it was cut off at the very end, when everything had been checked, `byp move` finishes it.

How long the panel is off depends on the database, and `byp` says how long it will be before it asks. Measured on one computer: about 6 seconds with
a small one, and about 15 in Docker or with 700 MB.

A panel older than 1.12 goes to the newest 1.x first. Nodes work with both panels from Wings 1.13.2 on.

Tried with Ubuntu 22.04 and 24.04, Debian 12 and 13, MySQL 8 and MariaDB 10.6 to 11, on the same machine or over the network, and with Docker
Compose. Not tried: machines with ARM processors, Podman, and systems with SELinux switched on.

## Upgrade the panel

Replace `2.1.0` with the version you want.

1. `byp doctor` has nothing to fix. In Docker this matters most for *Storage*.
2. `byp ready 2.1.0` says which extensions work with it.
3. `byp backup /root`, and copy the file to another machine.
4. Upgrade, the way the panel describes it.

   In Docker, with the new version as the image tag in your compose file:

       docker compose pull panel
       docker compose stop panel
       docker compose run --rm panel php artisan migrate --seed --force --isolated=1 --no-interaction
       docker compose up -d --wait panel

   Without Docker, in the panel's folder:

       php artisan p:upgrade --release=2.1.0

5. `byp doctor` again. It compares what every extension uses with what the new version still has, and names what does not fit.

If the migration stops with an error, do not start the new version. To go back: put the old version in place again,
start it, and `byp backup restore <file>`.

## When something is wrong

| What you see | What to do |
|---|---|
| The panel is an empty page or an error | `byp doctor --find` finds the extension and turns it off |
| The panel does not even start after a new version | `byp doctor`, then what it says. byp works beside the container that stops, and starts it again |
| It has to work again right now | `byp off --all`, later `byp on --all` |
| "Fits: … is gone" in `byp doctor` | The panel changed, and that part of the extension has nothing to work with. The rest works. `byp update <id>`; if there is nothing newer yet, use it without that part or turn it off with `byp off <id>` |
| An extension turned itself off, and the page Byteprint says why | PHP could not load it on this version of the panel, which would have closed every page. Its data stays. Update it, then turn it on again |
| The panel runs, but something in it is broken | `byp doctor --find` asks you after each step whether it is still there |
| "The panel may not write its own files" | `byp doctor --fix` (happens after running the panel's commands as root) |
| `byp doctor` names a leftover, such as `extensions/.previous-…` | The panel moved an old version aside and could not delete it, mostly because files in it belong to another user. It does no harm. `byp doctor --fix` asks, then deletes it, but never one that may be the only copy of an extension |
| The page of an extension stays empty | `byp doctor`, then `byp doctor --fix` if its page files are missing |
| It was fine before the last change | `byp undo` |
| "Cannot be read" next to an extension | The panel skips it. `byp install <file>` puts a good one in its place and its settings stay. `byp remove <name>` takes it out. What lay there is kept both times, and `byp undo <name>` brings exactly that back |
| The power went or the connection broke during a change | `byp undo` puts back what was half done |
| The panel says it is in maintenance mode | `byp doctor --fix`, if nobody is working on it. It asks first. `byp` itself never opens a panel you closed |
| It was fine before, and data changed too | `byp undo --with-database` |

Undoing an installation takes the extension out again, with everything people set, uploaded or wrote in it since. `byp` says what
that is, asks, keeps a copy and names the command that brings it back. Without a terminal it needs `--yes`.

`undo --with-database` puts back the **whole** panel database, so everything saved since then is lost.
It asks first, and keeps a copy of the database as it was. When the database does not answer, nothing is begun.

If that is cut off, the database may be only half there. The panel then stays in maintenance mode, and `byp` changes nothing else:
every command says so and names the one that finishes it, `byp undo <number> --with-database`. The copy from before is named too.
Afterwards the panel is open again, unless you had closed it yourself. The same holds for `byp backup restore <file>`.

`byp` also leaves a note about it in the panel, `var/.byteprint-database.json` in a container and `storage/.byteprint-database.json`
on a machine, until it is settled. So a `byp` on another computer, of another user, or without its own notes knows it too, and names
the computer and the folder with the copies. If that note cannot be written, for example on a full disk, nothing is begun. In a
container it lasts as long as `/app/var`: keep that folder on a volume, as the panel's own compose file does. The maintenance page
is not on a volume, so a new container opens the panel again; `byp doctor` says so. A program that is not
`byp` does not look at the note. Every extension could write into it, so `byp` shows a place from it only when it is a plain path.

If the copies are gone for good, a whole backup settles it: `byp backup restore <file>`. If you brought the database back yourself,
say so with `byp settle`. It asks for a whole sentence in a terminal, and `--yes` does not answer it.

When another `byp` settled it meanwhile, the first one still knows of its own beginning. It then sends you to look at the panel first.
If you go back all the same, it keeps a copy of what is there now, as with every `byp undo`.

A copy that `byp` made while the database may have been only half there says so in itself. No message sends you to it, and
`byp backup restore` takes it only with `--half`.

## byp's own notes

`memory.json` beside the restore points holds which extensions come from GitHub, what the files of each looked like, and what
`byp off --all` paused. If it cannot be read, commands that change something stop, and those that only look warn. Put a good copy
back, or add `--new-notes`: `byp` starts new notes and keeps the old file beside them. The restore points stay in any case.

## Where the panel is

`byp` looks in `/var/www/pterodactyl`, `/var/www/panel`, `/var/www/html/pterodactyl` and `/srv/pterodactyl`, then where the
service `pteroq` runs, then for a running `pterodactyl/panel` container, with Docker or Podman. For another
place, once: `byp info --panel /path --remember` or `byp info --panel docker:NAME --remember`.
If the page opens at an address `byp` does not find by itself, add `--url https://panel.example.com`.

## What it was tried with

Each of these was a clean system in a container, with the install line, an extension, one that breaks the panel, undo, backup,
and byp taken out again.

| System | Panel on the machine itself | byp alone |
|---|---|---|
| Debian 13 | yes, PHP 8.4 | yes |
| Ubuntu 24.04, 26.04 | yes, PHP 8.3 and 8.5 | yes |
| AlmaLinux 9, Rocky Linux 10 | yes, PHP 8.3 | yes |
| Debian 12, Ubuntu 22.04, Rocky Linux 9, AlmaLinux 10, Alpine 3 | not tried | yes |

The panel in Docker was tried from Debian 12 and Alpine, and in Podman 6 with one panel container. **Not tried:** a machine where
SELinux is on, and ARM.

| Panel | |
|---|---|
| 2.0.0 | Everything |
| 2.0.0-beta.3, beta.4 | Install, update, undo, themes, backup and the section in the admin area work. Bring them to 2.0.0 all the same |
| 1.x | `byp move` takes it to 2.x. Every other command says that it is for v2 and changes nothing |

A newer panel than 2.0: `byp doctor` says that it was not tried. As long as the panel's commands answer the same way, all of
it works. If they do not, `byp` says so in words and changes nothing.

## Keep byp new

    sudo byp self-update

It asks the address it was installed from, compares the checksum, starts the new one once and only then puts it in place.
It does not look for updates by itself. The install line again does the same. With `--dry-run` it only says whether there is another
one, and downloads or starts no program. Releases are not signed yet; [how that is switched on](releasing.md).

## Good to know

- Extensions can read everything the panel can. The checks find mistakes, not bad intentions. Install
  what you trust.
- The panel deletes an extension's settings and the files uploaded in them when it is removed. `byp` keeps both,
  with a copy of the database. `byp undo <name> --with-database` brings them back.
- An extension should take its tables with it when it is removed, and can do that only while it is on. `byp remove` looks into
  the database afterwards and names what stayed. It also saved the database before: `byp undo --with-database` brings all back.
- `byp` needs memory for the whole database while it copies it.
- Restore points are in `/var/lib/byteprint`, the newest ten you can go back to. Changes that failed push none of them out. Database copies hold private data: keep
  them private.
- The design check reads the style files in the package. Styles added by a script are not seen.
- Take byp out: `curl -fsSL https://github.com/byteprinthq/byteprint/releases/latest/download/install.sh | sh -s -- --remove`. Your panel stays as it is.
