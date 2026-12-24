"""Extension lists from end to end, without a panel. Usage: python lists.py <byp> [folder for temporary files]

A folder of packages becomes a list, a small web server on this machine offers it, and byp reads it.
For update, doctor and "does it fit" a pretend panel answers: a folder and a script called php. It shows that byp says
the right thing, not that a real panel does it."""
import functools
import hashlib
import http.server
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import threading
import time
import zipfile

BYP = str(pathlib.Path(sys.argv[1]).resolve())
ROOT = pathlib.Path(tempfile.mkdtemp(prefix="byp-lists-", dir=sys.argv[2] if len(sys.argv) > 2 else None))
SHOP = ROOT / "shop"
PANEL = ROOT / "panel"
sys.stdout.reconfigure(encoding="utf-8")
passed, failed = 0, []
start = time.time()


def run(*args, panel=False, plain=False):
    env = {**os.environ, "BYP_HOME": str(ROOT / "home"), "BYP_PANEL": str(PANEL if panel else ROOT / "nothing"), "PATH": f"{ROOT / 'bin'}{os.pathsep}{os.environ['PATH']}"}
    env.pop("BYP_DIRECTORY", None)
    r = subprocess.run([BYP, *map(str, args), *([] if plain else ["--json"])], capture_output=True, text=True, encoding="utf-8", env=env, stdin=subprocess.DEVNULL, timeout=60)
    if plain:
        return r.returncode, r.stdout + r.stderr
    try:
        return r.returncode, json.loads(r.stdout)
    except ValueError:
        return r.returncode, {"ok": None, "error": r.stdout + r.stderr}


def check(name, good, detail=""):
    global passed
    if good:
        passed += 1
        print("ok  ", name)
    else:
        failed.append(name)
        print("FAIL", name, "|", str(detail)[:900])


def package(name, i, version, files=None, folder=SHOP, **manifest):
    m = {"id": i, "name": i.title(), "version": version, "description": f"Test extension {i}.", "requires": {"panel": "^2.0"}, "author": "Bench", **manifest}
    with zipfile.ZipFile(folder / name, "w", zipfile.ZIP_DEFLATED) as z:
        for path, text in {"extension.json": json.dumps(m), **(files or {})}.items():
            z.writestr(zipfile.ZipInfo(path, (2026, 1, 1, 0, 0, 0)), text, zipfile.ZIP_DEFLATED)


def read():
    return json.loads((SHOP / "list.json").read_text(encoding="utf-8"))


def entry(i, version, listed=None):
    return next(e for e in (listed or read())["extensions"] if (e["id"], e["version"]) == (i, version))


def write(listed, name="list.json"):
    (SHOP / name).write_text(json.dumps(listed), encoding="utf-8", newline="\n")


def steps(r):
    return json.dumps(r.get("steps"), ensure_ascii=False)


SHOP.mkdir()
LOG = "# Changelog\n\n## 1.1.0 - 2026-12-20\n\n- Remembers \x1b[31mthe colour\n\n## 1.0.0\n\n- First version\n"

# Writing a list
c, r = run("make-list", SHOP)
check("an empty folder says what to do", c == 1 and "byp package" in r["error"] and not (SHOP / "list.json").exists(), r)
package("notes-1.0.0.byp", "notes", "1.0.0", {"CHANGELOG.md": LOG}, website="https://example.com/notes", source="javascript:alert(1)", license="MIT", keywords=["paper", "write"])
shutil.copy(SHOP / "notes-1.0.0.byp", SHOP / "notes-1.0.0.pteroext")
package("night-1.0.0.byp", "night", "1.0.0", type="theme", requires={"panel": "^3.0"})
c, r = run("make-list", SHOP, "--dry-run")
check("a dry run writes nothing", c == 0 and not (SHOP / "list.json").exists(), r)
c, r = run("make-list", SHOP)
check("writes a list", c == 0 and r["data"]["extensions"] == 2 and r["data"]["versions"] == 2, r)
e = entry("notes", "1.0.0")
check("with what is in the package", e["sha256"] == hashlib.sha256((SHOP / e["file"]).read_bytes()).hexdigest() and e["file"] == "notes-1.0.0.byp" and e["panel"] == "^2.0"
      and e["author"] == "Bench" and e["license"] == "MIT" and e["keywords"] == ["paper", "write"] and e["website"] == "https://example.com/notes", e)
