#!/usr/bin/env bash
# What byp asks when somebody sits in front of it: remove, kit and the menu with half a database. Runs byp for Linux inside a test panel,
# in a terminal PHP makes. Usage: bash bench/asks.sh <byp for Linux> [project]   (panel: up.sh, without extensions)
set -euo pipefail
cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1
box=${2:-byteprint-bench}-panel-1
docker cp "$1" "$box:/tmp/byp-asks"
docker exec -i -u 0 -w /tmp "$box" sh -s <<'IN'
set -u; chmod 755 /tmp/byp-asks; rm -rf /tmp/asks; mkdir -p /tmp/asks; cd /tmp/asks
export BYP_HOME=/tmp/asks/home BYP_PANEL=/app; bad=0
ok() { if [ "$1" = 0 ]; then echo "ok   $2"; else echo "FAIL $2"; tail -n 25 out; bad=1; fi; }
has() { /tmp/byp-asks list --json 2>/dev/null | grep -q "\"$1\""; }
cat > pty.php <<'X'
<?php // Runs a command in a terminal. Each pair of arguments is a text to wait for and the keys to press then.
$say = array_slice($argv, 2);
$p = proc_open(['sh', '-c', 'stty rows 40 cols 120; exec '.$argv[1]], [['pty'], ['pty'], ['pty']], $f);
stream_set_blocking($f[1], false); $seen = ''; $end = time() + 120;
while (time() < $end) {
    $got = @fread($f[1], 8192); if (is_string($got) && $got !== '') { $seen .= $got; echo $got; }
    if ($say && str_contains($seen, $say[0])) { usleep(500000); fwrite($f[0], stripcslashes($say[1])); $seen = ''; $say = array_slice($say, 2); }
    if (!proc_get_status($p)['running'] && ($got === '' || $got === false)) break;
    usleep(20000);
}
if ($say) { echo "\nNOT ASKED: $say[0]\n"; exit(9); }
X
term() { php pty.php "$@" >out 2>&1; }
b=/tmp/byp-asks
$b install /tmp/ext/good.byp --yes >out 2>&1; ok $? "bench: installed"
term "$b remove good" 'Remove Good?' 'n\n' && grep -q "for good with it: .* settings\? and .* uploaded file" out && has good; ok $? "remove says what goes for good, and a no changes nothing"
term "$b remove good" 'Remove Good?' '\n' && has good; ok $? "without an answer it is a no"
term "$b remove good" 'Remove Good?' 'y\n' && ! has good; ok $? "a yes removes it"
$b install /tmp/ext/good.byp --yes >out 2>&1; term "$b remove good --yes" && ! grep -q "Remove Good" out && ! has good; ok $? "--yes asks nothing"
$b install /tmp/ext/good.byp --yes >out 2>&1; $b remove good >out 2>&1 </dev/null && ! has good; ok $? "without a terminal it goes on"

cp /tmp/ext/good.byp . ; echo "{\"format\":1,\"extensions\":[{\"id\":\"good\",\"version\":\"1.0.0\",\"file\":\"good.byp\",\"sha256\":\"$(sha256sum good.byp | cut -d' ' -f1)\"}],\"kits\":[{\"id\":\"one\",\"name\":\"One\",\"extensions\":[\"good\"]}]}" > list.json
term "$b kit one --directory /tmp/asks/list.json" 'Add 1 extension?' 'n\n' && ! has good; ok $? "a kit asks in a terminal"
$b kit one --directory /tmp/asks/list.json >out 2>&1 </dev/null && has good; ok $? "and installs without one, as install does"
term "$b remove good --yes"; term "$b kit one --directory /tmp/asks/list.json --json" && has good; ok $? "also where a script reads the answer and nobody can be asked"

# Half a database, as a byp that was cut off leaves it
$b remove good --yes >out 2>&1; n=$($b history --json | tr '{' '\n' | grep '"remove good"' | grep -o '"number":[0-9]*' | tail -n 1 | tr -dc 0-9)
m=$(ls home/*/memory.json); php -r '$m = json_decode(file_get_contents($argv[1])); $m->closed = true; $m->loading = ["point" => (int) $argv[2]]; file_put_contents($argv[1], json_encode($m));' "$m" "$n"
# The panel says the same, as a byp leaves it there
t=$(sed -n 's/.*"time": \([0-9]*\).*/\1/p' home/*/points/$(printf %06d "$n")/point.json)
note() { su nginx -s /bin/sh -c 'cat > /app/var/.byteprint-database.json' ; }
echo "{\"format\":1,\"loading\":{\"point\":$n},\"made\":$t,\"time\":$t,\"restore\":false,\"closes\":true,\"computer\":\"here\",\"home\":\"/x\",\"folder\":\"/x/y\"}" | note
su nginx -s /bin/sh -c 'cd /app && php artisan down' >/dev/null
term "$b" 'What would you like to do?' '\033[B\r' && grep -q "half there" out && grep -q "byp undo $n --with-database" out && ! grep -q "Extensions *Turn on" out && [ -e /app/storage/framework/down ]; ok $? "the menu says it and offers only the way out"
term "$b" 'What would you like to do?' '\r' 'Go back with the database?' 'y\n' 'Press any key' ' ' 'What would you like to do?' '\033'; code=$?
[ $code = 0 ] && has good && [ ! -e /app/storage/framework/down ]; ok $? "finished from the menu: all is back and the panel is open"
rm -f /app/storage/framework/down; $b remove good --yes >/dev/null 2>&1

# Half a database of another byp, whose copies are gone for good
left() { echo '{"format":1,"loading":{"point":7},"made":5,"time":5,"restore":false,"closes":true,"computer":"far","home":"/x","folder":"/x/y"}' | note; su nginx -s /bin/sh -c 'cd /app && php artisan down' >/dev/null; }
left
term "$b settle --yes" 'type: the database is whole' 'yes\n'; grep -q "Nothing was changed" out && [ -e /app/storage/framework/down ] && [ -e /app/var/.byteprint-database.json ]; ok $? "settle takes only the whole sentence"
term "$b settle" 'type: the database is whole' 'the database is whole\n' && [ ! -e /app/storage/framework/down ] && [ ! -e /app/var/.byteprint-database.json ]; ok $? "with it the note is gone and the panel is open"
left
term "$b" 'What would you like to do?' '\r' 'type: the database is whole' 'the database is whole\n' 'Press any key' ' ' 'What would you like to do?' '\033' && [ ! -e /app/storage/framework/down ]; ok $? "the same from the menu"

# Notes that cannot be read
m=$(ls home/*/memory.json); echo '{"cut' > "$m"
term "$b install /tmp/ext/good.byp" 'Go on without what is in it?' '\n'; grep -q "Nothing was changed" out && [ "$(cat "$m")" = '{"cut' ] && ! has good; ok $? "notes that cannot be read: no answer is a no"
term "$b install /tmp/ext/good.byp" 'Go on without what is in it?' 'y\n' && has good && grep -q '{"cut' "$m".unreadable-*; ok $? "with a yes it goes on, and the old file is kept"
rm -f /app/storage/framework/down /app/var/.byteprint-database.json; $b remove good --yes >/dev/null 2>&1; cd /tmp; rm -rf /tmp/asks /tmp/byp-asks
exit $bad
IN
