#!/usr/bin/env bash
# The inventory: what the extensions use of the panel and of Wings, with where. Needs a bench panel (bench/up.sh, BENCH says which).
#   bench/needs.sh <folder with extensions> <needs.json>     reads them; prints a summary and what the panel does not have even now
#   bench/needs.sh --known <needs.json>                      writes kit/panel.json: this panel is the one everything was tried on
set -eu
cd "$(dirname "$0")"
panel=${BENCH:-byteprint-bench}-panel-1
inside() { MSYS_NO_PATHCONV=1 docker exec -i "$panel" "$@"; }
MSYS_NO_PATHCONV=1 docker cp -q ../runtime/future/needs.php "$panel:/tmp/needs.php"
if [ "$1" = --known ]; then
    inside sh -c 'cat >/tmp/needs.json' <"$2"
    inside php /tmp/needs.php facts /tmp/needs.json | tail -1 | python3 -c 'import json, sys; print(json.dumps(json.load(sys.stdin), ensure_ascii=False, indent=0, separators=(",", ":")))' >../kit/panel.json
    exit
fi
inside sh -c 'rm -rf /tmp/needs && mkdir /tmp/needs'
MSYS_NO_PATHCONV=1 docker cp -q "$1/." "$panel:/tmp/needs/"
inside sh -c 'php /tmp/needs.php read - /tmp/needs/*' | tail -1 >"$2"
python3 - "$2" <<'P'
import collections, json, sys
all = json.load(open(sys.argv[1], encoding='utf8'))
used, lost = collections.defaultdict(lambda: collections.defaultdict(list)), []
for id, needs in all['extensions'].items():
    for need in needs:
        used[need['of'], need['kind']][need['name']].append(id)
        if need.get('ok') is False or need.get('why'):
            lost.append(f"{id}: {need['name']} {need.get('why', 'is not there')} ({need['at'][0]})" + (', asked for before' if need.get('guarded') else ''))
print(f"{len(all['extensions'])} extensions on panel {all['panel']}, PHP {all['php']}")
says = {'sdk': 'Offered to extensions by the panel, stays until a new main version', 'panel': 'The inside of the panel, may change with any version', 'laravel': 'What the panel is built with', 'wings': 'Wings'}
for of, words in says.items():
    print(words)
    for (whose, kind), names in sorted(used.items()):
        if whose == of:
            most = sorted(names.items(), key=lambda one: -len(one[1]))[:3]
            print(f"  {kind:9} {len(names):5}   most: " + ', '.join(f"{name} ({len(ids)})" for name, ids in most))
print('Not there even now, or read wrong:', *lost, sep='\n  ')
P
