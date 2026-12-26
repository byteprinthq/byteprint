# Runs inside the test panel. Started by linux.sh.
export BYP_BASE=http://127.0.0.1:9009
bad=0
ok() { if [ "$1" = 0 ]; then echo "ok   $2"; else echo "FAIL $2"; bad=1; fi; }
has() { byp list --json | grep -q "\"$1\""; }
up() { [ "$(curl -s http://127.0.0.1/ | wc -c)" -gt 500 ]; }
line() { curl -fsSL $BYP_BASE/install.sh | sh -s -- "$@"; }

php -S 127.0.0.1:9009 -t /tmp/release >/dev/null 2>&1 &
server=$!
trap 'kill $server' EXIT
sleep 1
cd /tmp
# A panel on a machine has its address in .env; this one has it in the container's settings.
grep -q '^APP_URL=' /app/.env 2>/dev/null || printf '\nAPP_URL=http://127.0.0.1/\n' >> /app/.env

cp /tmp/release/SHA256SUMS /tmp/sums; sed -i 's/^./0/;s/^0\(.\)/f\1/' /tmp/release/SHA256SUMS; sed -i 's/^..../ffff/' /tmp/release/SHA256SUMS
line >/tmp/out 2>&1; code=$?
[ $code != 0 ] && [ ! -e /usr/local/bin/byp ] && grep -q "not the published file" /tmp/out; ok $? "a changed download is refused"
cp /tmp/sums /tmp/release/SHA256SUMS

for i in needs-good $(cd /app/extensions && ls | grep -v README); do
    PTERODACTYL_EXTENSIONS_ENABLED=false su nginx -s /bin/sh -c "cd /app && php artisan p:extension:disable $i; php artisan p:extension:remove $i -n" >/dev/null 2>&1
done

line --kit starter; ok $? "one line installs byp and a kit"
has byteprint; ok $? "Byteprint has its section in the admin area"
has announcements && up; ok $? "the kit runs on a panel without Docker"
byp doctor | tee /tmp/doctor && grep -q "2.0.0, healthy" /tmp/doctor; ok $? "doctor is happy and sees the page"
[ "$(find /app/extensions /app/public/assets/extensions ! -user nginx | wc -l)" = 0 ]; ok $? "every file belongs to the panel"
byp undo --yes && ! has announcements && up; ok $? "one undo takes it back"
byp undo announcements >/dev/null 2>&1; [ $? = 1 ]; ok $? "nothing more to undo"

cat > /tmp/menu.exp <<'X'
# The install line puts the page Byteprint in before the menu comes. On a busy machine that takes a while.
set timeout 120
fconfigure stdout -buffering none
proc want {text} {
    expect {
        -exact $text {}
        timeout { puts "\nMISSING: $text"; exit 1 }
        eof { puts "\nENDED BEFORE: $text"; exit 1 }
    }
}
set stty_init "rows 40 columns 100"
spawn sh -c "curl -fsSL $env(BYP_BASE)/install.sh | sh -s -- --only-tool"
want "What would you like to do?"
after 800
send "\033\[B\r"
want "Announcements"
after 800
send "\r"
want "is ready."
want "Press any key"
after 800
send " "
want "What would you like to do?"
after 800
send "\033\[A\r"
want "Announcements"
after 800
send "\r"
want "Turn off"
after 800
send "\r"
want "Its data is still here"
after 800
send "\033"
want "What would you like to do?"
after 800
send "q"
expect eof
lassign [wait] pid spawn os code
exit $code
X
expect /tmp/menu.exp > /tmp/menu.log 2>&1; code=$?
[ $code = 0 ] || tail -c 1500 /tmp/menu.log
ok $code "the menu installs and turns off with the arrow keys"
byp list --json | grep -q '"on":false'; ok $? "it really is off"
byp remove announcements >/dev/null; ok $? "remove"

line --remove; [ ! -e /usr/local/bin/byp ] && [ ! -e /app/extensions/byteprint ] && [ -d /var/lib/byteprint ] && up; ok $? "byp can be taken out"
exit $bad
