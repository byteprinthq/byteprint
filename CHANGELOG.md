# Changelog

## 0.4.1

0.4.0 was never published: this is the first version with what follows.

- **From 1.x to 2.x.** `byp move` takes a panel from 1.12 or newer to 2.x on the same machine, in a folder or in Docker. It prepares and
  rehearses that on a copy beside the running panel, asks, and the panel is only off for the switch. If anything is not as it was before,
  the old panel comes back by itself. `byp move --look` only looks and says what is in the way
- **And back.** `byp move back` brings the old panel back, also after a power cut in the middle, and keeps a copy of what people did in the
  new one. It checks the room for that copy before it closes anything. `byp move away` deletes what is left over. Moving was not tried on
  ARM, with Podman or with SELinux on. Known: in Docker, if your nginx settings have their own part for `/assets/` in an included file,
  the move turns back and the old panel runs again. Put that part into `panel.conf` itself first, then move
- **Everything in one step.** The install line brings the page Byteprint, every extension of the list and the theme Roost, behind one
  restore point. `--kit`, `--no-theme` and `--only-tool` bring less, `byp kit everything` does it later. If it is cut off, the same line
  puts back what was half done and starts anew
- **The page Byteprint is new.** All extensions by purpose with a search, one page for each with its settings, what needs you in plain words,
  and what else there is, with pictures
- **A panel that is down.** When the panel's container stops as soon as it starts, after a new image for example, `byp doctor`, `byp off`
  and `byp undo` still work. They run in a second container beside it for that moment, and the panel is started again afterwards
- **Newer panels.** An extension PHP cannot load on a new version of the panel is turned off by itself, instead of closing every page. The
  page Byteprint says which one and why. `byp doctor` finds it from outside when even that page cannot open
- Fixed: with a panel in Docker, 0.3.1 and 0.3.2 could stand still without a word, on `byp install` for example, when Docker lost
  the end of what `byp` handed over. That can happen on a busy machine. Nothing waits for that end any more.
  If it catches you on the way to 0.4.1: press Ctrl C and run the same command again
- `byp` is never silent for long: when nothing has moved for a minute, it says what it waits for, how long already, and whether the panel is
  closed meanwhile. A call that only looks ends after ten minutes without an answer
- `byp doctor` compares what every extension uses with what this panel and this PHP have, and names what is gone, where it is used and
  what helps. Good after a new version of the panel
- `byp move` lets nginx send the panel's files compressed. A panel that came from 1.x in Docker keeps its old settings of nginx, and
  sent three times as much on a first visit. `byp doctor` says when a panel does that, and how to change it
- `byp undo --cut-off` no longer says that nothing was cut off when it was a restore. It names the command that finishes it
- When byp itself is killed, the next change first waits until the panel has finished what it was told, also a restore, and then clears what
  was handed over from /tmp. What older versions left there is not cleared
- When the panel's database does not answer, every command says so and where it was looked for after a few seconds, not after minutes
- What was cut off is named in `byp list` and on the page, and `byp undo --cut-off` goes back over all of it
- `byp update` asks the list instead of GitHub for what the list has from the same project. GitHub allows sixty questions an hour.
  `byp install <name>` no longer calls that project another place, and what could not be asked is said in one line
- A refusal says what helps: when an extension was made for another panel or PHP, and when a list, a kit or an extension needs a newer `byp`
- `byp undo` of an update works for an extension that others need. The panel refused it, and the way back stopped half way
- The commands on the page name the panel when there are several on one machine

## 0.3.3

- Fixed: after `byp update` brought Byteprint's own section from 0.3.1 to 0.3.2, `byp undo` said "byteprint could not be put back" and left the
  section switched off. The rest of the panel was not touched. If you see that, run `byp undo` a second time: it puts everything right
- Fixed: after such an undo, `byp update` said "Everything is up to date" and left the section at the old version
- The panel opens faster from the second visit on. Browsers asked again for every file of every extension at each visit, about a hundred with
  everything installed. Now they keep them, and a new version of an extension still shows at once

