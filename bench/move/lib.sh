# Shared by the scripts here (Git Bash on Windows, or Linux).
export MSYS_NO_PATHCONV=1
HERE=$(cd "$(dirname "${BASH_SOURCE[0]}")" && { pwd -W 2>/dev/null || pwd; })
STATE=$HERE/.state
GATE=${BYTEPRINT_GATE:-E:/zrzur-work/byteprint/gate.sh}
die() { echo "move bench: $*" >&2; exit 1; }
heavy() { if [ -f "$GATE" ]; then bash "$GATE" test "$@"; else "$@"; fi; }
rand() { head -c 64 /dev/urandom | base64 | tr -dc 'a-zA-Z0-9' | head -c "${1:-24}"; }
have_image() { docker image inspect "$1" >/dev/null 2>&1; }
kind_of() {
  case $1 in
    native-nginx) NAME=byteprint-mv-nginx PORT=58300 ROOT=/var/www/pterodactyl WEBUSER=www-data ;;
    native-apache) NAME=byteprint-mv-apache PORT=58301 ROOT=/var/www/pterodactyl WEBUSER=www-data ;;
    docker) NAME=byteprint-mv-docker-panel-1 PORT=58302 ROOT=/app WEBUSER=nginx ;;
    *) die "kind is native-nginx, native-apache or docker" ;;
  esac
  KIND=$1
}
compose() {
  docker compose -p byteprint-mv-docker -f "$HERE/docker/compose.yml" --env-file "$STATE/docker/env" "$@"
}
# Only the three fixed names can reach the removals below.
take_down() {
  case $1 in
    # By project name, so that it works whatever state the env file is in.
    docker) docker compose -p byteprint-mv-docker down -v --remove-orphans >/dev/null 2>&1 ;;
    native-nginx) docker rm -fv byteprint-mv-nginx >/dev/null 2>&1 ;;
    native-apache) docker rm -fv byteprint-mv-apache >/dev/null 2>&1 ;;
    *) die "unknown kind" ;;
  esac
  rm -rf "${HERE:?}/.state/${1:?}"
}
running() { docker inspect -f '{{.State.Running}}' "$NAME" 2>/dev/null | grep -q true; }
wait_web() {
  for _ in $(seq 180); do
    [ "$(curl -s -o /dev/null -w '%{http_code}' "http://127.0.0.1:$PORT/auth/login")" = 200 ] && return 0
    sleep 1
  done
  die "the panel does not answer on port $PORT"
}
