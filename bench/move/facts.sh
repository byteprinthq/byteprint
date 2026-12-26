#!/usr/bin/env bash
# facts.sh <kind>: one JSON of what has to be equal before and after a move. Works on 1.x and 2.x.
. "$(dirname "$0")/lib.sh"
set -e
kind_of "${1:?kind}"
[ -f "$STATE/$KIND/keys.json" ] || die "seed.sh $KIND first"
running || die "$KIND is not running"
docker cp "$HERE/facts.php" "$NAME:/tmp/mv-facts.php" >/dev/null
docker exec -i -u $WEBUSER "$NAME" php /tmp/mv-facts.php "$ROOT" < "$STATE/$KIND/keys.json"