check("notes come from CHANGELOG.md, a bad link does not come along", e["notes"] == "- First version" and "source" not in e, e)
check("a theme is a theme", entry("night", "1.0.0")["type"] == "theme")

listed = read()
entry("notes", "1.0.0", listed).update(notes="Written by hand", keywords=["mine"], date="2026-01-02", own="stays")
listed["kits"] = [{"id": "starter", "name": "Starter", "extensions": ["notes", "missing"]}]
write(listed)
package("notes-1.1.0.byp", "notes", "1.1.0", {"CHANGELOG.md": LOG})
c, r = run("make-list", SHOP)
e, new = entry("notes", "1.0.0"), entry("notes", "1.1.0")
check("keeps what was written by hand", c == 0 and (e["notes"], e["keywords"], e["date"], e["own"]) == ("Written by hand", ["mine"], "2026-01-02", "stays") and read()["kits"] == listed["kits"], e)
check("adds the new version with its date and clean notes", new["date"] == "2026-12-20" and new["notes"] == "- Remembers the colour", new)
check("names a kit that cannot work", "missing" in steps(r), r)
before = (SHOP / "list.json").read_bytes()
c, r = run("make-list", SHOP)
check("a second time changes nothing", c == 0 and r["data"]["changed"] is False and (SHOP / "list.json").read_bytes() == before, r)

package("other.byp", "notes", "1.1", {"x.txt": "other"})
c, r = run("make-list", SHOP)
check("two files with one version are refused", c == 1 and "different files" in steps(r) and (SHOP / "list.json").read_bytes() == before, r)
(SHOP / "other.byp").unlink()
for name, files, says in [("escapes.byp", {"../x": "x"}, "outside"), ("two words.byp", {}, "Rename"), ("paints.byp", {"dist/client.css": "button { color: red }"}, "change how your panel looks")]:
    package(name, "bad", "1.0.0", files, ui={"entry": "dist/client.js"})
    c, r = run("make-list", SHOP)
    check(f"refuses {name}", c == 1 and says in steps(r) and (SHOP / "list.json").read_bytes() == before, r)
    (SHOP / name).unlink()
(SHOP / "list.json").write_text("{ broken", encoding="utf-8")
c, r = run("make-list", SHOP)
check("never writes over a list it cannot read", c == 1 and "line 1" in r["error"] and (SHOP / "list.json").read_text(encoding="utf-8") == "{ broken", r)
(SHOP / "list.json").write_bytes(before)
c, r = run("list", "make", SHOP)
check("byp list make leads to the right command", c == 2 and "byp make-list" in r["error"], r)


# Reading it over the network
class Quiet(http.server.SimpleHTTPRequestHandler):
    def log_message(self, *args):
        pass

    def do_GET(self):
        if self.path == "/away.json":
            self.send_response(302)
            self.send_header("Location", "http://example.test/list.json")
            self.end_headers()
        elif self.path in ("/huge.json", "/huge.byp"):
            self.send_response(200)
            self.end_headers()
            try:
                for _ in range(60):
                    self.wfile.write(b" " * (1 << 20))
            except OSError:
                pass  # byp stops reading, which is the point.
        else:
            super().do_GET()


server = http.server.ThreadingHTTPServer(("127.0.0.1", 0), functools.partial(Quiet, directory=str(SHOP)))
threading.Thread(target=server.serve_forever, daemon=True).start()
WEB = f"http://127.0.0.1:{server.server_port}"
D = ("--directory", f"{WEB}/list.json")

c, r = run("search", *D)
check("search shows everything", c == 0 and [e["id"] for e in r["data"]["found"]] == ["night", "notes"], r)
for words, found in [(["COLOUR"], []), (["bench", "notes"], ["notes"]), (["--type", "theme"], ["night"]), (["notes", "--type", "theme"], [])]:
    c, r = run("search", *words, *D)
    check(f"search {' '.join(words)}", c == 0 and [e["id"] for e in r["data"]["found"]] == found, r)
