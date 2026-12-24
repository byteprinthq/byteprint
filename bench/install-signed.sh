#!/usr/bin/env bash
# The signature check and the wget way of install.sh, without a network. Usage: bash bench/install-signed.sh
# The key, message and signature are the published example of RFC 6979, A.2.5 (P-256, SHA-256, "sample"). Nobody uses that key.
set -uo pipefail
cd "$(dirname "$0")"; export MSYS_NO_PATHCONV=1
docker run --rm -i --pull never -v "$(cygpath -m "$PWD/.." 2>/dev/null || echo "$PWD/..")/install.sh:/install.sh:ro" --entrypoint sh "${1:-ghcr.io/pterodactyl/panel:v2.0.0}" <<'IN'
set -u; bad=0; mkdir -p /tmp/t/bin; cd /tmp/t
ok() { if [ "$1" = 0 ]; then echo "ok   $2"; else echo "FAIL $2"; cat out; bad=1; fi; }
key=MFkwEwYHKoZIzj0CAQYIKoZIzj0DAQcDQgAEYP7UuiVanTHJYet0xjVtaMBJuJI7Yfps5mliLmDyn7Z5A/4QCLi8maQa6elWKLxk8vGyDC1+n1F3o8KU1EYimQ==
# Everything but the last line, so nothing runs by itself.
sed "s|^key=''|key='$key'|; \$d" /install.sh > signed.sh; sed '$d' /install.sh > plain.sh
printf sample > SHA256SUMS
sum=3046022100efd48b2aacb6a8fd1140dd9cd45e81d69d2c877b56aaf991c34d0ea84eaf3716022100f7cb1c942d657c41d436c7a1b6e29f65f3e900dbb9aff4064dc4ab2f843acda8
printf "$(echo $sum | sed 's/../\\x&/g')" > good.sig
check() { (. "./$1"; base=x; get() { cp good.sig "$2"; }; signed /tmp/t) >out 2>&1; }
command -v openssl >/dev/null || { echo "no openssl here"; exit 1; }
! check signed.sh && grep -q "not one of byp" out; ok $? "a good signature passes, and then the list has to say what it is of"
printf 'sample ' > SHA256SUMS; ! check signed.sh && grep -q "not signed" out; ok $? "other checksums under it"
check plain.sh; ok $? "without a key nothing is asked"
mkdir -p none; for c in grep rm cat sed head fold cp; do ln -sf "$(command -v $c)" none/$c; done
bare() { (. "./$1"; base=x; get() { cp good.sig "$2"; }; PATH=/tmp/t/none; signed /tmp/t) >out 2>&1; }
printf sample > SHA256SUMS; ! bare signed.sh && grep -q "Nothing was installed" out; ok $? "with a key and no openssl nothing is installed"
bare plain.sh; ok $? "without a key openssl is not needed"
# Taking byp out, with a byp that only pretends
taken() { printf '#!/bin/sh\necho "$1 $2: %s" >&2; exit %s\n' "$1" "$2" > /usr/local/bin/byp; chmod 755 /usr/local/bin/byp; sh /install.sh --remove >out 2>&1; }
! taken "the panel does not answer" 1 && [ -e /usr/local/bin/byp ] && grep -q "the panel does not answer" out && ! grep -q "byp is gone" out; ok $? "--remove stops when the panel did not let go"
taken "byteprint is not installed. See byp list." 1 && [ ! -e /usr/local/bin/byp ]; ok $? "--remove goes on when the section was never there"
taken "removed" 0 && [ ! -e /usr/local/bin/byp ] && grep -q "byp is gone" out; ok $? "--remove takes byp out"
# A wget that is sent somewhere without https
printf '#!/bin/sh\necho "  HTTP/1.1 302 Found" >&2; echo "  Location: $WAY" >&2; while [ $# -gt 0 ]; do [ "$1" != -O ] || echo data > "$2"; shift; done\n' > bin/wget; chmod 755 bin/wget
for c in grep rm cat sed; do ln -sf "$(command -v $c)" bin/$c; done
way() { rm -f file; (. ./plain.sh; PATH=/tmp/t/bin; WAY=$1; export WAY; get https://example.invalid/byp file) >out 2>&1; }
way https://cdn.example.invalid/byp && [ -f file ]; ok $? "wget: another https address is fine"
! way http://cdn.example.invalid/byp && [ ! -f file ] && grep -q "without https" out; ok $? "wget: one without https is refused, and the file is gone"
exit $bad
IN
