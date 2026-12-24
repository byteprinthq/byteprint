#!/usr/bin/env bash
# The panel run by the real Podman, itself inside a throwaway container, and byp beside it. Needs release/.
# Usage: bash bench/podman.sh
set -euo pipefail
cd "$(dirname "$0")"
export MSYS_NO_PATHCONV=1
box=byp-fresh-podman
panel=${BYP_PANEL_IMAGE:-ghcr.io/pterodactyl/panel:v2.0.0}
docker rm -f -v "$box" >/dev/null 2>&1 || true
trap 'docker rm -f -v "$box" >/dev/null 2>&1 || true' EXIT
# Only the rights Podman needs for its own containers, nothing of this machine.
docker run -d --name "$box" --cap-add SYS_ADMIN --cap-add NET_ADMIN --security-opt seccomp=unconfined --security-opt apparmor=unconfined --device /dev/fuse \
    -v /var/lib/containers --entrypoint sleep quay.io/podman/stable 7200 >/dev/null
for image in mariadb:11.4 "$panel"; do docker save "$image" | docker exec -i "$box" podman load -q; done
docker cp ../release "$box:/srv/release" >/dev/null
docker cp extensions "$box:/tmp/ext" >/dev/null
docker cp podman-inside.sh "$box:/tmp/inside.sh" >/dev/null
docker exec -e IMAGE="$panel" "$box" bash /tmp/inside.sh
