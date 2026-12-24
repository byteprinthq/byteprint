# Runs inside a clean system. Started by systems.sh.
export BYP_BASE=http://127.0.0.1:9009
. /etc/os-release; echo "== $PRETTY_NAME, panel $PANEL, as $MODE"
bad=0
ok() { if [ "$1" = 0 ]; then echo "ok   $2"; else echo "FAIL $2"; [ ! -s /tmp/out ] || tail -n 12 /tmp/out | sed 's/^/     /'; bad=1; fi; }
quiet() { "$@" >/tmp/log 2>&1 || { tail -n 20 /tmp/log; echo "FAIL preparing: $*"; exit 1; }; }
add() {
    if command -v apt-get >/dev/null; then quiet env DEBIAN_FRONTEND=noninteractive apt-get install -y --no-install-recommends "$@"
    elif command -v dnf >/dev/null; then quiet dnf install -y --allowerasing "$@"
    else quiet apk add "$@"; fi
}
command -v apt-get >/dev/null && quiet apt-get update

# Who installs: root, or somebody with sudo.
run() { if [ "$MODE" = sudo ]; then su stranger -s /bin/sh -c "export BYP_BASE=$BYP_BASE; cd; $1"; else (cd /root && sh -c "$1"); fi; }
S=''
if [ "$MODE" = sudo ]; then
    add sudo; S='sudo '
    command -v useradd >/dev/null && useradd -m stranger || adduser -D stranger
    echo 'stranger ALL=(ALL) NOPASSWD: ALL' > /etc/sudoers.d/stranger
fi
line='curl -fsSL $BYP_BASE/install.sh | sh'
if [ "$PANEL" = none ]; then
    # Half of the small systems have only one of the two.
    if [ "$MODE" = root ] && ! command -v curl >/dev/null; then add wget; fi
    command -v curl >/dev/null || command -v wget >/dev/null || add curl
    command -v curl >/dev/null || line='wget -qO- $BYP_BASE/install.sh | sh'
else
    command -v curl >/dev/null || add curl
fi
echo "     $line"

if [ "$PANEL" = real ]; then
    # The panel as its own guide says: PHP of the system, a folder of the web server's user, artisan, a worker service.
    here=/srv/www/panel
    if command -v apt-get >/dev/null; then
        v=$(apt-cache search --names-only '^php8\.[0-9]*-cli$' | sed 's/-cli.*//' | sort -V | tail -1)
        add ca-certificates mariadb-client $v-cli $v-mysql $v-mbstring $v-bcmath $v-xml $v-curl $v-zip $v-gd $v-intl; web=www-data
    elif command -v dnf >/dev/null; then
        case $VERSION_ID in 9*) quiet dnf module enable -y php:8.3 ;; esac
        add procps-ng util-linux mariadb php-cli php-mysqlnd php-mbstring php-bcmath php-xml php-process php-gd php-intl php-pecl-zip; web=apache
        id apache >/dev/null 2>&1 || useradd -r apache
    fi
    mkdir -p /srv/www; mv /tmp/app $here; rm -f $here/.env; cd $here || exit 1
    cat > .env <<E
APP_URL=http://127.0.0.1:8080
APP_KEY=base64:$(head -c 32 /dev/urandom | base64)
APP_ENV=production
APP_ENVIRONMENT_ONLY=false
HASHIDS_SALT=freshfreshfreshfresh
DB_HOST=127.0.0.1
DB_DATABASE=panel
DB_USERNAME=root
DB_PASSWORD=fresh
CACHE_STORE=file
SESSION_DRIVER=file
QUEUE_CONNECTION=sync
E
    chown -R $web:$web $here
    as() { su $web -s /bin/sh -c "cd $here && $1"; }
    for _ in $(seq 60); do php -r 'new PDO("mysql:host=127.0.0.1;dbname=panel","root","fresh");' 2>/dev/null && break; sleep 2; done
    quiet as "php artisan migrate --seed --force"
    mkdir -p /etc/systemd/system
    printf '[Service]\nUser=%s\nExecStart=/usr/bin/php %s/artisan queue:work --queue=high,standard,low\n' $web $here > /etc/systemd/system/pteroq.service
    (as "PHP_CLI_SERVER_WORKERS=4 php -S 127.0.0.1:8080 -t public public/index.php" >/tmp/web.log 2>&1 &)
    sleep 3
    up() { [ "$(curl -s http://127.0.0.1:8080/ | wc -c)" -gt 500 ]; }
    up; ok $? "bench: the panel answers, PHP $(php -r 'echo PHP_VERSION;')"
fi
case $PANEL in docker:*)
    if command -v apt-get >/dev/null; then add docker.io; command -v docker >/dev/null || add docker-cli
    elif command -v apk >/dev/null; then
        # Under the name podman, to see that byp takes it when there is no docker. The real Podman is not tried here.
        add docker-cli; tool=podman; mv "$(command -v docker)" /usr/bin/podman
    else quiet dnf install -y podman-docker || true; fi
    export BYP_PANEL=$PANEL-panel-1
    up() { ${tool:-docker} exec "${PANEL#docker:}-panel-1" sh -c '[ "$(curl -s http://127.0.0.1/ | wc -c)" -gt 500 ]'; }
    [ "$MODE" = root ] || echo 'Defaults env_keep += "BYP_PANEL"' >> /etc/sudoers.d/stranger ;;
