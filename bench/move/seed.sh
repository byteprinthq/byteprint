#!/usr/bin/env bash
# seed.sh <kind> [--doubles] [--addon] [--big <MB>]: data once; switches may also come later.
. "$(dirname "$0")/lib.sh"
set -e
kind_of "${1:?kind}"; shift
running || die "$KIND is not up"
start=$SECONDS
. "$STATE/$KIND/env"
docker cp "$HERE/seed.php" "$NAME:/tmp/mv-seed.php" >/dev/null
seed() { local user=$1; shift; docker exec -u "$user" -e MV_USER_PASSWORD="$USER_PASSWORD" -e MV_HOST_PASSWORD="$HOST_PASSWORD" "$NAME" php /tmp/mv-seed.php "$ROOT" "$KIND" "$@"; }
seed $WEBUSER data
while [ $# -gt 0 ]; do
  case $1 in
    --doubles) seed $WEBUSER doubles ;;
    --addon) seed root addon; seed $WEBUSER addon-migrate ;;
    --big) seed $WEBUSER big "${2:?--big <MB>}"; shift ;;
    *) die "unknown: $1" ;;
  esac
  shift
done
seed $WEBUSER marks
docker exec "$NAME" cat /tmp/mv-keys.json > "$STATE/$KIND/keys.json"
docker exec -u root "$NAME" rm -f /tmp/mv-keys.json /tmp/mv-seed.php
echo "seeded: $KIND, $((SECONDS - start)) s"
