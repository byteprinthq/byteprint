# Runs inside the container with Podman. Started by podman.sh.
bad=0
ok() { if [ "$1" = 0 ]; then echo "ok   $2"; else echo "FAIL $2"; tail -n 12 /tmp/out | sed 's/^/     /'; bad=1; fi; }
podman --version
command -v docker >/dev/null; [ $? != 0 ]; ok $? "bench: there is no docker here"
run() { podman run -d --cgroups=disabled --network host "$@" >/tmp/out 2>&1; }
run --name shop-db -e MARIADB_ROOT_PASSWORD=bench -e MARIADB_DATABASE=panel mariadb:11.4; ok $? "bench: database"
for _ in $(seq 60); do podman exec shop-db healthcheck.sh --connect --innodb_initialized >/dev/null 2>&1 && break; sleep 2; done
run --name shop-front -v var:/app/var -v ext:/app/extensions -v assets:/app/public/assets/extensions -v uploads:/app/storage/app -v logs:/app/storage/logs \
    -e APP_URL=http://localhost -e APP_ENV=production -e APP_ENVIRONMENT_ONLY=true -e APP_SERVICE_AUTHOR=bench@example.test \
    -e DB_HOST=127.0.0.1 -e DB_PORT=3306 -e DB_DATABASE=panel -e DB_USERNAME=root -e DB_PASSWORD=bench \
    -e CACHE_STORE=file -e SESSION_DRIVER=file -e QUEUE_CONNECTION=sync "$IMAGE"; ok $? "bench: panel"
up() { [ "$(podman exec shop-front curl -s http://127.0.0.1/ | wc -c)" -gt 500 ]; }
for _ in $(seq 60); do up && break; sleep 3; done
podman exec shop-front php artisan migrate --seed --force >/tmp/out 2>&1; up; ok $? "bench: it answers"
cp /srv/release/byp-linux-x86_64 /usr/local/bin/byp; chmod 755 /usr/local/bin/byp
step() { local words=$1; shift; "$@" >/tmp/out 2>&1 && up; ok $? "$words"; }
step "the panel is found by itself" byp info
step "doctor" byp doctor
step "install one with a table" byp install /tmp/ext/notes.byp --yes
step "install" byp install /tmp/ext/good.byp --yes
step "update" byp install /tmp/ext/good-1.1.0.byp --yes
byp install /tmp/ext/kills.byp --yes >/tmp/out 2>&1; [ $? = 1 ] && grep -q "as it was" /tmp/out && up; ok $? "one that kills the panel goes back"
step "undo the update" byp undo good --yes
step "backup" byp backup
step "remove" byp remove good --yes
step "remove the other" byp remove notes --yes
[ -z "$(podman exec shop-front sh -c 'ls /app/extensions; ls -d /app/extensions/.previous-* 2>/dev/null')" ]; ok $? "nothing left"
exit $bad
