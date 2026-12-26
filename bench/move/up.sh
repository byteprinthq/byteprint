#!/usr/bin/env bash
# up.sh <native-nginx|native-apache|docker> [version] [--blueprint]
. "$(dirname "$0")/lib.sh"
set -e
kind_of "${1:?kind}"; shift
VERSION=1.15.3 BLUEPRINT=0
for a in "$@"; do case $a in --blueprint) BLUEPRINT=1 ;; [0-9]*.[0-9]*.[0-9]*) VERSION=$a ;; *) die "unknown: $a" ;; esac; done
[[ $VERSION =~ ^[0-9]+\.[0-9]+\.[0-9]+$ ]] || die "version is like 1.12.0"
[ $KIND = docker ] && [ $VERSION != 1.15.3 ] && die "the docker kind is 1.15.3 only"
[ $BLUEPRINT = 1 ] && [ $KIND != native-nginx ] && die "--blueprint is for native-nginx"
start=$SECONDS
for k in native-nginx native-apache docker; do take_down $k || true; done
mkdir -p "$STATE/$KIND" "$STATE/cache"
{ echo "DB_PASSWORD=$(rand)"; echo "HOST_PASSWORD=$(rand)"; echo "USER_PASSWORD=$(rand)"; echo "APP_URL=http://127.0.0.1:$PORT"; } > "$STATE/$KIND/env"

if [ $KIND = docker ]; then
  mkdir -p "$STATE/docker/"{var,nginx,certs,logs}
  { echo "MV_DIR=$STATE/docker"; echo "WINGS=$HERE/image/wings.php"; } >> "$STATE/docker/env"
  compose up -d --quiet-pull >/dev/null 2>&1 || compose up -d
else
  if ! have_image byteprint-mv-base; then heavy docker build -q -t byteprint-mv-base -f "$HERE/image/Dockerfile.base" "$HERE/image"; fi
  image=byteprint-mv-panel:$VERSION
  if ! have_image $image; then
    ctx=$HERE/.state/cache/panel-$VERSION; mkdir -p "$ctx"
    url=https://github.com/pterodactyl/panel/releases/download/v$VERSION
    curl -fsSL -o "$ctx/panel.tar.gz" "$url/panel.tar.gz"
    # The releases carry no checksum file; GitHub's own record of the asset has the digest.
    want=$(curl -fsSL https://api.github.com/repos/pterodactyl/panel/releases/tags/v$VERSION | tr ',' '\n' \
      | awk -F'"' '/"name": *"/ {n=$4} /"digest": *"sha256:/ && n=="panel.tar.gz" {sub("sha256:","",$4); print $4; exit}')
    if [ -n "$want" ]; then
      [ "$want" = "$(sha256sum "$ctx/panel.tar.gz" | cut -d' ' -f1)" ] || die "checksum of panel $VERSION differs"
    else
      echo "GitHub gives no digest for panel $VERSION; not checked" >&2
    fi
    mv "$ctx/panel.tar.gz" "$ctx/panel-$VERSION.tar.gz"
    heavy docker build -q -t $image --build-arg VERSION=$VERSION -f "$HERE/image/Dockerfile.panel" "$ctx"
    rm -rf "${ctx:?}"
  fi
  if [ $BLUEPRINT = 1 ]; then
    if ! have_image $image-bp; then
      ctx=$HERE/.state/cache/blueprint; rm -rf "${ctx:?}"; mkdir -p "$ctx"
      url=https://github.com/BlueprintFramework/framework/releases/download/${BLUEPRINT_RELEASE:-beta-2026-08}
      curl -fsSL -o "$ctx/blueprint-release.zip" "$url/release.zip"
      curl -fsSL -o "$ctx/checksum.txt" "$url/checksum.txt"
      want=$(grep -oE '[0-9a-f]{64}' "$ctx/checksum.txt" | head -1)
      [ "$want" = "$(sha256sum "$ctx/blueprint-release.zip" | cut -d' ' -f1)" ] || die "checksum of Blueprint differs"
      cp -r "${BLUEPRINT_EXTENSION:-E:/zrzur-work/byteprint/upstream/v1/todolistannounce}" "$ctx/extension"
      rm -rf "${ctx:?}/extension/.git"
      cp "$HERE/image/bp-build.sh" "$ctx/"
      heavy docker build -t $image-bp --build-arg PANEL=$image -f "$HERE/image/Dockerfile.blueprint" "$ctx"
      rm -rf "${ctx:?}"
    fi
    image=$image-bp
  fi
  docker run -d --name $NAME --hostname $NAME --memory 2g --memory-swap 2g -p 127.0.0.1:$PORT:80 \
    --env-file "$STATE/$KIND/env" $image /opt/mv/boot.sh >/dev/null
  web=nginx; [ $KIND = native-apache ] && web=apache
  docker cp "$HERE/image/setup.sh" $NAME:/opt/mv/setup.sh >/dev/null
  docker exec $NAME bash /opt/mv/setup.sh $web
fi
wait_web
echo "up: $KIND, panel $VERSION, http://127.0.0.1:$PORT, container $NAME, $((SECONDS - start)) s. Next: seed.sh $KIND"
