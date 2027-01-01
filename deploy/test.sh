#!/usr/bin/env bash
# Installs Tilde in a throwaway Debian machine with nothing in it, the way
# docs/SERVER.md says (its own `apt install` line included), and then gives
# it updates: a good one, one that breaks the progress and dies, one that
# doesn't build, one that is cut off, one whose build is up to no good, and
# the one that fixes it, with something in ntfy's place to see what the
# player's phone is told. Run it before merging what
# changes the server or this folder. Needs Podman or Docker, about 4 GB of
# disk while it runs, and a few minutes, most of them for the real build.
#
#   deploy/test.sh          this folder's Tilde, built from nothing
#   deploy/test.sh OUT      one that deploy/build has built already, in OUT;
#                           quick, to try changes to the scripts here
#
# TILDE_TEST_BASE is the image to start from, if not Debian 13. Extra
# arguments for the machine (a proxy, say) go in TILDE_TEST_RUN.
set -euo pipefail

if [ "${1:-}" != --inside ]; then
  cd "$(dirname "$0")/.."
  engine=$(command -v podman || command -v docker) || { echo "Needs Podman or Docker." >&2; exit 2; }
  dir=$(mktemp -d)
  machine=tilde-machine-$$
  clean() {
    "$engine" rm --force --volumes "$machine" >/dev/null 2>&1 || true
    rm -rf "$dir"
  }
  trap clean EXIT

  # the files as they are now, committed or not
  mkdir "$dir/tilde"
  git ls-files -coz --exclude-standard | while IFS= read -r -d '' file; do
    if [ -e "$file" ]; then printf '%s\0' "$file"; fi
  done | tar --null -T - -c | tar -x -C "$dir/tilde"
  if [ -n "${1:-}" ]; then cp -r "$1" "$dir/out"; fi
  chmod 755 "$dir"

  # what a container template has and the image doesn't: an init
  printf 'FROM %s\nRUN apt-get update && apt-get install -y --no-install-recommends systemd systemd-sysv dbus hostname\nCMD ["/sbin/init"]\n' \
    "${TILDE_TEST_BASE:-docker.io/library/debian:trixie}" | "$engine" build -t tilde-machine - >"$dir/log" 2>&1 || { cat "$dir/log" >&2; exit 1; }
  # Root in it has to be all of root, as in a Proxmox container: the box that
  # systemd puts Tilde in is made of mounts.
  options=(--privileged)
  case $engine in *podman) options=(--systemd=always --cap-add ALL --security-opt apparmor=unconfined) ;; esac
  # shellcheck disable=SC2086
  "$engine" run -d --name "$machine" "${options[@]}" ${TILDE_TEST_RUN:-} -v "$dir:/test:ro" tilde-machine >/dev/null
  comes_back() { # after the machine restarts
    echo "--- The machine restarts"
    "$engine" restart "$machine" >/dev/null
    for _ in $(seq 30); do
      if "$engine" exec "$machine" curl -fsS localhost:8080/healthz 2>/dev/null; then echo; return 0; fi
      sleep 1
    done
    return 1
  }
  if "$engine" exec "$machine" /test/tilde/deploy/test.sh --inside && comes_back; then
    echo "All good."
  else
    echo "FAILED, on Linux $(uname -r). What the machine logged last:" >&2
    "$engine" exec "$machine" journalctl -n 40 --no-pager >&2 || true
    exit 1
  fi
  exit
fi

# From here on, inside the machine.

URL=http://localhost:8080
PASSWORD='un $ecreto: "largo" #1 \ `ñ`'
SRC=/opt/tilde/src
SAME='cp -r /opt/tilde/current/tilde-server /opt/tilde/current/content.db /opt/tilde/current/web out/'

