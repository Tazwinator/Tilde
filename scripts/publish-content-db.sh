#!/usr/bin/env bash
# Publishes a rebuilt word database as a GitHub release asset and points
# src-tauri/resources/content.db.pin at it. Run it after the real pipeline
# build (`cargo run --release -p tilde-pipeline`), once its report reads
# right, then commit the pin together with curation/word_ids.tsv.
#
# The release is named after the file's sha256, so two different ones never
# share a name, and publishing one twice uploads nothing. An
# upload that was cut short leaves a draft, which nobody can download: it is
# finished here, and the pin is only changed once the release is public.
# Needs the GitHub CLI (`gh`), signed in with push access.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PIN="$ROOT/src-tauri/resources/content.db.pin"
DB="$ROOT/src-tauri/resources/content.db"
LICENSE="$ROOT/src-tauri/resources/CONTENT_LICENSE.md" # has to go wherever the file does
REPO="${CONTENT_DB_REPO:-Tazwinator/Tilde}"

[ -f "$DB" ] || { echo "No $DB: build it first." >&2; exit 1; }

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}
SHA="$(sha256 "$DB")"
TAG="content-db-${SHA:0:12}"
# shellcheck source=/dev/null
. "$PIN"

# "draft false" and the sizes of its assets, or nothing when there is none
release() {
  gh release view "$TAG" --repo "$REPO" --json isDraft,assets --jq '"\(.isDraft) \([.assets[] | select(.name == "content.db") | .size] | add // 0)"' 2>/dev/null || true
}
SIZE="$(wc -c <"$DB" | tr -d ' ')"
found="$(release)"
# (a pin can name it before it is public: in a pull request that waits for it)
if [ "$SHA" = "${CONTENT_DB_SHA256:-}" ] && [ "$found" = "false $SIZE" ]; then
  echo "This is the database that content.db.pin names already: there is nothing new to publish." >&2
  echo "If you built another one, it was replaced: look for $DB.replaced." >&2
  exit 1
fi
if [ -z "$found" ]; then
  sources="$(sqlite3 "$DB" "SELECT value FROM meta WHERE key = 'source_release'" 2>/dev/null || true)"
  # the commit that holds the corrections, when GitHub has it
  target=master
  [ -n "$(git -C "$ROOT" branch -r --contains HEAD 2>/dev/null)" ] && target="$(git -C "$ROOT" rev-parse HEAD)"
  gh release create "$TAG" "$DB" "$LICENSE" --repo "$REPO" --target "$target" --latest=false \
    --title "Word database ${SHA:0:12}" \
    --notes "content.db for Tilde${sources:+, built from $sources}. sha256 $SHA. Shared under CC BY-SA 4.0; see CONTENT_LICENSE.md."
elif [ "$found" != "false $SIZE" ]; then
  echo "Release $TAG was never finished; uploading again."
  gh release upload "$TAG" "$DB" "$LICENSE" --repo "$REPO" --clobber
  gh release edit "$TAG" --repo "$REPO" --draft=false
else
  echo "Release $TAG already exists; not uploading again."
fi
if [ "$(release)" != "false $SIZE" ]; then
  echo "Release $TAG is not there as it should be; content.db.pin left as it was. Run this again." >&2
  exit 1
fi

# keep the pin's comment, replace the two values
sed -i.bak -e "s/^CONTENT_DB_RELEASE=.*/CONTENT_DB_RELEASE=$TAG/" \
  -e "s/^CONTENT_DB_SHA256=.*/CONTENT_DB_SHA256=$SHA/" "$PIN" && rm -f "$PIN.bak"
rm -f "$DB.rebuilt"
echo "content.db.pin now names $TAG. Commit it with curation/word_ids.tsv."
