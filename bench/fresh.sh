#!/usr/bin/env bash
# What an owner does, on a machine that never saw byp: a panel in Docker, the install line with everything, one undo,
# then the tool alone and each single step, every way back, and out again.
# Made for a throw-away machine (GitHub's). Needs release/. Only there: it installs byp for the whole machine and removes it.
set -u
[ "${CI:-}" ] || { echo "Only for a throw-away machine: set CI=1 when it is one."; exit 2; }
cd "$(dirname "$0")"; export BENCH=${BENCH:-byteprint-fresh} PORT=${PORT:-58200} BYP_BASE=http://127.0.0.1:${FILES:-9009}
bad=0; ok() { if [ "$1" = 0 ]; then echo "ok   $2"; else echo "FAIL $2"; tail -25 /tmp/out; bad=1; fi; }
say() { "$@" >/tmp/out 2>&1; }
up() { [ "$(curl -s http://127.0.0.1:$PORT/ | wc -c)" -gt 500 ]; }
has() { sudo byp list --json 2>/dev/null | grep -q "\"$1\""; }
echo "$(. /etc/os-release; echo "$PRETTY_NAME"), $(uname -m)"
docker compose up -d --wait --quiet-pull && docker compose exec -T panel php artisan migrate --seed --force >/tmp/out 2>&1 || { tail -20 /tmp/out; exit 1; }
for _ in $(seq 60); do up && break; sleep 1; done; up; ok $? "a new panel answers"
# The files of this release, with a list that has the published extensions too: that is what the plain line brings to people.
rm -rf /tmp/release && cp -r ../release /tmp/release && curl -fsSL https://raw.githubusercontent.com/byteprinthq/list/main/list.json | python3 -c '
import json, sys
mine, all = json.load(open("/tmp/release/list.json")), json.load(sys.stdin)["extensions"]
have = {one["id"] for one in mine["extensions"]}
mine["extensions"] += [one for one in all if one["id"] not in have]
json.dump(mine, open("/tmp/release/list.json", "w"))
print(len(mine["extensions"]), "extensions in the list")' || exit 1
(cd /tmp/release && exec python3 -m http.server "${BYP_BASE##*:}" --bind 127.0.0.1 >/dev/null 2>&1) & sleep 1
# As people do it: as a normal user. The script asks sudo itself where it has to.
line() { curl -fsSL $BYP_BASE/install.sh | sh -s -- "$@"; }

begun=$(date +%s); say line; ok $? "the install line, $(($(date +%s) - begun)) s"
say byp version && [ -x /usr/local/bin/byp ]; there=$?; ok $there "byp is there: $(cat /tmp/out)"; [ $there = 0 ] || exit 1
has byteprint && has roost && has players && has announcements && up; ok $? "it brought the page, the theme and the extensions"
say sudo byp doctor; ok $? "byp doctor has nothing to say against it"
say sudo byp undo --yes && ! has byteprint && ! has roost && ! has players && ! has announcements && up; ok $? "one undo takes all of it back"
say line --only-tool && has byteprint && ! has roost && ! has players && ! has announcements && up; ok $? "the line with --only-tool brings its section and nothing else"
say sudo byp install announcements --yes && has announcements && up; ok $? "an extension by its name"
say sudo byp undo --yes && ! has announcements && up; ok $? "undo"
say sudo byp install ../release/announcements-*.byp --yes && has announcements && up; ok $? "an extension from its file"
say sudo byp off announcements --yes && up; ok $? "off"
say sudo byp on announcements --yes && up; ok $? "on"
say sudo byp remove announcements --yes && ! has announcements && up; ok $? "remove"
say sudo byp kit starter --yes && has announcements && up; ok $? "a kit"
mkdir -p /tmp/broken && cat > /tmp/broken/extension.json <<'X'
{"id":"broken","name":"Broken","version":"1.0.0","author":"Bench","description":"Stops the panel.","provider":"Broken\\Stops","autoload":{"Broken\\":"php/"},"requires":{"panel":"^2.0"}}
X
mkdir -p /tmp/broken/php && cat > /tmp/broken/php/Stops.php <<'X'
<?php
namespace Broken;
class Stops extends \Illuminate\Support\ServiceProvider { public function boot(): void { if (! $this->app->runningInConsole()) { throw new \RuntimeException('stops the panel'); } } }
X
(cd /tmp/broken && sudo byp package >/tmp/out 2>&1); say sudo byp install /tmp/broken/broken-1.0.0.byp --yes; code=$?
[ $code != 0 ] && ! has broken && up; ok $? "an extension that stops the panel is put back by itself"
say sudo byp backup && up; ok $? "a backup"
say sudo byp self-update; ok $? "self-update"
say line --remove && [ ! -e /usr/local/bin/byp ] && up; ok $? "the line takes byp out again, the panel stays"
exit $bad