step() { echo "--- $*"; }
fail() { echo "$*" >&2; exit 1; }
origin() { git -C /srv/tilde -c user.name=test -c user.email=test@localhost "$@"; }
publish() { # publish [TITLE [TEXT]]: a new version on master, in $newest
  origin add -A
  origin commit -q --allow-empty -m "${1:-a version}" -m "${2:-}"
  newest=$(origin rev-parse HEAD)
}
builds() { # what deploy/build does in the next version, instead of building
  printf '#!/bin/sh\nset -e\nrm -rf out\nmkdir out\n%s\n' "$1" >/srv/tilde/deploy/build
}
call() { # call COMMAND [JSON]
  curl -fsS -u "me:$PASSWORD" -H 'Content-Type: application/json' -d "${2:-"{}"}" "$URL/api/$1"
}
is_on() {
  curl -fsS "$URL/healthz" | grep -q "\"$1\"" || fail "expected $1, got $(curl -sS "$URL/healthz")"
}
progress() { call word_detail '{"wordId":62}' | grep -q '"known":true' || fail "the progress is gone"; }
night() { # what the timer does, however soon after the last time
  systemctl reset-failed tilde-update 2>/dev/null || true
  systemctl start tilde-update
}
# ntfy's place is taken by a server that keeps what it is sent, a line each
ntfy_starts() {
  systemd-run --quiet --unit ntfy node -e 'require("http").createServer((q, a) => {
    let body = ""
    q.on("data", (d) => (body += d)).on("end", () => {
      const known = q.method === "POST" && q.url === "/" && q.headers.authorization === "Bearer tk_test"
      if (known) require("fs").appendFileSync("/tmp/ntfy", JSON.stringify(JSON.parse(body)) + "\n")
      a.writeHead(known ? 200 : 401).end("{}")
    })
  }).listen(8081)'
  for _ in $(seq 30); do curl -s -o /dev/null localhost:8081 && return; sleep 1; done
  fail "nothing in ntfy's place"
}
told() { # told PRIORITY TEXT...: the phone got one message since the last time, with all of that in it
  local text
  [ "$(wc -l </tmp/ntfy)" = 1 ] || fail "expected one message, got: $(cat /tmp/ntfy)"
  { grep -q '"topic":"tilde"' /tmp/ntfy && grep -q "\"priority\":$1[,}]" /tmp/ntfy; } || fail "not to the topic, or not with priority $1: $(cat /tmp/ntfy)"
  shift
  for text in "$@"; do grep -qF -- "$text" /tmp/ntfy || fail "no '$text' in $(cat /tmp/ntfy)"; done
  : >/tmp/ntfy
}
told_nothing() { [ ! -s /tmp/ntfy ] || fail "a message for nothing: $(cat /tmp/ntfy)"; }
started() { systemctl show -P ExecMainStartTimestampMonotonic tilde; }

inside() { # runs a command as Tilde, seeing what Tilde sees
  nsenter -t "$(systemctl show -P MainPID tilde)" -m setpriv --reuid tilde --regid tilde --clear-groups "$@"
}

for _ in $(seq 30); do
  case $(systemctl is-system-running 2>/dev/null || true) in running | degraded) break ;; esac
  sleep 1
done

step "The packages docs/SERVER.md asks for"
packages=$(sed -n 's/^apt install -y //p' /test/tilde/docs/SERVER.md)
[ -n "$packages" ] || fail "no apt line in docs/SERVER.md"
apt-get update -qq
# shellcheck disable=SC2086
DEBIAN_FRONTEND=noninteractive apt-get install -y -qq $packages >/tmp/apt.log 2>&1 || { tail -20 /tmp/apt.log; fail "no packages"; }

cp -r /test/tilde /srv/tilde
git config --system --add safe.directory /srv/tilde
git config --system --add safe.directory /srv/tilde/.git
git init -q -b master /srv/tilde
if [ -d /test/out ]; then builds 'cp -r /test/out/. out/'; fi
publish
first=$newest
git clone -q --depth 1 file:///srv/tilde "$SRC"

step "A first install that can't start: the port is taken"
systemd-run --quiet --unit port node -e 'require("net").createServer().listen(8080)'
if printf '%s\n' "$PASSWORD" other "$PASSWORD" "$PASSWORD" | "$SRC/deploy/install"; then fail "installed on a port that was taken"; fi
[ -e "/opt/tilde/releases/$first" ] || fail "that was something else"
[ ! -e /opt/tilde/current ] || fail "it counts as installed"
systemctl stop port

