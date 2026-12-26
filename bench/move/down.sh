#!/usr/bin/env bash
# down.sh <kind>: removes the containers, the database volume and the made-up secrets of that kind.
. "$(dirname "$0")/lib.sh"
kind_of "${1:?kind}"
take_down "$KIND"
echo "down: $KIND"
