#!/usr/bin/env bash
# The way of a stranger: a fresh machine with a panel, the install line from the page of the project, and every published extension by its name.
# Nothing comes from this repository except the panel to try it on. Only for a throw-away machine (GitHub's).
set -u
[ "${CI:-}" ] || { echo "Only for a throw-away machine: set CI=1 when it is one."; exit 2; }
cd "$(dirname "$0")"; export BENCH=byteprint-outside PORT=58200
bad=0; ok() { if [ "$1" = 0 ]; then echo "ok   $2"; else echo "FAIL $2"; tail -25 /tmp/out; bad=1; fi; }
say() { "$@" >/tmp/out 2>&1; }
up() { [ "$(curl -s http://127.0.0.1:$PORT/ | wc -c)" -gt 500 ]; }
has() { sudo byp list --json 2>/dev/null | grep -q "\"$1\""; }
line() { curl -fsSL https://github.com/byteprinthq/byteprint/releases/latest/download/install.sh | sh -s -- "$@"; }
echo "$(. /etc/os-release; echo "$PRETTY_NAME"), $(uname -m)"
docker compose up -d --wait --quiet-pull && docker compose exec -T panel php artisan migrate --seed --force >/tmp/out 2>&1 || { tail -20 /tmp/out; exit 1; }
for _ in $(seq 60); do up && break; sleep 1; done; up; ok $? "a new panel answers"

begun=$(date +%s); say line; ok $? "the public install line, everything, $(($(date +%s) - begun)) s"
has byteprint && has roost && has players && has backups-plus && up; ok $? "it brought the page, the theme and the extensions"
say sudo byp undo --yes && ! has roost && ! has players && up; ok $? "one byp undo takes all of it back"
say line --only-tool && has byteprint && ! has roost; ok $? "only the tool"
say byp version; ok $? "byp is there: $(cat /tmp/out)"
say sudo byp install https://github.com/byteprinthq/trash --yes && has trash && up; code=$?
# GitHub's machines share their addresses, and GitHub counts questions by address. That is no fault of ours; by its name it has to work then.
if [ $code != 0 ] && grep -q "asked too often" /tmp/out; then echo "note GitHub did not answer this address any more"; say sudo byp install trash --yes && has trash && up; code=$?; fi
ok $code "Trash by the address of its page"
say sudo byp remove trash --yes && ! has trash; ok $? "and away again"
say sudo byp kit starter --yes && has alerts && up; ok $? "the kit Starter"
names=$(curl -fsSL https://raw.githubusercontent.com/byteprinthq/list/main/list.json | python3 -c 'import json, sys; print(*sorted(e["id"] for e in json.load(sys.stdin)["extensions"]))')
[ "$names" ]; ok $? "the list has $(echo "$names" | wc -w) names"
for n in $names; do has "$n" || { say sudo byp install "$n" --yes && has "$n" && up; ok $? "$n"; }; done
say sudo byp doctor; ok $? "byp doctor, with all of them on"
say sudo byp update --yes && up; ok $? "nothing newer, and the panel still answers"
# What others need goes last: byp refuses it until they are gone. So go round until a round removes nothing more.
left=$names
while [ "$left" ]; do
    stay=; for n in $left; do if say sudo byp remove "$n" --yes && ! has "$n"; then ok 0 "$n away"; else stay="$stay $n"; fi; done
    [ "$(echo $stay)" = "$(echo $left)" ] && { say sudo byp remove ${stay%% *} --yes; ok 1 "still there:$stay"; break; }
    left=$stay
done
up; ok $? "the panel answers without them"
say line --remove && [ ! -e /usr/local/bin/byp ] && up; ok $? "byp is gone, the panel stays"
exit $bad