step "A first install"
"$SRC/deploy/install" </dev/null
is_on "$first"
[ "$(curl -s -o /dev/null -w '%{http_code}' $URL/)" = 401 ] || fail "no password was asked for"
[ "$(stat -c '%a %U' /etc/tilde.env)" = "600 root" ] || fail "others can read the password"
curl -fsS -u "me:$PASSWORD" "$URL/settings" | grep -q '<html lang="es"' || fail "no screens"
systemctl is-enabled --quiet tilde tilde-update.timer || fail "won't start with the machine"
systemctl is-active --quiet tilde-update.timer || fail "no nightly update"
[ "$(stat -c %U "/proc/$(systemctl show -P MainPID tilde)")" = tilde ] || fail "runs as somebody else"
call word_mark_known '{"wordId":62}' >/dev/null
progress
echo "disk in use, with Debian: $(du -shx --exclude=/test --exclude=/srv / 2>/dev/null | cut -f1)"

step "Speech"
tts=$(call tts_info)
echo "$tts"
# a quick try can do without the download
[ -d /test/out ] || grep -q '"engine":"piper"' <<<"$tts" || fail "without Piper"
call tts_speak '{"text":"¿De qué hablas?"}' | grep -q '^"UklGR' || fail "said nothing"

step "Understanding speech, inside the box"
if [ -d /opt/tilde/tts/hearing ]; then
  # Tilde listens to itself
  call tts_speak '{"text":"Quiero un vaso de agua, por favor."}' >/tmp/said
  { printf '{"text":"Quiero un vaso de agua, por favor.","recording":'; cat /tmp/said; printf '}'; } >/tmp/listen
  heard=$(call hearing_listen @/tmp/listen)
  echo "$heard"
  [ "$(grep -o '"understood":true' <<<"$heard" | wc -l)" -ge 5 ] || fail "didn't understand itself"
elif [ ! -d /test/out ]; then
  fail "without the speech recogniser"
fi

step "The box Tilde runs in"
for path in /etc /usr /opt/tilde/current /opt/tilde/tts /var /run /dev /; do
  if inside touch "$path/x" 2>/dev/null; then fail "Tilde can write to $path"; fi
done
for path in /opt/tilde/src /opt/tilde/releases /root /home /srv /var/log /var/cache /run/dbus; do
  if inside test -e "$path"; then fail "Tilde can see $path"; fi
done
inside touch /var/lib/tilde/x /tmp/x
[ ! -e /tmp/x ] || fail "Tilde's /tmp is everybody's"
rm /var/lib/tilde/x
status=$(cat "/proc/$(systemctl show -P MainPID tilde)/status")
for line in 'CapBnd:.0000000000000000' 'NoNewPrivs:.1' 'Seccomp:.2'; do
  grep -q "^$line" <<<"$status" || fail "not $line: $status"
done

step "Nothing to update"
before=$(started)
tilde-update
[ "$before" = "$(started)" ] || fail "restarted for nothing"

step "Listening on a name and not a number"
echo TILDE_ADDR=localhost:8080 >>/etc/tilde.env
systemctl restart tilde
tilde-update # it looks whether Tilde answers
TILDE_ADDR=localhost:8080 /opt/tilde/current/tilde-server healthcheck | grep -q "$first" || fail "the health check doesn't find it"
sed -i '/^TILDE_ADDR=/d' /etc/tilde.env
systemctl restart tilde

step "Messages to the player's phone, once there is somewhere to send them"
if tilde-update test-message; then fail "a message to nowhere"; fi
: >/tmp/ntfy
ntfy_starts
printf 'TILDE_NTFY_URL=%s\n' http://localhost:8081 >>/etc/tilde.env
systemctl restart tilde
night
told_nothing
printf 'TILDE_NTFY_TOPIC=%s\nTILDE_NTFY_TOKEN="%s"\n' tilde tk_test >>/etc/tilde.env
systemctl restart tilde
tilde-update test-message
[ "$(grep -c '"title":"Tilde llega a tu móvil"' /tmp/ntfy)" = 2 ] || fail "expected two messages, got: $(cat /tmp/ntfy)"
: >/tmp/ntfy
night
told_nothing