esac

if [ "$PANEL" = none ]; then
    run "${line%|*} > inst.sh; BYP_BASE=http://127.0.0.1:1 sh inst.sh" >/tmp/out 2>&1; code=$?
    [ $code != 0 ] && [ ! -e /usr/local/bin/byp ]; ok $? "no connection: it stops, nothing is installed"
    mount --bind /small /usr/local/bin 2>/dev/null || { mv /usr/local/bin /usr/local/bin.kept 2>/dev/null; ln -s /small /usr/local/bin; }
    run "$line" >/tmp/out 2>&1; code=$?
    [ $code != 0 ] && grep -q "disk full" /tmp/out && [ -z "$(ls -A /small)" ]; ok $? "full disk: it says so and leaves nothing behind"
    rm -f /usr/local/bin; mv /usr/local/bin.kept /usr/local/bin 2>/dev/null || mkdir -p /usr/local/bin
fi

run "$line" >/tmp/out 2>&1; code=$?
[ $code = 0 ] && run "byp version" >/dev/null; ok $? "the install line"
run "${S}byp version" >/tmp/out 2>&1; ok $? "${S}byp is found"
[ "$(stat -c %a /var/lib/byteprint)" = 700 ]; ok $? "its folder is private"

if [ "$PANEL" = none ]; then
    run "byp info" >/tmp/out 2>&1; code=$?
    [ $code = 1 ] && grep -qi "panel" /tmp/out && ! grep -qi "panic" /tmp/out; ok $? "without a panel it says how to go on"
    run "mkdir -p work && cd work && byp init first --template page && cd first && byp package" >/tmp/out 2>&1
    grep -q "Node" /tmp/out || run "ls work/first/*.byp" >/dev/null 2>&1; ok $? "a new extension is begun without a panel"
else
    [ "$PANEL" != real ] || { grep -q "/srv/www/panel" /tmp/out || run "${S}byp info" 2>&1 | grep -q 2.0; }; ok $? "the panel is found by itself"
    run "${S}byp doctor" >/tmp/out 2>&1; grep -q "2.0.0, healthy" /tmp/out; ok $? "doctor sees the page"
    run "${S}byp install announcements --yes" >/tmp/out 2>&1 && up; ok $? "an extension from the list"
    run "${S}byp install /tmp/ext/notes.byp" >/tmp/out 2>&1 && up; ok $? "one with a table"
    run "${S}byp install /tmp/ext/kills.byp" >/tmp/out 2>&1; [ $? = 1 ] && grep -q "as it was" /tmp/out && up; ok $? "one that kills the panel goes back"
    run "${S}byp remove notes --yes && ${S}byp undo --yes" >/tmp/out 2>&1 && run "${S}byp list" | grep -q -i notes; ok $? "remove and undo"
    gh() { run "${S}env BYP_GITHUB=$BYP_BASE/$1 byp $2"; }
    version() { run "${S}byp list" | grep -i good | grep -q "$1"; }
    gh gh1 "install https://github.com/demo/project --yes" >/tmp/out 2>&1 && version 1.0.0 && up; ok $? "from a GitHub link"
    gh gh2 "update --yes" >/tmp/out 2>&1 && version 1.1.0 && up; ok $? "update from there"
    run "${S}byp undo --yes" >/tmp/out 2>&1 && version 1.0.0 && up; ok $? "undo the update"
    run "${S}byp remove good --yes" >/tmp/out 2>&1 && ! version 1 && up; ok $? "remove"
    run "${S}byp backup" >/tmp/out 2>&1; ok $? "backup"
    if [ "$PANEL" = real ]; then
        [ -z "$(find /srv/www/panel/extensions /srv/www/panel/public/assets /srv/www/panel/storage ! -user $web)" ]; ok $? "every file belongs to the web server's user"
    fi
    run "${S}byp remove notes --yes; ${S}byp remove announcements --yes" >/tmp/out 2>&1; ok $? "removed again"
fi

run "${S}byp self-update" >/tmp/out 2>&1; code=$?
[ $code = 0 ] && grep -q "is the newest" /tmp/out; ok $? "self-update: nothing newer"
printf x >> /usr/local/bin/byp
run "${S}byp self-update" >/tmp/out 2>&1 && run "${S}byp self-update" | grep -q "is the newest"; ok $? "self-update: another build takes its place"
run "$line" >/tmp/out 2>&1; ok $? "the install line a second time"
run "$line -s -- --remove" >/tmp/out 2>&1; code=$?
[ $code = 0 ] && ! run "command -v byp" >/dev/null 2>&1 && [ ! -e /usr/bin/byp ] && [ ! -L /usr/bin/byp ] && [ -d /var/lib/byteprint ]; ok $? "taken out, restore points stay"
[ "$PANEL" = none ] || { up; ok $? "the panel is up"; }
run "$line" >/tmp/out 2>&1 && run "byp version" >/dev/null 2>&1; ok $? "installed again"
run "$line -s -- --remove" >/dev/null 2>&1
[ "$PANEL" = none ] || { up; ok $? "taken out for good, the panel is up"; }
exit $bad