## 0.3.2

- A panel with many extensions answers about three times faster. The panel checked the description of every extension again on every
  request; with fifty extensions that was two thirds of the work of each answer. Byteprint now remembers what the panel's own check
  said until a description, the panel or PHP changes. Switching Byteprint off takes this away again
- `byp update` also brings Byteprint's own section in the panel to the version of `byp`. Before, only `byp admin` did

## 0.3.1

First public version.

- Install, update, switch, undo and remove extensions and themes, with a way back for each change
- `byp install https://github.com/name/project` takes the newest release of a project and remembers where it came from
- `byp init`, `convert`, `create`, `dev`, `parts`, `take`, `validate`, `package`, `make-list`: everything to build extensions and themes
- A change that was cut off, by a power cut or a lost connection, is found and put back with `byp undo`
- `byp doctor` finds folders the panel's installer could not delete, and deletes them when you agree
- Files of an extension that another user of the machine owns (copied in by hand, for example) are given back to the panel
  before it is updated or removed. The panel could not delete them and left hidden `.previous-` folders behind
- What people run into in another extension while `byp` installs is told, but no reason to go back any more
- `byp remove` names the tables that are really left, and says when an extension could not tidy up because it was off
- `--wait` while another `byp` works on the same panel, and exit code 3 without it
- `byp self-update`
- Whatever lies in the panel under the name of an extension is copied before an install, also when the panel cannot read it, and
  comes back exactly as it was if the install fails. Extensions the panel cannot read can be removed and brought back
- `byp undo` says what goes with an installation, asks, and keeps a copy. `byp undo <number>` goes back to a point of `byp history`
- Extensions the panel accepts are never missing in `byp list`, even if `byp` does not understand all of their `extension.json`
- A withdrawn version is not installed, wherever it comes from
- The project on GitHub is remembered by its number. Another project, owner or source needs a yes or `--new-source`
- Links to GitHub that could mean a certain version are refused, not taken for the newest. Tags may have slashes
- `byp convert` and `byp build` never write or read outside the folder of the extension
- Only one `byp` changes a panel at a time, also when two people keep their restore points in different places
- A kit or an update that was cut off says at which extension
- An extension that runs and failed once is told apart from one the panel skips, in `byp list`, `byp query` and `byp doctor`
- The second way out of a cut-off way back leaves nothing unfinished, also when the panel's own note about it is lost
- An older version asks before it goes over a newer one, and nothing is installed twice in one command
- A panel its owner has closed stays closed
- Going back with the database that was cut off is known to every command: nothing else changes the panel, and each one names what
  finishes it. The panel stays closed until then and opens again afterwards, unless its owner had closed it. The same for a restore
- That note is kept in the panel too, so another `byp`, or one that lost its notes, does not take half a database for a whole one.
  `byp settle` is the way out when the copies are gone for good. When another `byp` settled it meanwhile, what is there now is kept
  before anything goes back. A copy of half a database is never named as a way back, and needs `--half`. Going back to the copy from before also puts the extensions back
- Notes of `byp` that cannot be read are not written over. `--new-notes` starts new ones and keeps the old file
- Nothing is begun with the database when it does not answer, so the panel is not left in maintenance mode
- A name is always the name from the list. A folder of that name in the current folder has to be written as a path, `./name`
- The project on GitHub is noted before the panel installs an extension, so an install that was cut off does not forget it
- `byp remove` in a terminal says what goes for good and asks once
- `byp kit` asks where `byp install` would: only when somebody is there to answer
- A download that only drips is given up. A withdrawn version stays withdrawn, whatever follows a `+` in it
- Failed changes push no restore point out that somebody can still go back to
- `install.sh --remove` stops when the section could not be taken out of the panel. A signed release is not installed without `openssl`
- `byp doctor`, `backup`, `ready`, `kit`, and a section in the admin area