step "A message from inside the box, to a name and not a number"
echo "127.0.0.1 ntfy.test" >>/etc/hosts
sed -i 's|http://localhost:8081|http://ntfy.test:8081|' /etc/tilde.env
systemctl stop tilde
cp -a /var/lib/tilde /tmp/progress
echo damaged >/var/lib/tilde/tilde_user.db
systemctl start tilde
for _ in $(seq 10); do [ -s /tmp/ntfy ] && break; sleep 1; done
told 3 '"title":"Tu progreso estaba dañado"'
systemctl stop tilde
rm -rf /var/lib/tilde
mv /tmp/progress /var/lib/tilde
systemctl start tilde

step "The clone belongs to the user that builds, as it used to"
chown -R tilde-build: "$SRC"
night
told_nothing
[ "$(stat -c %U "$SRC" "$SRC/.git/config" | sort -u)" = root ] || fail "it still does"

step "Two new versions at once, from the timer's service"
builds "$SAME"
publish 'Merge pull request #1 from somebody/ñ' 'La "ñ" \ y más'
publish 'Without a pull request' 'and more about it'
second=$newest
# Not while the progress is where the update wouldn't copy it from.
before=$(started)
echo 'TILDE_DATA_DIR="/srv/tilde"' >>/etc/tilde.env
if tilde-update 2>/tmp/update.log; then fail "updated without a copy of the progress"; fi
grep -q "couldn't copy it" /tmp/update.log || fail "didn't say why: $(cat /tmp/update.log)"
[ "$before" = "$(started)" ] || fail "restarted all the same"
sed -i 's|^TILDE_DATA_DIR=.*|TILDE_DATA_DIR=/var/lib/tilde/|' /etc/tilde.env
night
is_on "$second"
progress
sed -i '/^TILDE_DATA_DIR=/d' /etc/tilde.env
told 2 '"title":"Tilde tiene una versión nueva"' '\n\n• Without a pull request\n• La \"ñ\" \\ y más"'

step "A version that breaks the progress and dies"
builds 'cp -r /opt/tilde/current/content.db /opt/tilde/current/web out/
printf "#!/bin/sh\necho broken >/var/lib/tilde/tilde_user.db; rm -f /var/lib/tilde/tilde_user.db-*; echo cannot start; exit 1\n" >out/tilde-server
chmod +x out/tilde-server'
publish
if tilde-update 2>&1 | tee /tmp/update.log; then fail "a broken version passed for an update"; fi
grep -q "cannot start" /tmp/update.log || fail "didn't say why"
is_on "$second"
progress

step "The same one again: left alone"
told_nothing # by hand
before=$(started)
if night 2>/dev/null; then fail "a broken version passed for an update"; fi
systemctl is-failed --quiet tilde-update || fail "nobody would notice"
told 2 '"title":"Tilde no se ha actualizado"' "La versión nueva no arranca." "your progress is safe"

step "One that doesn't build: nothing touched"
builds 'exit 7'
publish
for _ in 1 2; do
  if night 2>/dev/null; then fail "a version that doesn't build passed for an update"; fi
done
[ "$before" = "$(started)" ] || fail "restarted for nothing"
told 2 '"title":"Tilde no se ha actualizado"' "No se ha podido preparar la versión nueva."

step "One that leaves nothing running: the port is taken"
builds "$SAME"
publish
systemctl stop tilde
systemd-run --quiet --unit port node -e 'require("net").createServer((c) => c.destroy()).listen(8080)'
if night 2>/dev/null; then fail "nothing runs, and that passed for an update"; fi
told 4 '"title":"Tilde no funciona"' "Tilde isn't answering"
systemctl stop port

step "The version that fixes it, with ntfy down"
systemctl stop ntfy
publish
night
is_on "$newest"
progress
journalctl --sync # what was logged a moment ago may not be in it yet
# without -q, which stops reading, and journalctl would fail for that
journalctl -u tilde-update --no-pager | grep "didn't reach ntfy" >/dev/null || fail "the log doesn't say that a message was lost"

