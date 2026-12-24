"""What no quick test shows: power cuts, a full disk, a lost database, big ways back and a new panel version, with real extensions.
Usage: python bench/live.py <byp> <part> <folder>
Parts: cuts (no power), lost (no database), half (half a database), notes (what is known about it when the notes are lost, or another byp comes), second (back to where the way back began), ways, panel (new version of the panel), full. The folder holds roost-2.2.0.byp, roost-2.3.0.byp, news.byp, node.byp, backups-plus.byp and worlds.byp.
Each part makes a panel of its own and takes it down again."""
import gzip
import hashlib
import json
import os
import pathlib
import shutil
import subprocess
import sys
import tempfile
import threading
import time

HERE = pathlib.Path(__file__).parent
BYP, PART, SETS = os.path.abspath(sys.argv[1]), sys.argv[2], pathlib.Path(sys.argv[3])
NAME, PORT = os.environ.get("BENCH", f"byp-panel-{PART}"), {"notes": "58287", "second": "58288", "cuts": "58281", "lost": "58285", "half": "58286", "ways": "58282", "panel": "58283", "full": "58284"}[PART]
BOX, DB = f"{NAME}-panel-1", f"{NAME}-database-1"
HOME = tempfile.mkdtemp(prefix="byp-live-")
ENV = {**os.environ, "BYP_HOME": HOME, "BYP_PANEL": f"docker:{BOX}", "BENCH": NAME, "PORT": PORT, "MSYS_NO_PATHCONV": "1"}
sys.stdout.reconfigure(encoding="utf-8", line_buffering=True)
failed = 0
BEGAN, LIMIT = time.time(), 60 * int(os.environ.get("MINUTES", "30"))  # nothing may hold the computer for longer
LEFT = set()  # tables byp named because an extension does not take them along


def run(*words, **more):
    return subprocess.run([str(w) for w in words], capture_output=True, text=True, encoding="utf-8", env={**ENV, **more}, timeout=900)


def compose(*words, files=("compose.yml",), **more):
    return run("docker", "compose", *(w for f in files for w in ("-f", HERE / f if (HERE / f).exists() else f)), *words, **more)


def byp(*words, **more):
    r = run(BYP, *words, "--json", **more)
    try:
        return r.returncode, json.loads(r.stdout)
    except ValueError:
        return r.returncode, {"error": r.stdout + r.stderr}


def box(script, user="nginx"):
    return run("docker", "exec", "-u", user, BOX, "sh", "-c", script).stdout


def sql(query):
    return run("docker", "exec", "-e", "MYSQL_PWD=bench", DB, "mariadb", "-uroot", "panel", "-Nse", query).stdout.strip()


def check(name, good, detail=""):
    global failed
    if time.time() - BEGAN > LIMIT:
        sys.exit(f"FAIL over {LIMIT // 60} minutes, stopped before: {name}")
    failed += not good
    print("ok  " if good else "FAIL", name, "" if good else f"| {str(detail)[:900]}")


def up():
    return int(box("curl -s http://127.0.0.1/ | wc -c") or 0) > 500


def ready():
    for _ in range(60):
        if sql("select 1") == "1" and up():
            return True
        time.sleep(2)
    return False


def snap():
    """Every file of every extension, what was uploaded, the rows of the panel and every table of ours."""
    # Of the page files only the build browsers get: the panel keeps the one before it for pages that are still open.
    files = box("cd /app && { find extensions storage/app/private/extension-files -type f ! -path '*/.locks/*'; for a in public/assets/extensions/*/; do "
                "[ -s ${a}_current ] && echo ${a}_current && find $a$(cat ${a}_current) -type f; done; } | tr '\\n' '\\0' | xargs -0 sha256sum | sort -k2")
    tables = [t for t in sql("show tables").split() if t.startswith(("newsx", "worldx", "backups_plus", "bplus")) or t in LEFT]
    rows = {t: sql(f"select * from `{t}`") for t in tables}
    return {"files": files, "tables": rows, "panel": sql("select identifier, version, enabled from extensions order by 1"), "settings": sql("select extension, `key`, value from extension_settings order by 1, 2")}


def differs(a, b):
    """Nothing, or the names of what differs with the first few lines of files."""
    lines = sorted(set(a["files"].splitlines()) ^ set(b["files"].splitlines()), key=lambda l: l[66:])
    return [k for k in a if a[k] != b[k]] + [l[:8] + l[64:] + (" gone" if l in a["files"] else " new") for l in lines[:6]] + ([a["panel"], b["panel"]] if a["panel"] != b["panel"] else []) or "nothing"


def last():
    points = byp("history")[1]["data"]["points"]
    return points[-1] if points else {"number": 0}


def back():
    """The way back, with the database when the change kept one."""
    return byp("undo", *(["--with-database"] if last()["database"] else []), "--yes")


