#!/bin/sh
# The install line, the menu and a panel without Docker, tried inside the test panel's own Linux.
# Needs release/ (build-linux.sh, make-release.py). Usage: sh bench/linux.sh [project]
set -eu
cd "$(dirname "$0")"
box=${1:-byteprint-bench}-panel-1
export MSYS_NO_PATHCONV=1
docker exec -u 0 "$box" sh -c 'rm -rf /tmp/release /var/lib/byteprint /usr/local/bin/byp; mkdir -p /var/www; ln -sfn /app /var/www/pterodactyl; command -v expect >/dev/null || apk add -q expect'
docker cp ../release "$box:/tmp/release" >/dev/null
docker cp linux-inside.sh "$box:/tmp/linux-inside.sh" >/dev/null
docker exec -u 0 -e TERM=xterm-256color "$box" sh /tmp/linux-inside.sh
