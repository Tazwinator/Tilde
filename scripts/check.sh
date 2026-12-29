#!/usr/bin/env bash
# Every check CI makes (.github/workflows/ci.yml), on this machine, before a
# push. The frontend and the Rust side run side by side; what fails is shown
# in full.
#
#   scripts/check.sh           what CI checks
#   scripts/check.sh --image   and build the server's image and try it the way
#                              a server runs it (needs Podman; deploy/test.sh)
set -uo pipefail
cd "$(dirname "$0")/.."

LOGS=$(mktemp -d)
trap 'rm -rf "$LOGS"' EXIT

run() { # run NAME COMMAND...: one line if it passes, its output if it doesn't
  local name=$1 log="$LOGS/${1//[^a-z]/-}" from=$SECONDS
  shift
  if "$@" >"$log" 2>&1; then
    echo "ok      $name ($((SECONDS - from)) s)"
  else
    { echo "FAILED  $name: $*"; cat "$log"; } >&2
    return 1
  fi
}

frontend() {
  local bad=0
  run "npm packages" npm ci --no-audit --no-fund || return 1
  run "types" npm run check || bad=1
  run "frontend tests" npm test || bad=1
  run "frontend build" npm run build || bad=1
  return $bad
}

rust() {
  local bad=0
  run "formatting" cargo fmt -p tilde-pipeline --check || bad=1
  run "rust tests" cargo test --workspace || bad=1
  run "clippy" cargo clippy --workspace --all-targets -- -D warnings || bad=1
  return $bad
}

image() {
  run "image" podman build --format docker -t localhost/tilde:test . &&
    run "image, as a server runs it" deploy/test.sh localhost/tilde:test
}

frontend & a=$!
rust & b=$!
bad=0
wait $a || bad=1
wait $b || bad=1
if [ "${1:-}" = --image ]; then image || bad=1; fi
[ $bad = 0 ] && echo "All checks passed." || echo "Some checks failed." >&2
exit $bad
