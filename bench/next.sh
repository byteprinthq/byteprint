#!/usr/bin/env bash
# What comes next: the branch the next panel is made on, and the newest Wings, before any of it is a release.
#   bench/next.sh read <folder> [branch]     minutes: what the published extensions use, compared with that source. The answer is <folder>/gone.txt, one line each
#   bench/next.sh build <folder>             builds a panel of it for bench/outside.sh and prints its name, such as v2.0.99
#   bench/next.sh say <folder> <address>     keeps one issue, "The next panel", in step with <folder>/gone.txt and <folder>/result.txt:
#                                            opened when something breaks, a word more only for what is new, closed when all is well
# Needs Docker, git and python3, and for say also gh. Everything it makes is called $BENCH.
set -euo pipefail
cd "$(dirname "$0")"
do=$1; mkdir -p "$2"; to=$(cd "$2" && pwd); export BENCH=${BENCH:-byteprint-next} PORT=${PORT:-58290}
panel=$BENCH-panel-1; inside() { docker exec -i "$panel" "$@"; }
if [ "$do" = build ]; then
    # The source calls itself "canary", which no extension can compare. 2.0-develop leads to 2.0.99, later than all its releases.
    version=$(git -C "$to/panel" branch --show-current | sed -nE 's/^([0-9]+\.[0-9]+)-develop$/\1.99/p'); version=${version:-2.99.0}
    sed -i "s/'version' => '[^']*'/'version' => '$version'/" "$to/panel/config/app.php"
    docker build -q -t "ghcr.io/pterodactyl/panel:v$version" "$to/panel" >&2
    echo "v$version"
    exit
fi
if [ "$do" = say ]; then
    touch "$to/gone.txt" "$to/result.txt"
    { cat "$to/gone.txt"; grep '^FAIL' "$to/result.txt" || true; } | tr -d '`' | head -c 30000 >"$to/now.txt"
    issue=$(gh issue list -R "$GITHUB_REPOSITORY" --state all --search '"The next panel" in:title author:app/github-actions' --limit 50 --json number,title,state,body --jq '[.[] | select(.title == "The next panel")][0] // empty')
    n=$(jq -r '.number // empty' <<<"$issue"); open=$([ "$(jq -r '.state // empty' <<<"$issue")" = OPEN ] && echo 1 || true)
    if [ ! -s "$to/now.txt" ]; then
        [ -z "$open" ] || gh issue close "$n" -R "$GITHUB_REPOSITORY" -c "All is well again: $3"
        exit
    fi
    [ -z "$open" ] || jq -r .body <<<"$issue" | tr -d '\r' | sed -n '/^```$/,/^```$/p' | sed '/^```$/d' >"$to/before.txt"
    touch "$to/before.txt"
    { echo 'What the published extensions use and the panel being made, or the newest Wings, no longer has. Nothing of this is released yet, so there is time to repair it.'
      echo; echo '```'; cat "$to/now.txt"; echo '```'; echo; echo "[The whole run]($3)"; } >"$to/body.md"
    if [ -z "$n" ]; then gh issue create -R "$GITHUB_REPOSITORY" --title 'The next panel' --body-file "$to/body.md"; exit; fi
    cmp -s "$to/before.txt" "$to/now.txt" && exit
    gh issue edit "$n" -R "$GITHUB_REPOSITORY" --body-file "$to/body.md"
    [ "$open" ] || gh issue reopen "$n" -R "$GITHUB_REPOSITORY"
    if grep -vxFf "$to/before.txt" "$to/now.txt" >"$to/new.txt"; then { echo New:; echo '```'; cat "$to/new.txt"; echo '```'; } | gh issue comment "$n" -R "$GITHUB_REPOSITORY" --body-file -; fi
    exit
