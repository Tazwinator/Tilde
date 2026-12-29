#!/usr/bin/env bash
# Tries the image the way a server runs it: a first install with
# tilde-update, speech, an update, a version that breaks the progress and
# dies, and on to the next good one. Run it before merging what changes the
# server, the Dockerfile or this folder.
#
#   podman build --format docker -t tilde:test . && deploy/test.sh tilde:test [ENGINE]
#
# ENGINE is the voice to expect (piper). It installs and removes the real
# thing (the service and container `tilde`, the volume `tilde-data`), only on
# port 18080, so it won't run for a user who has a Tilde.
set -euo pipefail

IMAGE=$(podman image inspect -f '{{.Id}}' "${1:?usage: deploy/test.sh IMAGE [ENGINE]}")
ENGINE=${2:-piper}
URL=http://localhost:18080
PASSWORD='un $ecreto: "largo" #1'
CONFIG=${XDG_CONFIG_HOME:-$HOME/.config}

if podman volume exists tilde-data || podman image exists localhost/tilde:current || [ -e "$CONFIG/containers/systemd/tilde.container" ]; then
  echo "This user has a Tilde already; not touching it." >&2
  exit 2
fi

DIR=$(mktemp -d)
clean() {
  local status=$?
  if [ $status -ne 0 ]; then journalctl --user -u tilde -n 30 -o cat --no-pager || true; fi
  systemctl --user disable --quiet --now tilde-update.timer 2>/dev/null || true
  systemctl --user stop tilde 2>/dev/null || true
  podman rm --force --volumes --time 0 tilde-test-port >/dev/null 2>&1 || true
  rm -f "$CONFIG/containers/systemd/tilde.container" "$CONFIG"/systemd/user/tilde-update.{service,timer}
  systemctl --user daemon-reload
  systemctl --user reset-failed tilde 2>/dev/null || true
  podman volume rm --force tilde-data >/dev/null 2>&1 || true
  podman rmi --force localhost/tilde:next localhost/tilde:current localhost/tilde:previous >/dev/null 2>&1 || true
  rm -rf "$DIR"
  if [ $status -eq 0 ]; then echo "All good."; else echo "FAILED" >&2; fi
}
trap clean EXIT

step() { echo "--- $*"; }
fail() { echo "$*" >&2; exit 1; }
origin() { git -C "$DIR/origin" -c user.name=test -c user.email=test@localhost "$@"; }
publish() { # publish [Dockerfile line]: a new version on master, in $newest
  printf 'FROM %s\n%s\n' "$IMAGE" "${1:-}" >"$DIR/origin/Dockerfile"
  origin add -A
  origin commit -q --allow-empty -m "a version"
  newest=$(origin rev-parse HEAD)
}
update() { "$DIR/tilde/deploy/tilde-update"; }
call() { # call COMMAND [JSON]
  curl -fsS -u "me:$PASSWORD" -H 'Content-Type: application/json' -d "${2:-"{}"}" "$URL/api/$1"
}
is_on() {
  curl -fsS "$URL/healthz" | grep -q "\"$1\"" || fail "expected $1, got $(curl -sS "$URL/healthz")"
  [ "$(git -C "$DIR/tilde" rev-parse HEAD)" = "$1" ] || fail "the clone isn't on what is running"
}
progress() { call word_detail '{"wordId":62}' | grep -q '"known":true' || fail "the progress is gone"; }
started() { podman inspect -f '{{.State.StartedAt}}' tilde; }

git init -q -b master "$DIR/origin"
mkdir "$DIR/origin/deploy"
cp "$(dirname "$0")"/{tilde.container,tilde-update,tilde-update.service,tilde-update.timer} "$DIR/origin/deploy/"
sed -i 's/^PublishPort=.*/PublishPort=127.0.0.1:18080:8080/; s/^TimeoutStartSec=.*/TimeoutStartSec=20/' "$DIR/origin/deploy/tilde.container"
printf '.env\n' >"$DIR/origin/.gitignore"

step "No password: not installed"
publish
first=$newest
git clone -q --depth 1 "file://$DIR/origin" "$DIR/tilde"
if update; then fail "installed without a password"; fi

step "A first install that can't start: the port is taken"
echo "TILDE_PASSWORD=$PASSWORD" >"$DIR/tilde/deploy/.env"
podman run -d --name tilde-test-port -p 127.0.0.1:18080:8080 "$IMAGE" >/dev/null
if update; then fail "installed on a port that was taken"; fi
podman rm --force --volumes --time 0 tilde-test-port >/dev/null

step "A first install"
update
is_on "$first"
[ "$(curl -s -o /dev/null -w '%{http_code}' $URL/)" = 401 ] || fail "no password was asked for"
curl -fsS -u "me:$PASSWORD" "$URL/settings" | grep -q '<html lang="es"' || fail "no screens"
[ "$(podman exec tilde date +%z)" = "$(date +%z)" ] || fail "it is in another time zone"
systemctl --user is-active --quiet tilde-update.timer || fail "no nightly update"
call word_mark_known '{"wordId":62}' >/dev/null
progress

step "Speech, from $ENGINE"
call tts_info | grep -q "\"engine\":\"$ENGINE\"" || fail "speaks with $(call tts_info)"
if [ "$ENGINE" != none ]; then
  call tts_speak '{"text":"¿De qué hablas?"}' | grep -q '^"UklGR' || fail "said nothing"
fi

step "Nothing to update"
before=$(started)
update
[ "$before" = "$(started)" ] || fail "restarted for nothing"

step "A new version, from the timer's service"
publish
second=$newest
systemctl --user start tilde-update
is_on "$second"
progress

step "A version that breaks the progress and dies"
publish 'CMD ["sh", "-c", "echo broken > /data/tilde_user.db; rm -f /data/tilde_user.db-*; echo cannot start; exit 1"]'
if update; then fail "a broken version passed for an update"; fi
is_on "$second"
progress

step "The same one again: left alone"
before=$(started)
if update; then fail "a broken version passed for an update"; fi

step "One that doesn't build: nothing touched"
publish 'RUN exit 7'
if update; then fail "a version that doesn't build passed for an update"; fi
[ "$before" = "$(started)" ] || fail "restarted for nothing"

step "The version that fixes it"
publish
update
is_on "$newest"
progress

step "Crashed: started again"
podman kill tilde >/dev/null
for _ in $(seq 30); do curl -fs "$URL/healthz" >/dev/null && break; sleep 1; done
is_on "$newest"
progress
