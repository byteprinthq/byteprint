"""Takes every part of the panel into one theme and checks that it still builds. Usage: python parts.py <byp> <new folder>"""
import json
import pathlib
import subprocess
import sys

byp, folder = sys.argv[1], pathlib.Path(sys.argv[2])
names = [p["name"] for p in json.loads((pathlib.Path(__file__).parent.parent / "kit/parts.json").read_text(encoding="utf-8"))["parts"]]


def run(where, *words):
    done = subprocess.run([byp, *words, "--json"], cwd=where, capture_output=True, text=True, encoding="utf-8")
    return json.loads(done.stdout)


folder.mkdir(parents=True)
assert run(folder, "create", "all-parts", "--template", "layout")["ok"]
theme = folder / "all-parts"
start = (theme / "src/parts.ts").read_text(encoding="utf-8")
own = [n for n in names if f"'{n}':" in start]
bad = []
for name in names:
    answer = run(theme, "take", name)
    if answer["ok"] == (name in own):  # A part the theme has already is refused.
        bad.append((name, answer.get("error")))
whole = (theme / "src/parts.ts").read_text(encoding="utf-8")
missing = [n for n in names if f"'{n}':" not in whole]
print(len(names), "parts,", len(own), "drawn by the template,", len(bad), "wrong,", len(missing), "missing", bad[:3])
answer = run(theme, "validate")
print("validate:", "fine" if answer["ok"] else answer["error"])
sys.exit(bool(bad or missing or not answer["ok"]))
