#!/usr/bin/env bash
# byp on another version of the panel. Makes a panel of its own, tries byp on it and takes it down again.
# Usage: bash bench/versions.sh <byp> <image tag, such as v2.0.0-beta.4> [port]
set -uo pipefail
cd "$(dirname "$0")"
byp=$1 tag=$2
export BENCH="byp-panel-$(echo "$tag" | tr -c 'a-z0-9\n' '-')" PORT=${3:-58270} TAG=$tag MSYS_NO_PATHCONV=1
box=$BENCH-panel-1 bad=0
out=$(mktemp) || exit 1
export BYP_HOME; BYP_HOME=$(mktemp -d) || exit 1; [ -z "${WINDIR:-}" ] || BYP_HOME=$(cygpath -m "$BYP_HOME")
ok() { if [ "$1" = 0 ]; then echo "ok   $2"; else echo "FAIL $2"; sed 's/^/     /' "$out" | tail -n 15; bad=1; fi; }
trap 'docker compose down -v >/dev/null 2>&1; rm -rf "$out" "$BYP_HOME"' EXIT
docker compose up -d >"$out" 2>&1 || { cat "$out"; exit 1; }
for _ in $(seq 60); do docker compose exec -T panel php artisan migrate --seed --force >"$out" 2>&1 && break; sleep 3; done
tail -n 1 "$out"
echo "== panel $tag"
run() { "$byp" "$@" --panel "docker:$box" >"$out" 2>&1; }
up() { [ "$(curl -s "http://127.0.0.1:$PORT/" | wc -c)" -gt 500 ]; }
sleep 3; up; ok $? "bench: it answers"
docker cp extensions/good.byp "$box:/tmp/good.byp" >/dev/null; docker exec "$box" chmod 644 /tmp/good.byp
run info; code=$?
if [ $code != 0 ]; then
    cat "$out"
    docker exec "$box" sh -c 'ls -lR /app/config /app/app /app/public /app/storage/app 2>/dev/null | md5sum' >"$out.1"
    for words in "install extensions/good.byp" "theme classic" "doctor" "undo" "backup $BYP_HOME" "off --all"; do
        run $words; [ $? = 1 ] && grep -q "$(docker exec "$box" sed -n "s/^ *'version' => '\(.*\)'.*/\1/p" /app/config/app.php | head -1)" "$out"; ok $? "refused in words: byp $words"
    done
    docker exec "$box" sh -c 'ls -lR /app/config /app/app /app/public /app/storage/app 2>/dev/null | md5sum' | cmp -s - "$out.1"; ok $? "nothing was changed"
    rm -f "$out.1"; up; ok $? "it still answers"
    exit $bad
fi
run install extensions/good.byp && up; ok $? "install"
run install extensions/notes.byp && up; ok $? "install one with a table"
run list; grep -q -i notes "$out"; ok $? "list"
run install extensions/kills.byp; [ $? = 1 ] && up; ok $? "one that kills the panel goes back"
run install extensions/notes-1.1.0.byp && up; ok $? "update"
run undo --yes && up; ok $? "undo"
run off notes; ok $? "off"
run on notes; ok $? "on"
run doctor; ok $? "doctor"
run theme; ok $? "themes"
run backup "$BYP_HOME"; ok $? "backup"
run remove notes --yes && run remove good --yes && up; ok $? "remove"
run admin --yes && up; ok $? "the section in the admin area"
run remove byteprint --yes && up; ok $? "and out again"
if [ "$tag" = v2.0.0 ]; then
    # What a later panel could look like: a higher number, then a command that answers in another way.
    change() { docker exec "$box" sh -c "cd /app && $1 && php artisan optimize:clear" >/dev/null 2>&1; }
    change "sed -i \"s/'version' => '[^']*'/'version' => '2.1.0'/\" config/app.php"
    run doctor; grep -q "tried with panel 2.0" "$out"; ok $? "a newer panel: doctor says it was not tried"
    run install extensions/good-1.1.0.byp && run remove good --yes && up; ok $? "a newer panel with the same commands works"
    change "sed -i \"s/'ID', 'Name'/'Key', 'Title'/\" app/Console/Commands/Extensions/ListCommand.php"
    run install extensions/good.byp; [ $? = 1 ] && grep -q "does not understand" "$out" && docker exec "$box" sh -c '! ls /app/extensions | grep -q good'; ok $? "the first one on a panel with another table is taken out again"
    docker exec -u nginx "$box" sh -c 'cd /tmp && rm -rf g && mkdir g && cd g && unzip -q /tmp/good.byp && cd /app && php artisan p:extension:install /tmp/g' >/dev/null 2>&1
    run install extensions/notes.byp; [ $? = 1 ] && grep -q "does not understand" "$out"; ok $? "another table: refused in words"
    change "sed -i 's/p:extension:list/p:extension:show/' app/Console/Commands/Extensions/ListCommand.php"
    run install extensions/notes.byp; [ $? = 1 ] && grep -q "does not understand" "$out"; ok $? "a missing command: refused in words"
    docker exec "$box" sh -c '! ls /app/extensions | grep -q notes'; ok $? "nothing was installed"; up; ok $? "it still answers"
fi
exit $bad