def mine():
    """What an owner does with them: a colour, a picture, news."""
    box(f"mkdir -p /app/storage/app/private/extension-files/roost && echo picture > /app/storage/app/private/extension-files/roost/{'a' * 40}.png")
    sql("insert ignore into extension_settings (extension, `key`, value, scope) values ('roost', 'darkPrimary', '\"#123456\"', 'global')")
    sql("insert into newsx_notes (kind, place, targets, texts, main) values ('news', 'top', '[]', '{\"en\": \"written by the owner\"}', 'en')")


def state():
    return {e["id"]: (e["version"], e["on"], e["error"]) for e in byp("list")[1]["data"]["extensions"]}


def start(files=("compose.yml",), **more):
    r = compose("up", "-d", "--wait", files=files, **more)
    if r.returncode:
        sys.exit(r.stderr)
    r = compose("exec", "-T", "panel", "php", "artisan", "migrate", "--seed", "--force", files=files, **more)
    check("bench: a panel of its own", ready(), r.stdout + r.stderr)


def cut(words, wait, stop):
    """Starts byp, waits, and then pulls the plug. Says whether it was still working."""
    p = subprocess.Popen([BYP, *map(str, words), "--json"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env=ENV)
    time.sleep(wait)
    working = p.poll() is None
    if stop == "power":
        p.kill()
        run("docker", "kill", BOX, DB)
        p.wait()
        run("docker", "start", DB, BOX)
        check("  the panel starts again", ready())
        return working, ""
    # The database cannot be reached for a minute, while byp goes on.
    net = f"{NAME}_default"
    run("docker", "network", "disconnect", net, DB)
    threading.Timer(60, lambda: run("docker", "network", "connect", "--alias", "database", net, DB)).start()
    out = p.communicate(timeout=900)[0].decode("utf-8", "replace")
    while f"{DB} " not in run("docker", "network", "inspect", net, "--format", "{{range .Containers}}{{.Name}} {{end}}").stdout:
        time.sleep(2)
    ready()
    return working, out


def cuts(stop="power"):
    start()
    for one in ("roost-2.2.0", "news"):
        c, r = byp("install", SETS / f"{one}.byp", "--yes", "--allow-design")
        check(f"install {one}", c == 0 and up(), r)
    mine()
    before = snap()
    check("bench: something to lose", "written by the owner" in str(before["tables"]) and "#123456" in before["settings"] and "extension-files/roost" in before["files"])
    for _ in (stop,):
        for words in (["install", SETS / "roost-2.3.0.byp", "--yes", "--allow-design"], ["remove", "news", "--yes"], ["install", SETS / "worlds.byp", "--yes"]):
            hits = 0
            for wait in ((1.5, 3, 5, 8, 12, 17) if stop == "power" else (5, 9)):
                name = f"{stop} gone {wait} s into byp {words[0]} {pathlib.Path(words[1]).stem}"
                old = last()["number"]
                began = time.time()
                working, out = cut(words, wait, stop)
                print(f"     over after {time.time() - began:.0f} s", "" if stop == "power" else f"| {out[-420:].strip()}")
                hits += working
                now = last()
                if now["number"] == old or now["result"] not in ("unfinished", "done"):
                    check(f"{name}: nothing had changed, or it is back already", differs(before, snap()) == "nothing" and up(), [differs(before, snap()), now, out[-500:]])
                    continue
                # Cut off half way, or done: byp says which, and the way back is the same.
                said = now["result"] == "done" or "byp undo" in json.dumps(byp("doctor")[1])
                c, r = back()
                check(f"{name}: {now['result']}, and undo brings all back", said and c == 0 and differs(before, snap()) == "nothing" and up(), [differs(before, snap()), said, c, r, out[-500:]])
                if not working:
                    break
            check(f"bench: {stop} hit byp {words[0]} while it worked", hits > 0)
    c, r = byp("install", SETS / "worlds.byp", "--yes")
    check("after all that an install works", c == 0 and up(), r)


def ways():
    start()
    # Two at once: one command after the other waits, or says so.
    one, two = (subprocess.Popen([BYP, "install", str(SETS / f"{n}.byp"), "--yes", "--wait", "--json"], stdout=subprocess.PIPE, env=ENV) for n in ("news", "worlds"))
    a, b = one.communicate()[0], two.communicate()[0]
    check("two at the same time, with --wait both arrive", one.returncode == two.returncode == 0 and set(state()) == {"news", "worlds"} and up(), [a, b])
    c, r = byp("install", SETS / "node.byp", SETS / "backups-plus.byp", "--yes")
    check("two in one command", c == 0 and {"node", "backups-plus"} <= set(state()), r)
    c, r = byp("install", SETS / "roost-2.2.0.byp", "--yes", "--allow-design")
    check("roost", c == 0 and up(), r)
    mine()
    before = snap()
    keep = pathlib.Path(tempfile.mkdtemp(prefix="byp-kept-"))
    c, saved = byp("backup", keep)
    check("backup", c == 0, saved)
    c, r = byp("remove", "news", "--yes")
    check("news is gone with its tables", c == 0 and not any(t.startswith("newsx") for t in snap()["tables"]), r)
    c, r = byp("undo", "news", "--with-database", "--yes")
    check("undo --with-database brings all of it back", c == 0 and differs(before, snap()) == "nothing" and up(), [differs(before, snap()), r])
    c, r = byp("install", SETS / "roost-2.3.0.byp", "--yes", "--allow-design")
    check("roost 2.3.0", c == 0, r)
    sql("delete from newsx_notes")
    for gone in ("worlds", "backups-plus"):
        c, r = byp("remove", gone, "--yes")
        check(f"remove {gone}", c == 0, r)
    box("rm -rf /app/storage/app/private/extension-files/roost", "root")
    c, r = byp("backup", "restore", saved["data"]["file"], "--yes")
    check("backup restore brings back the whole panel", c == 0 and differs(before, snap()) == "nothing" and up(), [differs(before, snap()), r])
    c, r = byp("doctor")
    check("doctor is content", c == 0, r)
    for one in ("backups-plus", "node", "roost", "news", "worlds"):
        c, r = byp("remove", one, "--yes")
        check(f"remove {one}", c == 0, r)
        LEFT.update(r["data"]["tables"])
    after = snap()
    print("     named as left behind:", ", ".join(sorted(LEFT)) or "none")
    check("nothing of them is left that was not named", after["files"].split()[0] == hashlib.sha256(b"").hexdigest() and set(after["tables"]) == LEFT and not after["panel"] and not after["settings"], after)
    shutil.rmtree(keep)


def closed():
    return "down" in box("ls /app/storage/framework")


def notes():
    """What byp noted about this panel."""
    return next(pathlib.Path(HOME).glob("*/memory.json"))


def stop_at(words, moment, power=False, then=None, home=None):
    """Starts byp and kills it at a moment: a shell line for the database box that ends when it has come. Says whether byp still worked."""
    watch = subprocess.Popen(["docker", "exec", "-e", "MYSQL_PWD=bench", DB, "sh", "-c", moment], stdout=subprocess.PIPE, env=ENV) if moment else None
    p = subprocess.Popen([BYP, *map(str, words), "--json"], stdout=subprocess.PIPE, stderr=subprocess.STDOUT, env={**ENV, "BYP_HOME": home or HOME})
    if watch:
        watch.wait(timeout=300)
    else:
        while p.poll() is None and "yes" not in box("[ -e /app/extensions/news/extension.json ] && echo yes"):
            time.sleep(0.05)
    working = p.poll() is None
    if then:
        then()
        return working, p.communicate(timeout=300)[0].decode("utf-8", "replace")
    p.kill()
    if power:
        run("docker", "kill", BOX, DB)
        run("docker", "start", DB, BOX)
    p.wait()
    # What had begun inside the panel comes to its end.
    quiet = 0
    for _ in range(120):
        quiet = quiet + 1 if sql("select count(*) from information_schema.processlist where user = 'pterodactyl' and command <> 'Sleep'") == "0" else 0
        if quiet > 3 and box("php -v"):
            break
        time.sleep(1)
    return working, ""


def loading(wait=0.0):
    """Waits until the big table is being filled, and then a little longer."""
    ask = "mariadb -uroot -Nse \"select count(*) from information_schema.processlist where info like 'INSERT INTO \\`big_rows%'\""
    return f'i=0; while [ $i -lt 9000 ]; do [ "$({ask})" != 0 ] && {{ sleep {wait}; exit; }}; i=$((i+1)); sleep 0.02; done'


def half():
    """Going back with the database is cut off while it loads. Nothing may call that finished, and one command finishes it."""
    start()
    for one in ("roost-2.2.0", "news"):
        c, r = byp("install", SETS / f"{one}.byp", "--yes", "--allow-design")
        check(f"install {one}", c == 0 and up(), r)
    mine()
    sql("create table big_rows (id int auto_increment primary key, v varchar(200)); insert into big_rows (v) values (repeat('x', 200))")
    for _ in range(18):
        sql("insert into big_rows (v) select v from big_rows")
    rows = lambda: sql("select count(*) from big_rows")
    before, all_rows = snap(), rows()
    undo = ["undo", "news", "--with-database", "--yes"]
    same = lambda: differs(before, snap()) == "nothing" and rows() == all_rows
    seen = lambda: [differs(before, snap()), rows(), "closed" if closed() else "open"]
    point = lambda: next(p for p in reversed(byp("history")[1]["data"]["points"]) if p["command"] == "remove news")

    def refused(name, words, number):
        c, r = byp(*words)
        check(f"  {name} is refused and names the way", c == 1 and f"byp undo {number} --with-database" in r.get("error", ""), r)

    filled = f'({loading()}); i=0; while [ $i -lt 9000 ]; do [ "$(mariadb -uroot panel -Nse "select count(*) from big_rows" 2>/dev/null)" = {all_rows} ] && exit; i=$((i+1)); done'
    rounds = [("as soon as it loads", loading(), False), ("a second later", loading(1), False), ("without power", loading(0.4), True), ("once the big table is in", filled, False), ("before it loads", None, False)]
    for n, (name, moment, power) in enumerate(rounds):
        c, r = byp("remove", "news", "--yes")
        check(f"cut off {name}: bench, news is removed", c == 0, r)
        working, _ = stop_at(undo, moment, power)
        was, number = [rows(), closed()], point()["number"]
        print(f"     cut off while it worked: {working}, rows {was[0]} of {all_rows}, closed: {was[1]}")
        check("  bench: it was cut off in the middle", working and (moment is None or (was[1] and (was[0] != all_rows) == (moment != filled))), was)
        c, r = byp("doctor")
        check("  doctor says it and names only the way", c == 0 and [f["command"] for f in r["data"]["fixes"]] == [f"byp undo {number} --with-database"] and "half there" in json.dumps(r["steps"]), r)
        refused("a plain undo", ["undo", "--yes"], number)
        check("  and calls nothing done", point()["result"] == "unfinished" and [rows(), closed()] == was, [point(), rows(), closed(), was])
        if n == 0:
            for name, words in {"install": ["install", SETS / "worlds.byp", "--yes"], "remove": ["remove", "roost", "--yes"], "update": ["update", "--yes"], "off": ["off", "roost"], "off --all": ["off", "--all"],
                                "theme": ["theme", "classic"], "backup": ["backup", HOME], "doctor --fix": ["doctor", "--fix", "--yes"], "doctor --find": ["doctor", "--find"], "undo of another": ["undo", "roost", "--yes"],
                                "undo of another with the database": ["undo", "1", "--with-database", "--yes"], "admin": ["admin", "--yes"], "a dry run": ["install", SETS / "worlds.byp", "--dry-run"]}.items():
                refused(name, words, number)
            check("  none of them changed anything", [rows(), closed()] == was, [rows(), closed(), was])
            said = byp("list")[1]
            check("  a command that only looks says it too", "half there" in json.dumps(said), said)
        # The same command, the one byp names, and the one without a name all finish it.
        c, r = byp(*[undo, ["undo", number, "--with-database", "--yes"], ["undo", "--with-database", "--yes"], undo, undo][n])
        check("  finished: everything is back and the panel is open", c == 0 and same() and not closed() and up(), [seen(), r])
        c, r = byp("doctor")
        check("  doctor is content", c == 0 and r["data"]["healthy"] and point()["result"] == "undone", [r, point()])

    # Cut off twice, and the panel closed by its owner
    byp("remove", "news", "--yes")
    box("cd /app && php artisan down --secret=live-secret")
    stop_at(undo, loading())
    working, _ = stop_at(["undo", "--with-database", "--yes"], loading(0.3))
    check("cut off twice, on a panel its owner had closed", working and rows() != all_rows, seen())
    c, r = byp("undo", "--with-database", "--yes")
    check("  finished: everything is back and it is still closed, by the owner's word", c == 0 and same() and "live-secret" in box("cat /app/storage/framework/down"), [seen(), r])
    box("cd /app && php artisan up")

    # The other way: to the database from before
    byp("remove", "news", "--yes")
    stop_at(undo, loading())
    number, safety = point()["number"], last()["number"]
    c, r = byp("doctor")
    check("the copy from before is named too", f"byp undo {safety} --with-database" in json.dumps(r), r)
    c, r = byp("undo", safety, "--with-database", "--yes")
    check("  going back to that works, and the panel is open", c == 0 and rows() == all_rows and not closed(), [seen(), r])
    c, r = byp("doctor")
    check("  then nothing is left of it, and the removal can be undone as before", c == 0 and r["data"]["healthy"] and point()["result"] == "done", [r, point()])
    c, r = byp(*undo)
    check("  and with the database everything is back", c == 0 and same() and up(), [seen(), r])

    # The database refuses, before and in the middle
    byp("remove", "news", "--yes")
    gone, now = "alter user 'pterodactyl'@'%' identified by 'nope'", snap()
    sql(gone)
    c, r = byp(*undo)
    check("a database that refuses: nothing is begun, the panel is not closed", c == 1 and not closed() and "Nothing was changed" in r["error"], [closed(), r])
    sql("alter user 'pterodactyl'@'%' identified by 'bench'")
    check("  really nothing", differs(now, snap()) == "nothing" and up(), differs(now, snap()))

    def break_off():
        sql(gone)
        for one in sql("select id from information_schema.processlist where user = 'pterodactyl'").split():
            sql(f"kill {one}")
    working, out = stop_at(undo, loading(), then=break_off)
    number = point()["number"]
    check("it refuses in the middle: byp says that the panel stays closed and names the way", working and closed() and f"byp undo {number} --with-database" in out, [closed(), out[-900:]])
    c, r = byp("install", SETS / "worlds.byp", "--yes")
    check("  the next command knows it too", c == 1 and f"byp undo {number} --with-database" in r["error"] and closed(), r)
    c, r = byp(*undo)
    check("  as long as it refuses nothing is called done", c == 1 and "does not answer" in r["error"] and closed(), r)
    sql("alter user 'pterodactyl'@'%' identified by 'bench'")
    c, r = byp(*undo)
    check("  the database is back: all is back, and the panel is open", c == 0 and same() and not closed() and up(), [seen(), r])

    # byp closed it, and could not open it again
    def left_closed():
        box("cd /app && php artisan down")
        notes().write_text(json.dumps({**json.loads(notes().read_text()), "closed": True}))
    left_closed()
    c, r = byp("doctor")
    check("closed by byp: doctor says who it was", "byp closed it" in json.dumps(r), r)
    c, r = byp("install", SETS / "worlds.byp", "--yes")
    check("  the next command opens it, says so and works", c == 0 and "open again" in json.dumps(r["steps"]) and not closed() and up(), r)
    left_closed()
    c, r = byp("doctor", "--fix")
    check("  doctor --fix opens it without a question", c == 0 and not closed(), r)
    c, r = byp("remove", "worlds", "--yes")
    check("  and it is forgotten then", c == 0 and "open again" not in json.dumps(r["steps"]), r)
    LEFT.update(r["data"]["tables"])

    # A restore is the same kind of thing
    c, saved = byp("backup", HOME)
    check("backup", c == 0, saved)
    before = snap()
    byp("remove", "news", "--yes")
    working, _ = stop_at(["backup", "restore", saved["data"]["file"], "--yes"], loading())
    check("backup restore cut off", working and closed() and rows() != all_rows, seen())
    for words in (["install", SETS / "worlds.byp", "--yes"], ["undo", "--yes"], ["undo", "news", "--with-database", "--yes"]):
        c, r = byp(*words)
        check(f"  byp {words[0]} is refused and names the way", c == 1 and "byp backup restore" in r.get("error", "") and closed(), r)
    c, r = byp("backup", "restore", saved["data"]["file"], "--yes")
    check("  the same restore again finishes it", c == 0 and same() and not closed() and up(), [seen(), r])
    kept = r["data"]["before"]
    c, r = byp("backup", "restore", kept, "--yes")
    check("  and what it kept is the panel from before, not half of one", c == 0 and "news" not in state() and rows() == all_rows and up(), [state(), rows(), r])


def other_notes(second_way=False):
    """Another byp, and lost or damaged notes: nobody may take half a database for a whole one. Then the second way out of it."""
    start()
    for one in (SETS / "roost-2.2.0.byp", SETS / "news.byp", HERE / "extensions/notes.byp"):
        c, r = byp("install", one, "--yes", "--allow-design")
        check(f"install {one.stem}", c == 0 and up(), r)
    mine()
    sql("create table big_rows (id int auto_increment primary key, v varchar(200)); insert into big_rows (v) values (repeat('x', 200))")
    for _ in range(18):
        sql("insert into big_rows (v) select v from big_rows")
    rows = lambda: sql("select count(*) from big_rows")
    before, all_rows = snap(), rows()
    same = lambda: differs(before, snap()) == "nothing" and rows() == all_rows
    seen = lambda: [differs(before, snap()), rows(), "closed" if closed() else "open"]
    noted = lambda: "yes" in box("ls /app/var/.byteprint-database.json /app/storage/.byteprint-database.json 2>/dev/null | grep -q . && echo yes")
    points = lambda: byp("history")[1]["data"]["points"]
    point = lambda command: next(p for p in reversed(points()) if p["command"] == command)
    away = tempfile.mkdtemp(prefix="byp-away-")
    other = lambda *words: byp(*words, BYP_HOME=away)
    news = ["undo", "news", "--with-database", "--yes"]

    if second_way:
        return ways_out(news, point, points, noted, same, seen, rows, all_rows)
    c, whole = byp("backup", HOME)
    check("backup", c == 0, whole)

    # Another byp comes
    byp("remove", "news", "--yes")
    working, _ = stop_at(news, loading())
    was = [rows(), closed()]
    check("bench: cut off in the middle", working and was[1] and was[0] != all_rows, was)
    check("the note is in the panel", noted())
    number = point("remove news")["number"]
    def refused(when):
        for name, words in {"off": ["off", "roost"], "backup": ["backup", away], "doctor --fix": ["doctor", "--fix", "--yes"], "install": ["install", SETS / "worlds.byp", "--yes"], "undo": ["undo", "--yes"],
                            "undo --with-database": ["undo", "--with-database", "--yes"], "remove": ["remove", "roost", "--yes"], "settle": ["settle", "--yes"], "a dry run": ["off", "roost", "--dry-run"]}.items():
            c, r = other(*words)
            check(f"  {when}: {name} is refused and says where the copies are", c == 1 and "half there" in json.dumps(r) and pathlib.Path(HOME).name in json.dumps(r) and f"byp undo {number} --with-database" in json.dumps(r).replace("\\", ""), r)
        c, r = other("doctor")
        check(f"  {when}: doctor says it", "half there" in json.dumps(r["steps"]) and len(r["data"]["fixes"]) == 1, r)
        check(f"  {when}: nothing was changed or saved", [rows(), closed()] == was and not list(pathlib.Path(away).glob("*.tar.gz")), [rows(), closed()])
    refused("another byp")
    compose("up", "-d", "--wait", "--force-recreate", "panel")
    ready()
    c, r = other("off", "roost")
    check("  in a new container too", noted() and c == 1 and "half there" in r["error"], r)
    # A new container forgets the maintenance page, which lies in it.
    c, r = other("doctor")
    check("  doctor says that it is open", not closed() and "open for visitors" in json.dumps(r["steps"]), [closed(), r])

    # The notes here are gone
    notes().unlink()
    c, r = byp("off", "roost")
    check("without memory.json the way is still named", c == 1 and f"byp undo {number} --with-database" in r["error"] and "computer" not in r["error"], r)
    c, r = byp(*news)
    check("  and finishes it: all is back, open, and the note is gone", c == 0 and same() and not closed() and not noted() and up(), [seen(), noted(), r])
    c, r = other("off", "roost")
    check("  then the other byp works", c == 0, r)
    other("undo", "--yes")

    # memory.json is cut
    keep = notes().read_bytes()
    notes().write_bytes(keep[:len(keep) // 2])
    for words in (["off", "roost"], ["install", SETS / "worlds.byp", "--yes"], ["doctor", "--fix", "--yes"], ["undo", "--yes"]):
        c, r = byp(*words)
        check(f"cut notes: {words[0]} is refused", c == 1 and "cannot be read" in r["error"] and "--new-notes" in r["error"] and notes().read_bytes() == keep[:len(keep) // 2], r)
    for words in (["list"], ["doctor"], ["off", "roost", "--dry-run"]):
        c, r = byp(*words)
        check(f"  {words[0]} only warns", c == 0 and "cannot be read" in json.dumps(r["steps"]) and notes().read_bytes() == keep[:len(keep) // 2], r)
    c, r = byp("off", "news", "--new-notes")
    old = list(notes().parent.glob("memory.json.unreadable-*"))
    check("  --new-notes goes on and keeps the old file", c == 0 and len(old) == 1 and old[0].read_bytes() == keep[:len(keep) // 2] and json.loads(notes().read_text())["loading"] is None, [r, old])
    byp("undo", "--yes")
    notes().write_bytes(keep)

    # Cut notes and half a database
    byp("remove", "news", "--yes")
    stop_at(news, loading())
    number = point("remove news")["number"]
    notes().write_bytes(b"{")
    c, r = byp(*news)
    check("cut notes and half a database: refused", c == 1 and "cannot be read" in r["error"] and closed(), r)
    c, r = byp("undo", number, "--with-database", "--yes", "--new-notes")
    check("  with new notes it is finished", c == 0 and same() and not closed() and not noted() and up(), [seen(), r])

    # The note cannot be written
    byp("remove", "news", "--yes")
    after = snap()
    box("chown root /app/var && chmod 755 /app/var", "root")
    c, r = byp(*news)
    check("the note cannot be written: nothing is begun, and it says so", c == 1 and "Nothing was changed" in r["error"] and "note" in r["error"] and differs(after, snap()) == "nothing" and rows() == all_rows and not closed(), [differs(after, snap()), r])
    box("chown nginx /app/var", "root")

    # Another byp settles it with a whole backup, and the first one hears of it
    working, _ = stop_at(news, loading())
    c, r = other("backup", "restore", whole["data"]["file"], "--yes")
    check("another byp settles it with a whole backup", working and c == 0 and same() and not closed() and not noted() and up(), [seen(), r])
    c, r = byp("off", "roost")
    check("  the first one says that it may be settled, and how to say so", c == 1 and r["error"].endswith("byp settle"), r)
    c, r = byp("settle", "--yes")
    check("  --yes is not enough for that", c == 1 and "terminal" in r["error"], r)
    c, r = byp("doctor")
    check("  doctor sends to look first, and does not advise to close a panel that runs", [f["command"] for f in r["data"]["fixes"]] == ["byp settle"] and "artisan down" not in json.dumps(r), r)
    sql("insert into newsx_notes (kind, place, targets, texts, main) values ('news','top','[]','{\"en\": \"after it was settled\"}','en')")
    late = "select count(*) from newsx_notes where texts like '%after it was settled%'"
    c, r = byp(*news)
    copy = points()[-1]["number"]
    check("  going back all the same works", c == 0 and sql(late) == "0" and not closed() and not noted() and up(), [sql(late), seen(), r])
    c, r = byp("undo", copy, "--with-database", "--yes")
    check("  and what was saved since is in its copy", c == 0 and sql(late) == "1", [copy, sql(late), r])
    sql("delete from newsx_notes where texts like '%after it was settled%'")

    # The panel's note is lost while the database is half there, and somebody takes the second way
    byp("remove", "news", "--yes")
    working, _ = stop_at(news, loading())
    first, second = point("remove news")["number"], points()[-1]["number"]
    box("rm -f /app/var/.byteprint-database.json")
    check("the note is lost while the database is half there", working and closed() and not noted() and first != second, [working, closed(), noted(), first, second])
    c, r = byp("doctor")
    check("  the panel is still closed by byp, so doctor names the way back first", [f["command"] for f in r["data"]["fixes"]] == [f"byp undo {first} --with-database"], r)
    working, _ = stop_at(["undo", second, "--with-database", "--yes"], loading(0.3))
    c, r = byp("doctor")
    check("  cut off again: both ways are still named", working and f"byp undo {first} --with-database" in json.dumps(r) and f"byp undo {second} --with-database" in json.dumps(r), r)
    box("rm -f /app/var/.byteprint-database.json")
    c, r = byp("undo", second, "--with-database", "--yes")
    check("  the second way works", c == 0 and rows() == all_rows and not closed() and not noted() and up(), [rows(), closed(), noted(), r])
    c, r = byp("doctor")
    check("  then nothing is left unfinished", c == 0 and r["data"]["healthy"] and point("remove news")["result"] == "done", [r, point("remove news")])
    c, r = byp(*news)
    check("  and the removal can be undone as before", c == 0 and same() and up(), [seen(), r])

    # A restore over half a database is cut off: the copy of that is no way back
    byp("remove", "news", "--yes")
    stop_at(news, loading())
    file = whole["data"]["file"]
    working, _ = stop_at(["backup", "restore", file, "--yes"], loading(), home=away)
    check("a restore over half a database is cut off", working and noted() and closed(), [working, noted(), closed()])
    for name, run in (("here", byp), ("there", other)):
        c, r = run("doctor")
        check(f"  {name}: no way leads to the copy of half a database", [f["command"] for f in r["data"]["fixes"]] == ["byp backup restore <file>"] and "000001" not in json.dumps(r["data"]), r)
    poor = sorted(pathlib.Path(away).glob("*/points/*/backup.tar.gz"))[-1]
    c, r = other("backup", "restore", poor, "--yes")
    check("  that copy itself is refused, and --yes is not enough", c == 1 and "--half" in r["error"] and noted(), r)
    c, r = other("backup", "restore", file, "--yes")
    check("  a whole backup settles it", c == 0 and rows() == all_rows and not closed() and not noted() and up(), [rows(), r])
    c, r = other("undo", "--yes")


def ways_out(news, point, points, noted, same, seen, rows, all_rows):
    # The second way: back to where the way back began
    def second(name, change, undo):
        c, r = byp(*change)
        check(f"{name}: bench", c == 0, r)
        after, command = snap(), points()[-1]["command"]
        working, _ = stop_at(undo, loading(0.3))
        safety = points()[-1]["number"]
        check("  bench: cut off", working and rows() != all_rows, [working, rows()])
        c, r = byp("undo", safety, "--with-database", "--yes")
        check("  the second way: files, rows and tables fit together", c == 0 and differs(after, snap()) == "nothing" and rows() == all_rows and not closed(), [differs(after, snap()), rows(), r])
        check("  its words name the right points", f"point {point(command)['number']} did not come to its end" in json.dumps(r) and f"point {safety}" in json.dumps(r), r)
        c, r = byp("doctor")
        check("  doctor is content, and the change can be undone as before", c == 0 and r["data"]["healthy"] and point(command)["result"] == "done" and not noted(), [r, point(command)])
        c, r = byp(*undo)
        check("  and that brings all back", c == 0 and same() and up(), [seen(), r])
        c, r = byp("doctor")
        check("  doctor is content then too", c == 0 and r["data"]["healthy"] and point(command)["result"] == "undone", [r, point(command)])
    second("a theme that was removed", ["remove", "roost", "--yes"], ["undo", "roost", "--with-database", "--yes"])
    second("an extension that was updated", ["install", HERE / "extensions/notes-1.1.0.byp", "--yes"], ["undo", "notes", "--with-database", "--yes"])

    # The copy cannot be loaded: byp goes back by itself, with the files
    byp("remove", "roost", "--yes")
    after, file = snap(), notes().parent / f"points/{points()[-1]['number']:06}/database.sql.gz"
    good = file.read_bytes()
    file.write_bytes(gzip.compress(gzip.decompress(good)[:200000] + b";\nnonsense;\n"))
    c, r = byp("undo", "roost", "--with-database", "--yes")
    check("a copy that cannot be loaded: everything is as it was a moment ago", c == 1 and "a moment ago" in r["error"] and differs(after, snap()) == "nothing" and rows() == all_rows and not closed() and not noted(), [differs(after, snap()), r])
    c, r = byp("doctor")
    check("  doctor is content", c == 0 and r["data"]["healthy"], r)
    file.write_bytes(good)
    c, r = byp("undo", "roost", "--with-database", "--yes")
    check("  with a good copy it works", c == 0 and same(), [seen(), r])



def panel():
    old, new = os.environ.get("FROM", "v2.0.0-beta.4"), os.environ.get("TO", "v2.0.0")
    start(TAG=old)
    for one in ("roost-2.2.0", "news", "worlds"):
        c, r = byp("install", SETS / f"{one}.byp", "--yes", "--allow-design")
        check(f"{old}: install {one}", c == 0 and up(), r)
    if "news" in state():
        mine()
    before = snap()
    c, r = byp("backup", HOME)
    check("backup before it", c == 0, r)
    compose("up", "-d", "--wait", TAG=new)
    r = compose("exec", "-T", "panel", "php", "artisan", "migrate", "--seed", "--force", TAG=new)
    check(f"{new} starts", ready(), r.stdout + r.stderr)
    after = snap()
    check("all extensions are there and on", differs(before, after) == "nothing" and all(e[1] and not e[2] for e in state().values()), [differs(before, after), state()])
    c, r = byp("doctor")
    print("     doctor:", c, json.dumps(r)[:700])
    c, r = byp("install", SETS / "roost-2.3.0.byp", "--yes", "--allow-design")
    check("an update works on it", c == 0 and up(), r)
    c, r = byp("undo", "--yes")
    check("undo works on it", c == 0 and up() and state()["roost"][0] == "2.2.0", r)
    for one in list(state()):
        c, r = byp("remove", one, "--yes")
        check(f"remove {one}", c == 0 and up(), r)


def full():
    """The disk under the extensions has 40 MB, and is filled up."""
    extra = pathlib.Path(HOME) / "small.yml"
    small = '{ driver_opts: { type: tmpfs, device: tmpfs, o: "size=40m,mode=0777" } }'
    extra.write_text(f"volumes:\n  extensions: {small}\n  uploads: {small}\n  assets: {small}\n", encoding="utf-8")
    start(files=("compose.yml", extra))
    c, r = byp("install", SETS / "roost-2.2.0.byp", "--yes", "--allow-design")
    check("install roost", c == 0 and up(), r)
    c, r = byp("install", SETS / "news.byp", "--yes")
    check("install news", c == 0 and up(), r)
    mine()
    before = snap()
    for where in ("/app/extensions", "/app/public/assets/extensions", "/app/storage/app"):
        for room in (0, 300, 1500):
            free = int(box(f"df -k {where} | tail -1 | awk '{{print $4}}'"))
            box(f"dd if=/dev/zero of={where}/.fill bs=1024 count={max(free - room, 0)}", "root")
            for words in (["install", SETS / "roost-2.3.0.byp"], ["install", SETS / "worlds.byp"], ["remove", "news"]):
                c, r = byp(*words, "--yes", *(["--allow-design"] if words[0] == "install" else []))
                name = f"{where} with {room} kB left: byp {words[0]} {pathlib.Path(words[1]).stem}"
                if c == 0:
                    print(f"     {name}: it fitted")
                    u, r = back()
                now = snap()
                if c and "It may have left tables behind" in json.dumps(r):
                    # The one thing a failed install can leave, and byp names the way to get rid of it.
                    byp("undo", words[1].stem, "--with-database", "--yes")
                    now = snap()
                tidy = {**now, "files": "".join(l + "\n" for l in now["files"].splitlines() if not l.endswith("/.fill"))}
                check(f"{name}: all is as before", differs(before, tidy) == "nothing" and up(), [differs(before, tidy), r])
                if differs(before, tidy) != "nothing":
                    # What it says must work once there is room again.
                    box(f"rm -f {where}/.fill", "root")
                    u, r = back()
                    check("   with room again undo brings it back", differs(before, snap()) == "nothing" and up(), [differs(before, snap()), r])
                    box(f"dd if=/dev/zero of={where}/.fill bs=1024 count={max(free - room, 0)}", "root")
            box(f"rm -f {where}/.fill", "root")
    c, r = byp("install", SETS / "roost-2.3.0.byp", "--yes", "--allow-design")
    check("with room again it works", c == 0 and up(), r)


try:
    {"cuts": cuts, "lost": lambda: cuts("database"), "half": half, "notes": other_notes, "second": lambda: other_notes(True), "ways": ways, "panel": panel, "full": full}[PART]()
finally:
    compose("down", "-v")
    shutil.rmtree(HOME, ignore_errors=True)
print(f"\n{'all good' if not failed else f'{failed} failed'}")
sys.exit(bool(failed))
