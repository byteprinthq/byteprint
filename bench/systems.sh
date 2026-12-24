#!/usr/bin/env bash
# The install line on clean systems, the way a stranger uses it. Needs release/.
# Usage: bash bench/systems.sh <image> <none|real|docker:PROJECT> [root|sudo]
#   none    no panel on the machine: byp alone, with everything that can go wrong on the way
#   real    the v2 panel straight on the system, with the system's own PHP, in a folder that is not the usual one
#   docker  the machine runs its panel in Docker (the containers of the test panel PROJECT)
set -euo pipefail
cd "$(dirname "$0")"
export MSYS_NO_PATHCONV=1
image=$1 panel=$2 mode=${3:-root}
box=byp-fresh-$(echo "$image-$panel-$mode" | tr -c 'a-z0-9\n' '-' | tr -s '-')
source=${BYP_PANEL_IMAGE:-ghcr.io/pterodactyl/panel:v2.0.0}
docker rm -f "$box" "$box-web" "$box-db" >/dev/null 2>&1 || true
trap 'docker rm -f "$box" "$box-web" "$box-db" >/dev/null 2>&1 || true' EXIT
more=()
case $panel in docker:*) more=(-v //var/run/docker.sock:/var/run/docker.sock) ;; esac
# BYP_PLATFORM=linux/arm64 tries the ARM build, on another machine under emulation.
docker run -d --name "$box" ${BYP_PLATFORM:+--platform "$BYP_PLATFORM"} --tmpfs /small:size=1m "${more[@]}" --entrypoint sleep "$image" 7200 >/dev/null
# The web server and the database share the machine's own 127.0.0.1, as they would in real life.
docker create --name "$box-web" --network "container:$box" --entrypoint php "$source" -S 127.0.0.1:9009 -t /srv/release >/dev/null
docker exec "$box" true
docker cp ../release "$box-web:/srv/release" >/dev/null
docker start "$box-web" >/dev/null
# A pretended GitHub made of plain files: demo/project with 1.0.0 released (gh1), and later 1.1.0 (gh2).
docker cp extensions "$box-web:/srv/ext" >/dev/null
docker exec -u 0 "$box-web" php -r 'foreach (["gh1" => ["good", "1.0.0"], "gh2" => ["good-1.1.0", "1.1.0"]] as $d => [$f, $v]) {
    mkdir("/srv/release/$d/repos/demo/project/releases", 0755, true); $b = file_get_contents("/srv/ext/$f.byp"); file_put_contents("/srv/release/$d/good-$v.byp", $b);
    file_put_contents("/srv/release/$d/repos/demo/project/index.html", json_encode(["id" => 7, "full_name" => "demo/project"]));
    file_put_contents("/srv/release/$d/repos/demo/project/releases/latest", json_encode(["tag_name" => "v$v", "body" => "", "published_at" => "2026-12-22T00:00:00Z",
        "assets" => [["name" => "good-$v.byp", "browser_download_url" => "http://127.0.0.1:9009/$d/good-$v.byp", "digest" => "sha256:".hash("sha256", $b)]]])); }'
docker cp systems-inside.sh "$box:/tmp/inside.sh" >/dev/null
docker cp extensions "$box:/tmp/ext" >/dev/null
if [ "$panel" = real ]; then
    docker run -d --name "$box-db" --network "container:$box" -e MARIADB_ROOT_PASSWORD=fresh -e MARIADB_DATABASE=panel mariadb:11.4 >/dev/null
    docker cp "$box-web:/app" - | docker cp - "$box:/tmp"
fi
docker exec -e PANEL="$panel" -e MODE="$mode" "$box" sh /tmp/inside.sh