c, r = run("search", "--type", "banana", *D)
check("search knows two types", c == 2, r)
c, r = run("search")
check("without a list it says so", c == 1 and "--directory" in r["error"], r)
c, r = run("show", "notes", *D)
check("show works without a panel", c == 0 and r["data"]["version"] == "1.1.0" and [v["version"] for v in r["data"]["versions"]] == ["1.1.0", "1.0.0"] and r["data"]["fits"] is None, r)
c, r = run("show", "notes", *D, plain=True)
check("show for people", c == 0 and "Remembers the colour" in r and "not checked" in r and "byp install notes" in r, r)
c, r = run("show", "nothing", *D)
check("show explains a name that is not there", c == 1 and "byp search" in r["error"], r)

# A pretend panel
for folder in ("config", "storage", "extensions/notes"):
    (PANEL / folder).mkdir(parents=True)
(PANEL / "artisan").write_text("")
(PANEL / "config/extensions.php").write_text("<?php")
(PANEL / "config/app.php").write_text("    'version' => '2.0.0',\n", newline="\n")
(PANEL / "extensions/notes/extension.json").write_text(json.dumps({"id": "notes", "name": "Notes", "version": "1.0.0"}))
(ROOT / "bin").mkdir()
(ROOT / "bin/php").write_text("""#!/bin/sh
case "$*" in
  *p:extension:list*) printf '| ID | Name | Version | UI | State | Error |\\n| notes | Notes | 1.0.0 | no | enabled | |\\n' ;;
  *p:theme:list*) printf '| classic | Classic | active |\\n' ;;
  *flock*) echo held; cat >/dev/null ;;
  *Semver*) while [ "$1" != -- ]; do shift; done; shift 2; for rule; do case "$rule" in *3*) printf 0 ;; *) printf 1 ;; esac; done ;;
  *file_get_contents*) echo 200 900 ;;
esac
""", newline="\n")
(ROOT / "bin/php").chmod(0o755)

c, r = run("show", "notes", *D, panel=True)
check("show says that it fits", c == 0 and r["data"]["fits"] is True and r["data"]["installed"] == "1.0.0" and r["data"]["panel_version"] == "2.0.0", r)
c, r = run("show", "night", *D, panel=True)
check("show says that it does not fit", c == 0 and r["data"]["fits"] is False, r)
c, r = run("update", "--dry-run", *D, panel=True)
check("update brings the news", c == 0 and r["data"]["available"] == [{"id": "notes", "from": "1.0.0", "to": "1.1.0", "news": [{"version": "1.1.0", "notes": "- Remembers the colour"}]}], r)
c, r = run("update", "--dry-run", *D, panel=True, plain=True)
check("update shows the news", c == 0 and "New in 1.1.0" in r and "Remembers the colour" in r, r)

# Withdrawn
listed = read()
entry("notes", "1.1.0", listed)["withdrawn"] = "Loses your \x1b[2Jnotes."
write(listed)
c, r = run("update", "--dry-run", *D, panel=True)
check("a withdrawn version is no update", c == 0 and r["data"]["updated"] == [], r)
c, r = run("install", "notes", "--dry-run", *D, panel=True)
check("install takes the newest good one", c == 0 and r["data"]["version"] == "1.0.0", r)
c, r = run("install", SHOP / "notes-1.1.0.byp", "--dry-run", *D, panel=True)
check("nor does it come in from a file", c == 1 and "Loses your notes. It was not installed" in r["error"], r)
listed = read()
entry("notes", "1.0.0", listed)["withdrawn"] = True
write(listed)
c, r = run("install", "notes", *D, panel=True)
check("nothing is installed when all are withdrawn", c == 1 and "withdrawn" in r["error"], r)
c, r = run("search", "notes", *D)
check("search leaves it out", c == 0 and r["data"]["found"] == [], r)
c, r = run("show", "notes", *D, plain=True)
check("show says why", c == 0 and "withdrawn: Loses your notes" in r and "byp install" not in r and "\x1b" not in r, r)
c, r = run("update", "--dry-run", *D, panel=True)
check("update names the installed one", c == 0 and r["data"]["withdrawn"] == [{"id": "notes", "version": "1.0.0", "reason": "no reason given", "command": "byp off notes"}], r)
c, r = run("doctor", *D, panel=True)
check("doctor names it too", c == 0 and any(f["command"] == "byp off notes" and "withdrawn" in f["reason"] for f in r["data"]["fixes"]), r)
c, r = run("doctor", "--directory", f"{WEB}/none.json", panel=True)
check("doctor goes on without the list", c == 0 and "404" in steps(r) and r["data"]["healthy"], r)
(SHOP / "notes-1.1.0.byp").write_bytes(b"broken")
c, r = run("make-list", SHOP)
check("a broken withdrawn package holds nothing up", c == 0 and "Loses" in entry("notes", "1.1.0")["withdrawn"], r)
(SHOP / "notes-1.1.0.byp").unlink()
c, r = run("make-list", SHOP)
check("a withdrawn version stays without its file", c == 0 and "Loses" in entry("notes", "1.1.0")["withdrawn"], r)
(SHOP / "night-1.0.0.byp").unlink()
c, r = run("make-list", SHOP)
check("one without a file goes, and it says so", c == 0 and "night-1.0.0.byp is not in the folder" in steps(r) and [e["id"] for e in read()["extensions"]] == ["notes", "notes"], r)

