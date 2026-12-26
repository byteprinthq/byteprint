#!/usr/bin/env bash
# What all extensions together cost a panel. Fails above the limits below, so a release that makes every page heavier is seen. About a minute.
#   bench/weight.sh <container> <address> [name]          measures what is on now (the password comes from BENCH_PASSWORD)
#   bench/weight.sh <container> <address> [name] --five   then switches all but five off, measures again and switches them on again
# Only for a panel made for tests. Needs Docker, node and Chrome (CHROME=/path/to/chrome).
set -euo pipefail
export MSYS_NO_PATHCONV=1
here=$(cd "$(dirname "$0")" && (pwd -W 2>/dev/null || pwd)); box=$1 base=$2 name=admin five=''
for word in "${@:3}"; do case $word in --five) five=yes ;; *) name=$word ;; esac; done

# The most that all extensions together may cost: kilobytes over the wire, requests, megabytes, and milliseconds of work.
# Measured on 2026-12-24 with all 42 on, on a busy machine with six cores, and a good quarter added.
# The answer of PHP is mostly the panel itself: it reads and checks the extension.json of every installed extension for every answer.
HOME_KB=${HOME_KB:-1600} HOME_REQUESTS=${HOME_REQUESTS:-460} SERVER_KB=${SERVER_KB:-1800} SERVER_REQUESTS=${SERVER_REQUESTS:-480}
ANSWER_CPU_MS=${ANSWER_CPU_MS:-1700} PHP_MB=${PHP_MB:-56} MINUTE_CPU_MS=${MINUTE_CPU_MS:-8000} MINUTE_JOBS=${MINUTE_JOBS:-40}
# Nothing runs in the background for an extension that nobody set up. Only right on a panel where nobody did.
IDLE_JOBS=${IDLE_JOBS:-0}

php() { docker exec -i -u nginx -w /app "$box" php "$@"; }
measure() {
    php < "$here/weight.php"
    # What runs every minute, started once by hand, with everything it leaves behind in the background.
    docker exec -i -u nginx -w /app "$box" sh <<'X'
work() { ps -o args | grep 'artisan' | grep -vE 'queue:work|schedule:|grep' >/dev/null; }
now() { awk '{ print int($1 * 1000) }' /proc/uptime; }   # BusyBox knows no smaller part of a second
cpu() { awk '$1 == "usage_usec" { print int($2 / 1000) }' /sys/fs/cgroup/cpu.stat; }   # work done, however busy the machine is
before=$(cpu); began=$(now); passed() { echo $(($(now) - began)); }
php artisan schedule:run >/dev/null 2>&1
while work && [ "$(passed)" -lt 30000 ]; do sleep 0.1; done
echo "minute_ms $(passed)"; echo "minute_cpu_ms $(($(cpu) - before))"
echo "minute_jobs $(php artisan schedule:list --no-ansi | grep -c '^ *\* *\* *\* *\* *\*')"
# One answer of PHP: the work for it, and the time of the middle one of nine. The first one only warms up.
ask() { curl -s -o /dev/null -w '%{time_starttransfer}\n' http://127.0.0.1/auth/login; }
ask >/dev/null; before=$(cpu); all=$(for _ in 1 2 3 4 5 6 7 8 9; do ask; done); echo "answer_cpu_ms $((($(cpu) - before) / 9))"
echo "$all" | sort -n | awk 'NR == 5 { print "answer_ms", int($1 * 1000) }'
X
    php < "$here/weight-idle.php"
    BENCH_NAME=$name node "$here/weight.mjs" "$base" "$1"
}
limit() { local have; have=$(awk -v k="$1" '$1 == k { print int($2 + 0.5) }' <<<"$all"); [ -n "$have" ] || { echo "not measured: $1"; bad=1; return; }
    if [ "$have" -gt "$2" ]; then echo "too much: $1 is $have, the most is $2"; bad=1; fi; }

server=$(php -r 'require "vendor/autoload.php"; $a = require "bootstrap/app.php"; $a->make(Illuminate\Contracts\Console\Kernel::class)->bootstrap(); echo Pterodactyl\Models\Server::query()->value("uuidShort") ?? "";')
all=$(measure "$server"); printf '%s\n' "$all" | sed 's/^/all   /'
bad=0
limit home_kb "$HOME_KB"; limit home_requests "$HOME_REQUESTS"
[ -z "$server" ] || { limit server_kb "$SERVER_KB"; limit server_requests "$SERVER_REQUESTS"; }
limit answer_cpu_ms "$ANSWER_CPU_MS"; limit php_mb "$PHP_MB"; limit minute_cpu_ms "$MINUTE_CPU_MS"; limit minute_jobs "$MINUTE_JOBS"; limit idle_jobs "$IDLE_JOBS"
if [ "$five" ]; then
    keep=' byteprint roost players files alerts plans '
    off=$(php -- off "$keep" < "$here/weight-switch.php")
    trap 'php -- on "$off" < "$here/weight-switch.php" >/dev/null' EXIT
    measure "$server" | sed 's/^/five  /'
fi
[ "$bad" = 0 ] && echo "The weight is fine."
exit "$bad"
