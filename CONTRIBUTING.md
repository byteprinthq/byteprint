# Working on Byteprint

People and AI assistants follow the same rules. `AGENTS.md` points here.

## What it is

Byteprint is for Pterodactyl v2 what Blueprint is for v1: **the tool people build with**. A theme made with it can
rebuild the whole panel, not only its colours. We build the tool. Extensions and themes are made by the people who
use it; what is in `extensions/` and `bench/` is a sample or a test.

**The look of the panel is not ours.** Nothing Byteprint installs by itself changes a colour, a page or a menu, apart
from its own entry under Admin.

## What must stay true

1. **The panel never ends worse than it was.** Every change: check, save a way back, change, look at the
   panel, go back if it is worse. A new command that changes something goes through `store.begin` and
   `Look`.
2. **Only the panel's own commands.** Never edit a panel file and never write to its database directly. The one file `byp` leaves there itself is its note about a database that is being put back.
3. **Nothing counts as done until it ran on a real v2 panel** (`bench/`).
4. **Only what is really there.** No invented SDK functions, numbers, ratings or extensions.
5. **Owners first.** One obvious command, plain words, and every error names the next step.
   The first setup brings the theme Roost along, and only on a panel without a theme of its own. Nothing else ever changes the look by itself.
6. **Free.** No payments, no locked features, no tracking.
7. **Private data stays private.** No settings, passwords or database content in kits, logs or messages.

## How it looks and reads

- English. Short sentences, no jargon, no exclamation marks.
- Colours in the terminal: raspberry and pink for the logo and commands, mint, apricot and coral only for
  state. The values live in `src/ui.rs`, nowhere else.
- State is a small dot. No boxes around icons, no gradients, no cross shapes, no emoji.
- "by Zrzur" in small text. Byteprint has its own logo and never uses the Zrzur one.
- Nothing is copied from other projects' websites, texts or art.

## Code

- Rust, one program, no other requirement on the machine. Add a crate only when the standard library
  cannot do it.
- `main.rs` arguments, `ops.rs` the commands, `panel.rs` everything that touches the panel, `store.rs`
  restore points, `backup.rs` the whole panel in one file, `package.rs` reading packages, `style.rs` the design check, `directory.rs` reading a list, `lists.rs` search, show and make-list,
  `dev.rs` create, dev and package, `project.rs` projects with a build (kit, check, parts, take), `lab.rs` the
  practice panel, `conf.rs` with `runtime/` what `conf.yml` becomes, `convert.rs` the way from v1, `bare.rs` finds words such as `{name}` in scripts (`kit/classes.txt` lists the PHP classes of v2), `admin.rs` and `admin/` the section in the admin area, `home.rs` and `menu.rs` the menu, `ui.rs` output.
- Values from packages, lists and people reach a shell only as arguments, never inside the script text.
- Names from packages and lists go through `package::plain` before they are shown.

## Before you hand something in

    cargo test && cargo clippy --all-targets
    bench/up.sh                                   # a real panel in Docker, for tests only
    BENCH=byteprint-bench2 PORT=58201 bench/up.sh # a second one, to run two parts at once
    python bench/e2e.py <byp> safety              # also: data, setup, build, themes, admin, conf, conf2, v1, tutorial, recipes, owners
    python bench/lists.py <byp>                   # extension lists; needs no panel
    python bench/parts.py <byp> <new folder>      # all 78 parts taken into one theme still build
    sh bench/linux.sh                             # install line, menu and a panel without Docker

`sh bench/rights.sh <byp for Linux>` proves that root's rights stay with root. Each part takes one to two minutes. The bench panels hold invented data only.

## When the panel gets a new version

`kit/` holds the makers' kit of the panel and the list of its parts. Pack it again from the new tag
(`kit/README.md`), update `kit/parts.json`, run `bench/parts.py`. The unit test says when a part has no description.

What extensions use of the panel and of Wings is read out of their files by `runtime/future/needs.php`, and compared with `kit/panel.json`,
the panel everything was last tried on. `byp doctor` does the same on an owner's panel.

    BENCH=byteprint-bench bench/needs.sh <folder with extensions> needs.json   # the inventory: every class, method, column, address, place, with where
    BENCH=byteprint-bench bench/needs.sh --known needs.json                    # this panel is the tried one now: writes kit/panel.json
    bench/next.sh read <folder>                                                # published extensions against the source of the next panel

`byp move` goes to that panel too: put its checksum first in `KNOWN` of `src/v1.rs`, and its new migrations into `src/migrations-2.txt`. A unit
test compares the two.

Write `kit/panel.json` on a fresh panel without extensions, or their own tables end up in it. `next-panel.yml` runs `bench/next.sh` every
night and keeps one issue, "The next panel". When that issue names something:

- a class has a new name: one line in `MOVED` of `admin/src/Bridge.php` repairs it in all extensions at once
- anything else: each extension it names needs a version that works with both. Ask first (`method_exists`, `Schema::hasColumn`), then use it
- it was read wrongly: repair `needs.php`. A false alarm is a fault too

## Release files

    sh build-linux.sh x86_64 && sh build-linux.sh aarch64
    python make-release.py <byp>

This fills `release/` with the programs, checksums, install script, list and packages. Publishing them
is a decision of the maintainer.
