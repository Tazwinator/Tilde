#!/usr/bin/env bash
# Publishes a rebuilt word database as a GitHub release asset and points
# src-tauri/resources/content.db.pin at it. Run it after the real pipeline
# build (`cargo run --release -p tilde-pipeline`), once its report reads
# right, then commit the pin together with curation/word_ids.tsv.
#
# The release is named after the file's sha256, so publishing the same
# database twice does nothing and two different ones never share a name.
# Needs the GitHub CLI (`gh`), signed in with push access.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PIN="$ROOT/src-tauri/resources/content.db.pin"
DB="$ROOT/src-tauri/resources/content.db"
REPO="${CONTENT_DB_REPO:-Tazwinator/Tilde}"

[ -f "$DB" ] || { echo "No $DB: build it first." >&2; exit 1; }

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}
SHA="$(sha256 "$DB")"
TAG="content-db-${SHA:0:12}"

if gh release view "$TAG" --repo "$REPO" >/dev/null 2>&1; then
  echo "Release $TAG already exists; not uploading again."
else
  built="$(sqlite3 "$DB" "SELECT value FROM meta WHERE key = 'built_at'" 2>/dev/null || true)"
  gh release create "$TAG" "$DB" --repo "$REPO" --target master --latest=false \
    --title "Word database ${SHA:0:12}" \
    --notes "content.db for Tilde${built:+, built $built}. sha256 $SHA. Shared under CC BY-SA 4.0; see src-tauri/resources/CONTENT_LICENSE.md."
fi

# keep the pin's comment, replace the two values
sed -i.bak -e "s/^CONTENT_DB_RELEASE=.*/CONTENT_DB_RELEASE=$TAG/" \
  -e "s/^CONTENT_DB_SHA256=.*/CONTENT_DB_SHA256=$SHA/" "$PIN" && rm -f "$PIN.bak"
echo "content.db.pin now names $TAG. Commit it with curation/word_ids.tsv."