# Lists that mean harm
package("good.byp", "good", "1.0.0")
good = {"id": "good", "version": "1.0.0", "file": "good.byp", "sha256": hashlib.sha256((SHOP / "good.byp").read_bytes()).hexdigest()}
H = ("--directory", f"{WEB}/harm.json")
write({"format": 1, "extensions": [{**good, "name": "Go\x1b]0;owned\x07od\u202e", "author": "\x1b[31mAnn\r", "description": "x\ny\x9b", "website": "javascript:alert(1)", "source": "https://example.com@evil.test/",
                                    "notes": "one\x1b[2J\ntwo" + "\nmore" * 500, "keywords": ["\x07" * 9, 5, "k" * 999], "icon": "../../icon.png", "date": "2026-1\x1b", "panel": "^2\x1b[0m"},
                                   {**good, "id": "../../etc\x1b"}], "kits": [{"id": "k\x1b", "name": "\x1b[0m", "extensions": ["\x1b[31mx"]}]}, "harm.json")
hidden = [chr(n) for n in [*range(9), *range(11, 32), *range(127, 160)] if n != 13] + ["\u202e"]
for command in (["search"], ["show", "good"], ["kit"]):
    c, r = run(*command, *H, plain=True)
    check(f"{command[0]} shows nothing hidden", c == 0 and not any(h in r for h in hidden) and not any(w in r for w in ("javascript", "evil.test", "etc")) and len(r) < 6000, repr(r))
c, r = run("show", "good", *H)
check("nor does its JSON", c == 0 and r["data"]["website"] is None and r["data"]["source"] is None and r["data"]["icon"] is None and r["data"]["date"] is None, r)
for name, change, says in [("a wrong hash", {"sha256": "0" * 64}, "not the listed one"), ("a path with ..", {"file": "../good.byp"}, "may not use"), ("a file on this machine", {"file": "file:///etc/passwd"}, "may not use"),
                           ("plain http elsewhere", {"file": "http://example.test/good.byp"}, "may not use"), ("a huge file", {"file": "huge.byp"}, "too large"), ("a missing file", {"file": "gone.byp"}, "404")]:
    write({"format": 1, "extensions": [{**good, **change}]}, "harm.json")
    c, r = run("install", "good", "--dry-run", *H, panel=True)
    check(f"refuses {name}", c == 1 and says in r["error"], r)
for name, place, says in [("a huge list", f"{WEB}/huge.json", "too large"), ("a list that sends us on", f"{WEB}/away.json", "302"), ("a list over plain http", "http://example.test/list.json", "https")]:
    c, r = run("search", "--directory", place)
    check(f"refuses {name}", c == 1 and says in r["error"], r)
write({"format": 1, "extensions": [good]}, "harm.json")
c, r = run("install", "good", "--dry-run", *H, panel=True)
check("a list from before still works", c == 0 and r["data"]["version"] == "1.0.0", r)

server.shutdown()
shutil.rmtree(ROOT, ignore_errors=True)
print(f"\n{passed} passed, {len(failed)} failed, {time.time() - start:.0f} s")
sys.exit(1 if failed else 0)
