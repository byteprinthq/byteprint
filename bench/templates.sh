#!/bin/sh
# Every template of byp init and byp create: begun, checked and packed. Needs Node, no panel.
# Usage: sh bench/templates.sh <byp> [new folder]
#   on Linux: docker run --rm -v "$PWD:/src:ro" node:24-alpine sh /src/bench/templates.sh /src/release/byp-linux-x86_64 /tmp/t
byp=$1 top=${2:-templates-try} bad=0
mkdir -p "$top" && cd "$top" || exit 1
BYP_HOME=${BYP_HOME:-$(pwd)/home}; export BYP_HOME
try() {
    ( "$byp" "$@" --yes && cd "$2" && "$byp" validate && "$byp" package ) >"$2.log" 2>&1
    if [ $? = 0 ] && ls "$2"/*.byp >/dev/null 2>&1; then echo "ok   byp $1 --template $4: $(ls "$2" | grep '\.byp$' | tr '\n' ' ')"; else echo "FAIL byp $1 --template $4"; tail -n 12 "$2.log"; bad=1; fi
}
for t in barebones page form components console full; do try init "conf-$t" --template $t; done
for t in message page full backend react theme layout; do try create "own-$t" --template $t; done
exit $bad
