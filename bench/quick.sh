#!/usr/bin/env bash
# Tries to break what makes the panel quick (admin/early.php, src/Quick.php, src/Kept.php).
# Usage: bench/quick.sh <container of a panel of your own, with byteprint on> <host name of it>. It changes that panel: never a real one.
set -u
C=$1; H=$2; X=/app/extensions; K=bootstrap/cache; bad=0
in_() { docker exec -u nginx "$C" sh -c "$1"; }
page() { in_ "curl -s -o /dev/null -w '%{http_code}' -H 'Host: $H' http://127.0.0.1/auth/login"; }
ok() { if [ "$2" = "$3" ]; then echo "ok    $1"; else echo "WRONG $1: expected $3, got $2"; bad=1; fi; }
line() { in_ "grep -c 'byteprint: early' $K/packages.php"; }
settle() { page >/dev/null; sleep "${1:-3}"; page >/dev/null; }

settle; ok "line is there" "$(line)" 1; ok "page opens" "$(page)" 200
cat > /tmp/quick-same.php <<'P'
<?php chdir('/app'); require 'vendor/autoload.php'; $a = require 'bootstrap/app.php'; $a->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap();
$kept = $a->make(Pterodactyl\Services\Extensions\ExtensionManifestValidator::class); $own = new Pterodactyl\Services\Extensions\ExtensionManifestValidator; $n = 0; $wrong = [];
foreach (glob('/app/extensions/*/extension.json') as $f) { $d = dirname($f); $n++; if (serialize($kept->fromDirectory($d)) !== serialize($own->fromDirectory($d))) $wrong[] = basename($d); }
echo $n > 0 && get_class($kept) === 'Byteprint\Admin\Kept' ? 'same '.count($wrong).' wrong' : 'not used '.get_class($kept);
P
docker cp /tmp/quick-same.php "$C":/tmp/quick-same.php >/dev/null
ok "remembered equals the panel's own, for every extension" "$(in_ 'php /tmp/quick-same.php')" "same 0 wrong"

ver() { in_ "php artisan p:extension:list 2>/dev/null | grep -m1 -w motd | grep -oE '[0-9]+\.[0-9]+\.[0-9]+' | head -1"; }
was=$(ver); in_ "cp -p $X/motd/extension.json /tmp/motd.json; sed -i 's/\"version\": *\"[^\"]*\"/\"version\": \"9.8.7\"/' $X/motd/extension.json"
ok "a changed description is seen at once" "$(ver)" 9.8.7
in_ "echo '{ broken' > $X/motd/extension.json"; ok "a broken description does not stop the panel" "$(page)" 200
ok "and is refused, not remembered" "$(in_ "php artisan p:extension:list 2>&1 | grep -c -i 'not valid JSON'" | sed 's/[1-9][0-9]*/yes/')" yes
in_ "cat /tmp/motd.json > $X/motd/extension.json"; ok "repaired again" "$(ver)" "$was"

in_ "echo '<?php return [[;' > $K/byteprint-extensions.php"; sleep 3; ok "remembered file broken: page opens" "$(page)" 200
ok "and it was made new" "$(in_ "php -l $K/byteprint-extensions.php | grep -c '^No syntax'")" 1
in_ "printf '<?php return [\"motd\"=>[\"x\",5],\"eggs\"=>7];' > $K/byteprint-extensions.php"; sleep 3; ok "remembered file nonsense: page opens" "$(page)" 200
in_ 'php artisan package:discover' >/dev/null 2>&1; ok "list of packages made new: line gone" "$(line)" 0; settle; ok "line comes back" "$(line)" 1; ok "page opens" "$(page)" 200
in_ "for i in 1 2 3 4 5 6 7 8; do rm -f $K/byteprint-extensions.php; curl -s -o /dev/null -w '%{http_code} ' -H 'Host: $H' http://127.0.0.1/auth/login & done; wait" > /tmp/quick-many; ok "eight at once, nothing remembered yet" "$(tr -s ' ' '\n' < /tmp/quick-many | grep -c 200)" 8
in_ "mv $X/byteprint/early.php /tmp/early.php"; sleep 3; ok "file gone, line left: page opens" "$(page)" 200; in_ "mv /tmp/early.php $X/byteprint/early.php"
docker exec "$C" sh -c "chmod 550 $K; chown root $K"; ok "folder cannot be written: page opens" "$(page)" 200; docker exec "$C" sh -c "chown nginx $K; chmod 770 $K"
in_ 'php artisan p:extension:disable byteprint --no-interaction' >/dev/null 2>&1; settle; ok "switched off: line gone" "$(line)" 0; ok "nothing left" "$(in_ "ls $K | grep -c byteprint")" 0; ok "page opens" "$(page)" 200
in_ 'php artisan p:extension:enable byteprint --no-interaction' >/dev/null 2>&1; settle; ok "switched on: line back" "$(line)" 1
ok "nothing of ours lies around" "$(in_ "ls -A $K | grep -c '^.byp'")" 0
ok "no error in the log" "$(in_ "grep -hE 'ERROR|CRITICAL' storage/logs/*$(date +%F)* 2>/dev/null | grep -ciE 'byteprint|Kept|Quick'")" 0
exit $bad
