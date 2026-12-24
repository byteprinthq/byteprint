"""Fills release/ with everything the install line downloads. Usage: python make-release.py <byp>   (after build-linux.sh)"""
import json
import pathlib
import shutil
import subprocess
import sys

ROOT = pathlib.Path(__file__).parent
OUT = ROOT / "release"
KITS = [{"id": "starter", "name": "Starter", "description": "What a new panel needs first.", "extensions": ["announcements"]}]

entries = []
for folder in sorted(p.parent for p in (ROOT / "extensions").glob("*/extension.json")):
    done = subprocess.run([sys.argv[1], "package", str(folder), "--json"], capture_output=True, text=True, encoding="utf-8")
    answer = json.loads(done.stdout)
    if not answer["ok"]:
        sys.exit(f"{folder.name}: {answer['error']}")
    entry = answer["data"]
    shutil.move(folder / entry["file"], OUT / entry["file"])
    (folder / entry["file"].replace(".byp", ".pteroext")).unlink()
    entries.append(entry)
(OUT / "list.json").write_text(json.dumps({"format": 1, "extensions": entries, "kits": KITS}, indent=2) + "\n", encoding="utf-8", newline="\n")
# The same public key byp carries itself. Empty as long as releases are not signed.
key = "".join(l.strip() for l in (ROOT / "release-key.pub").read_text(encoding="utf-8").splitlines() if not l.startswith("-----"))
install = (ROOT / "install.sh").read_text(encoding="utf-8")
assert install.count("\nkey=''\n") == 1
(OUT / "install.sh").write_text(install.replace("\nkey=''\n", f"\nkey='{key}'\n"), encoding="utf-8", newline="\n")
print(len(entries), "extension(s),", len(KITS), "kit(s)")