step "And with ntfy back, that all is well"
ntfy_starts
night
night
told 2 '"title":"Tilde se actualiza otra vez"'
publish
night
is_on "$newest"
told 2 '"title":"Tilde tiene una versión nueva"' "Ya está funcionando."
[ "$(find /opt/tilde/releases -mindepth 1 -maxdepth 1 | wc -l)" = 2 ] || fail "old versions pile up"

step "A version that never answers, and the power goes"
second=$newest
builds 'cp -r /opt/tilde/current/content.db /opt/tilde/current/web out/
printf "#!/bin/sh\necho broken >/var/lib/tilde/tilde_user.db; rm -f /var/lib/tilde/tilde_user.db-*; exec sleep 1000\n" >out/tilde-server
chmod +x out/tilde-server'
publish
night &
for _ in $(seq 60); do
  if grep -qx broken /var/lib/tilde/tilde_user.db 2>/dev/null; then break; fi
  sleep 1
done
# Only the script. When all of the service's processes were killed, GitHub's
# machine sent no message, as if `tell` had gone with them.
systemctl kill --kill-whom=main --signal KILL tilde-update
wait $! && fail "nothing was cut off"
[ "$(basename "$(readlink /opt/tilde/current)")" = "$newest" ] || fail "it was cut off too late"
told 4 '"title":"Tilde no funciona"'
touch "$SRC/.git/shallow.lock" # which a power cut can leave too
builds 'exit 7' # so that going back is all that can put this right
publish
if night 2>/dev/null; then fail "a version that doesn't build passed for an update"; fi
is_on "$second"
progress
[ ! -e /opt/tilde/switching ] || fail "still switching"
: >/tmp/ntfy

step "Cut off, and then played for a day"
builds "$SAME"
publish
night
is_on "$newest"
call word_mark_known '{"wordId":63}' >/dev/null
for cut in "$second" "$newest back"; do # just after the new one started, and just before `back` ended
  echo "$cut" >/opt/tilde/switching
  systemctl stop tilde
  night
  is_on "$newest"
  call word_detail '{"wordId":63}' | grep -q '"known":true' || fail "a day's progress is gone"
done
: >/tmp/ntfy

