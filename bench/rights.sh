#!/bin/sh
# byp as root on a machine: code of the panel, of an extension or of somebody's project must not get root's rights.
# Works on invented folders inside a test panel's Linux. Usage: sh bench/rights.sh <byp for linux> [project]
set -eu
byp=$1
box=${2:-byteprint-bench}-panel-1
export MSYS_NO_PATHCONV=1
docker cp "$byp" "$box:/tmp/byp-rights" >/dev/null
docker exec -i -u 0 "$box" sh <<'X'
command -v expect >/dev/null || apk add -q expect
export BYP_HOME=/tmp/rights/home
byp=/tmp/byp-rights
bad=0
ok() { if [ "$1" = 0 ]; then echo "ok   $2"; else echo "FAIL $2"; bad=1; fi; }
rm -rf /tmp/rights; mkdir -p /tmp/rights/panel /tmp/rights/victim/cache /tmp/rights/bin; cd /tmp/rights
mkdir -p panel/config panel/extensions panel/public/assets/extensions panel/storage panel/bootstrap/cache
echo "<?php return ['version' => '2.0.0'];" > panel/config/app.php; echo '<?php' > panel/config/extensions.php
# Stands in for the panel and tells who runs it, and whether it can reach the terminal.
cat > panel/artisan <<'P'
<?php file_put_contents('/tmp/rights/panel/storage/who', posix_getuid().' '.(@fopen('/dev/tty', 'w') ? 'tty' : 'none')."\n", FILE_APPEND);
P
chown -R nginx:nginx panel
expect -c 'spawn /tmp/byp-rights list --panel /tmp/rights/panel; expect eof' >/dev/null 2>&1
[ "$(sort -u panel/storage/who)" = "$(id -u nginx) none" ]; ok $? "the panel's code runs as its own user, away from the terminal"

mv panel/storage panel/kept; touch panel/kept/root; mkdir panel/storage; rm -f kept/who
$byp list --panel /tmp/rights/panel > out 2>&1; code=$?
[ $code != 0 ] && grep -q "belongs to root" out && [ ! -e panel/storage/who ]; ok $? "a storage folder of root is refused"
rmdir panel/storage; mkdir other; ln -s /tmp/rights/other panel/storage; chown -h nginx panel/storage; chown guest other
$byp list --panel /tmp/rights/panel > out 2>&1; code=$?
[ $code != 0 ] && [ ! -e other/who ]; ok $? "a storage link to somebody else's folder is refused"
rm panel/storage; mv panel/kept panel/storage

chown root panel/storage/root; $byp doctor --fix --panel /tmp/rights/panel > out 2>&1
[ "$(stat -c %U panel/storage/root)" = nginx ]; ok $? "doctor --fix gives files back"
rm -rf panel/bootstrap; ln -s /tmp/rights/victim panel/bootstrap; touch panel/extensions/root
$byp doctor --fix --panel /tmp/rights/panel > out 2>&1; code=$?
[ $code != 0 ] && [ "$(stat -c %U victim/cache)" = root ]; ok $? "doctor --fix does not follow a link out of the panel"

printf '#!/bin/sh\n[ "$1" = --version ] && echo v22.12.0 && exit; echo "$(id -u) $HOME" >> /tmp/rights/built/node\n' > bin/node
printf '#!/bin/sh\necho "$(id -u) $HOME" >> /tmp/rights/built/npm; mkdir -p node_modules\n' > bin/npm
chmod 755 bin/*; mkdir built project; chown nginx built
(cd project && $byp init thing --template components >/dev/null 2>&1); chown -R nginx project
(cd project/thing && PATH=/tmp/rights/bin:$PATH $byp validate > /tmp/rights/out 2>&1)
[ "$(cut -d' ' -f1 built/node built/npm | sort -u)" = "$(id -u nginx)" ]; ok $? "a project is built as its owner"
[ -z "$(find project ! -user nginx)" ]; ok $? "and leaves nothing of root behind"
rm -rf /tmp/rights /tmp/byp-rights
exit $bad
X
