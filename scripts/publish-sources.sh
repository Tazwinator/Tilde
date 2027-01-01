#!/usr/bin/env bash
# Publishes the snapshots of the source datasets as a GitHub release, so that
# any build of the word database can be repeated even after the sites they
# came from have changed or gone. Run it after
# `cargo run --release -p tilde-pipeline -- --refresh`, then commit
# crates/tilde-pipeline/sources.tsv, which names the release and pins each
# file by its sha256.
#
# Running it twice does nothing the second time. An upload that was cut short
# leaves a draft, which nobody can download: that one is finished.
# Needs the GitHub CLI (`gh`), signed in with push access.
set -euo pipefail

ROOT="$(cd "$(dirname "$0")/.." && pwd)"
PINS="$ROOT/crates/tilde-pipeline/sources.tsv"
DATA="${1:-$ROOT/data}"
REPO="${CONTENT_DB_REPO:-Tazwinator/Tilde}"

sha256() {
  if command -v sha256sum >/dev/null; then sha256sum "$1" | cut -d' ' -f1; else shasum -a 256 "$1" | cut -d' ' -f1; fi
}

TAG="$(awk -F'\t' '$1 == "release" { print $2 }' "$PINS")"
[ -n "$TAG" ] || { echo "$PINS names no release." >&2; exit 1; }

files=()
while IFS=$'\t' read -r file sha _; do
  case "$file" in '#'* | release | '') continue ;; esac
  [ -f "$DATA/$file" ] || { echo "No $DATA/$file: run the pipeline with --refresh first." >&2; exit 1; }
  if [ "$(sha256 "$DATA/$file")" != "$sha" ]; then
    echo "$DATA/$file is not the file sources.tsv pins." >&2
    exit 1
  fi
  files+=("$DATA/$file")
done <"$PINS"

# "draft false" and the names and sizes of its files, or nothing when there is none
release() {
  gh release view "$TAG" --repo "$REPO" --json isDraft,assets \
    --jq '"\(.isDraft) \([.assets[] | "\(.name)=\(.size)"] | sort | join(" "))"' 2>/dev/null || true
}
wanted="false $(for f in "${files[@]}"; do echo "$(basename "$f")=$(wc -c <"$f" | tr -d ' ')"; done | LC_ALL=C sort | paste -sd' ' -)"
found="$(release)"
if [ "$found" = "$wanted" ]; then
  echo "Release $TAG already exists; not uploading again."
  exit 0
fi
if [ -n "$found" ]; then
  echo "Release $TAG was never finished; uploading again."
  gh release upload "$TAG" "${files[@]}" --repo "$REPO" --clobber
  gh release edit "$TAG" --repo "$REPO" --draft=false
  [ "$(release)" = "$wanted" ] || { echo "Release $TAG is not there as it should be. Run this again." >&2; exit 1; }
  echo "Published $TAG. Commit crates/tilde-pipeline/sources.tsv if it changed."
  exit 0
fi

gh release create "$TAG" "${files[@]}" --repo "$REPO" --target master --latest=false \
  --title "Source data ${TAG#sources-}" \
  --notes "What Tilde's word database is built from, as downloaded on ${TAG#sources-}: the Spanish entries of the English Wiktionary and of Wikcionario (CC BY-SA 4.0, extracted by kaikki.org), Spanish-English sentence pairs from Tatoeba (CC BY 2.0 FR, authors in the file), and word counts from FrequencyWords (CC BY-SA 4.0) and TUBELEX (BSD-3-Clause). See src-tauri/resources/CONTENT_LICENSE.md."
echo "Published $TAG. Commit crates/tilde-pipeline/sources.tsv if it changed."