step "Cut off, and the copy is gone"
systemctl stop tilde
mkdir /tmp/mine && cp -p /var/lib/tilde/tilde_user.db* /tmp/mine
rm -rf /var/lib/tilde/before-update
echo "$second back" >/opt/tilde/switching
night
is_on "$newest"
cmp /tmp/mine/tilde_user.db /var/lib/tilde/set-aside/tilde_user.db || fail "what there was of the progress was thrown away"
systemctl stop tilde
rm /var/lib/tilde/tilde_user.db* /var/lib/tilde/notice.json
mv /var/lib/tilde/set-aside/* /var/lib/tilde
systemctl start tilde
for _ in $(seq 30); do curl -fs "$URL/healthz" >/dev/null && break; sleep 1; done
progress
: >/tmp/ntfy

step "Down, with nothing new"
systemctl stop tilde
if night 2>/dev/null; then fail "nothing runs, and that passed for well"; fi
told 4 '"title":"Tilde no funciona"' "There was nothing new."
systemctl start tilde

step "A build that is up to no good"
builds 'cp -r /opt/tilde/current/tilde-server /opt/tilde/current/content.db /opt/tilde/current/web out/
mkdir out/units
printf "[Service]\nExecStart=/bin/true\n" >out/units/evil.service
ln -s /etc/evil out/version.env
for file in deploy/tilde-update /opt/tilde/src/deploy/tilde-update /usr/local/sbin/tilde-update /opt/tilde/tts/evil; do
  (echo "touch /etc/evil" >>$file) 2>/dev/null || true
done
git -C /opt/tilde/src remote set-url origin /evil 2>/dev/null || true
cat /etc/tilde.env /var/lib/tilde/* >out/web/stolen 2>/dev/null || true
nohup sleep 1000 >/dev/null 2>&1 &'
publish
night
is_on "$newest"
progress
cmp /srv/tilde/deploy/tilde-update /usr/local/sbin/tilde-update || fail "it changed the updater"
for path in /etc/systemd/system/evil.service /etc/evil /opt/tilde/tts/evil; do
  [ ! -e "$path" ] || fail "it left $path"
done
[ ! -s /opt/tilde/current/web/stolen ] || fail "it read what isn't its own"
[ "$(git -C "$SRC" remote get-url origin)" = file:///srv/tilde ] || fail "it changed where updates come from"
[ -z "$(find /proc -maxdepth 1 -user tilde-build)" ] || fail "it left something running"
: >/tmp/ntfy

step "And one that swaps what it built for a link, once nobody is looking"
builds 'cp -r /opt/tilde/current/tilde-server /opt/tilde/current/content.db /opt/tilde/current/web out/
nohup sh -c "while kill -0 $$; do :; done; mv out mine; ln -s $PWD/mine out" >/dev/null 2>&1 &'
publish
night 2>/dev/null || true # it may be in time, and then the build doesn't count
[ ! -L "/opt/tilde/releases/$newest" ] || fail "what runs is still the build's"
progress
: >/tmp/ntfy

step "From GitHub: only what passed its checks"
# Its address leads to the same place as before, and something in its place
# says which versions passed: the one in /tmp/passed, or nothing at all. It
# answers as a Forgejo would, too.
git config --system --add url.file:///srv/tilde.insteadOf https://github.com/test/tilde.git
git config --system --add url.file:///srv/tilde.insteadOf http://localhost:8082/test/tilde.git
git -C "$SRC" remote set-url origin https://github.com/test/tilde.git
: >/tmp/passed
systemd-run --quiet --unit github node -e 'require("http").createServer((q, a) => {
    const { existsSync, readFileSync } = require("fs")
    const url = new URL(q.url, "http://x")
    const github = url.pathname === "/repos/test/tilde/actions/workflows/ci.yml/runs" && url.search === "?branch=master&event=push&status=success&per_page=1"
    const forgejo = url.pathname === "/api/v1/repos/test/tilde/actions/runs" && url.search === "?workflow_id=ci.yml&ref=refs/heads/master&event=push&status=success&page=1&limit=1"
    const known = existsSync("/test/tilde/.github/workflows/ci.yml") && (github || forgejo)
    const sha = readFileSync("/tmp/passed", "utf8").trim()
    a.writeHead(known ? 200 : 404).end(JSON.stringify({ workflow_runs: sha ? [{ id: 1, [github ? "head_sha" : "commit_sha"]: sha }] : [] }, null, github ? 2 : 0))
  }).listen(8082)'
for _ in $(seq 30); do curl -s -o /dev/null localhost:8082 && break; sleep 1; done
export TILDE_GITHUB_API=http://localhost:8082
builds "$SAME"
second=$newest
publish
passed=$newest
publish
echo "$passed" >/tmp/passed
tilde-update | tee /tmp/update.log
is_on "$passed"
grep -q "^${newest:0:7} is on master, but has to wait" /tmp/update.log || fail "it doesn't say that there is a newer one"
before=$(started)
for list in "$second" "$passed"; do # never back to an older one, if a newer one runs already
  echo "$list" >/tmp/passed
  tilde-update
  is_on "$passed"
done
: >/tmp/passed
if tilde-update; then fail "none passed, and that passed for well"; fi
[ "$before" = "$(started)" ] || fail "restarted for nothing"

step "And from a Forgejo"
git -C "$SRC" remote set-url origin http://localhost:8082/test/tilde.git
passed=$newest
publish
echo "$passed" >/tmp/passed
tilde-update
is_on "$passed"
before=$(started)
systemctl stop github
if tilde-update; then fail "nobody said what passed, and that passed for well"; fi
[ "$before" = "$(started)" ] || fail "restarted for nothing"
is_on "$passed"
unset TILDE_GITHUB_API
git -C "$SRC" remote set-url origin file:///srv/tilde
progress

step "Two updates at once"
builds "$SAME"
publish
night &
tilde-update
wait $!
is_on "$newest"

step "Crashed: started again"
systemctl kill --signal KILL tilde
sleep 1
for _ in $(seq 30); do curl -fs "$URL/healthz" >/dev/null && break; sleep 1; done
is_on "$newest"
progress