fi
branch=${3:-$(git ls-remote --symref https://github.com/pterodactyl/panel HEAD | sed -n 's|^ref: refs/heads/\([^\t]*\).*|\1|p')}
tried=$(python3 -c 'import json; print(json.load(open("../kit/panel.json", encoding="utf8"))["panel"])')
rm -rf "$to/panel" "$to/wings" "$to/wings-old" "$to/ext" "$to/gone.txt"
git clone -q --depth 1 -b "$branch" https://github.com/pterodactyl/panel "$to/panel"
git clone -q --depth 1 https://github.com/pterodactyl/wings "$to/wings"
old=$(git ls-remote --tags --refs https://github.com/pterodactyl/wings | sed 's|.*/||' | grep -E '^v[0-9.]+$' | sort -V | tail -1)
git clone -q --depth 1 -b "$old" -c advice.detachedHead=false https://github.com/pterodactyl/wings "$to/wings-old"
echo "Panel $branch $(git -C "$to/panel" rev-parse --short HEAD), Wings $(git -C "$to/wings" rev-parse --short HEAD), compared with $tried and $old"
python3 - "$to/ext" <<'P'
import io, json, os, sys, urllib.request, zipfile
def get(url): return urllib.request.urlopen(urllib.request.Request(url, headers={'User-Agent': 'byteprint-bench'}), timeout=60).read()
address = 'https://raw.githubusercontent.com/byteprinthq/list/main/list.json'
for one in json.loads(get(address))['extensions']:
    folder = os.path.join(sys.argv[1], one['id'])
    zipfile.ZipFile(io.BytesIO(get(urllib.request.urljoin(address, one['file'])))).extractall(folder)
P
echo "$(ls "$to/ext" | wc -l) published extensions"
TAG=v$tried docker compose up -d --wait --quiet-pull 2>/dev/null
inside php artisan migrate --seed --force >/dev/null
./needs.sh "$to/ext" "$to/needs.json" | head -1
# The new source beside the old panel: its own packages, and a database of its own with its own tables.
docker compose exec -T database mariadb -uroot -pbench -e "drop database if exists next; create database next; grant all on next.* to pterodactyl"
inside rm -rf /next; docker cp -q "$to/panel" "$panel:/next"; for d in wings wings-old; do inside rm -rf "/tmp/$d"; docker cp -q "$to/$d" "$panel:/tmp/$d"; done
# What the bridge repairs is no news.
inside mkdir -p /next/extensions/byteprint/src; docker cp -q ../admin/src/Bridge.php "$panel:/next/extensions/byteprint/src/Bridge.php"
inside sh -c 'cat >/tmp/facts.json' <../kit/panel.json; inside sh -c 'cat >/tmp/needs.json' <"$to/needs.json"
fresh() { docker exec -i -w /next -e DB_DATABASE=next -e CACHE_STORE=array -e SESSION_DRIVER=array -e QUEUE_CONNECTION=sync -e COMPOSER_ALLOW_SUPERUSER=1 "$panel" "$@"; }
if ! { fresh sh -c '[ ! -f /app/.env ] || cp -L /app/.env .env; mkdir -p bootstrap/cache storage/framework/cache/data storage/framework/sessions storage/framework/views storage/logs extensions; for t in 1 2 3; do composer install --no-dev --no-interaction --no-progress -q --ignore-platform-reqs && exit; sleep 20; done; exit 1' &&
    fresh php artisan migrate --force && fresh php /tmp/needs.php check /tmp/facts.json /tmp/needs.json; } >"$to/check.txt" 2>&1; then
    tail -20 "$to/check.txt"; echo "The source of the panel does not start here, so nothing can be said about it." | tee "$to/gone.txt"
    docker compose down -v >/dev/null 2>&1; exit
fi
inside php /tmp/needs.php wings /tmp/wings-old /tmp/wings /tmp/needs.json >"$to/wings.txt"
python3 - "$to" <<'P'
import collections, json, sys
gone = collections.defaultdict(list)
for name in ('check.txt', 'wings.txt'):
    for one in json.loads(open(f'{sys.argv[1]}/{name}', encoding='utf8').read().strip().splitlines()[-1])['gone']:
        gone[f"{one['kind']} {one['name']} {one['why']}"].append(f"{one['id']} {one['at']}".strip())
lines = [f"{what}: {', '.join(who[:6])}{f' and {len(who) - 6} more' if len(who) > 6 else ''}" for what, who in sorted(gone.items())]
open(f'{sys.argv[1]}/gone.txt', 'w', encoding='utf8').write(''.join(line + '\n' for line in lines))
print(*lines or ['Everything the extensions use is still there.'], sep='\n')
P
docker compose down -v >/dev/null 2>&1
