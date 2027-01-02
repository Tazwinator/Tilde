#!/usr/bin/env bash
# Puts the word database (src-tauri/resources/content.db) in place.
#
# The database is not in git: each version is an asset of a GitHub release,
# and src-tauri/resources/content.db.pin names the release and the sha256 of
# the one this commit is written for. Nothing is downloaded when the file
# already there matches; a download is checked before it is moved into place.
#
# A rebuild that isn't published yet stays, and this says so: the pipeline
# notes the sha256 of what it built in content.db.rebuilt. Any other file is
# replaced, and kept as content.db.replaced.
#
#   CONTENT_DB_URL=<url or file://...>  fetch from somewhere else (a mirror,
#                                       or a local copy) instead of GitHub
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PIN="$ROOT/src-tauri/resources/content.db.pin"
DEST="$ROOT/src-tauri/resources/content.db"
REBUILT="$DEST.rebuilt"
REPO="${CONTENT_DB_REPO:-Tazwinator/Tilde}"

# shellcheck source=/dev/null
. "$PIN"
: "${CONTENT_DB_RELEASE:?missing from $PIN}" "${CONTENT_DB_SHA256:?missing from $PIN}"

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

if [ -f "$DEST" ]; then
  have="$(sha256 "$DEST")"
  if [ "$have" = "$CONTENT_DB_SHA256" ]; then
    rm -f "$REBUILT"
    echo "content.db is up to date ($CONTENT_DB_RELEASE)."
    exit 0
  fi
  if [ -f "$REBUILT" ] && [ "$have" = "$(cat "$REBUILT")" ]; then
    echo "content.db is your own rebuild (${have:0:12}), not the published one ($CONTENT_DB_RELEASE)." >&2
    echo "It is used as it is. Publish it with scripts/publish-content-db.sh before you push," >&2
    echo "or delete $REBUILT and run this again to go back." >&2
    exit 0
  fi
fi

URL="${CONTENT_DB_URL:-https://github.com/$REPO/releases/download/$CONTENT_DB_RELEASE/content.db}"
PART="$DEST.part"
trap 'rm -f "$PART"' EXIT

echo "Downloading content.db ($CONTENT_DB_RELEASE)..."
curl -fSL --retry 3 --progress-bar -o "$PART" "$URL"
if [ "$(sha256 "$PART")" != "$CONTENT_DB_SHA256" ]; then
  echo "Checksum mismatch for $URL; content.db left as it was." >&2
  exit 1
fi
if [ -f "$DEST" ]; then
  mv "$DEST" "$DEST.replaced"
  echo "The content.db that was here is a different one; kept as content.db.replaced."
fi
mv "$PART" "$DEST"
echo "content.db is in place."
