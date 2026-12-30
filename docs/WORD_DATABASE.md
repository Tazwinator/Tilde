# The word database

`src-tauri/resources/content.db` holds every word, meaning, conjugation and
example sentence Tilde teaches. It is built from open data and from Tilde's
own corrections.

![Film subtitles, Wiktionary, Tatoeba and Tilde's own fixes are built into content.db, which is kept on a release page instead of inside git](content-db.svg)

How the builder combines the sources is in
[ARCHITECTURE.md](ARCHITECTURE.md#the-content-pipeline).

## Where it is kept

Each version is a file on a GitHub release. Git holds only
`src-tauri/resources/content.db.pin`, a few lines naming the release and the
file's sha256. Release files are stored beside the repository, not in it, so
a rebuild no longer makes a clone bigger. The copies committed before the
move are still in the history, about 55 MB of it.

`./scripts/fetch-content-db.sh` downloads the version the pin names. Run it
after cloning, and after a pull that changes the pin.

## Every couple of weeks: is a rebuild worth it?

Only two of the four sources can have anything new:

| Source | Changes? |
| --- | --- |
| Wiktionary (English glosses, inflections, conjugations) | Yes: extracted again about weekly |
| Wikcionario (Spanish definitions) | Yes: extracted again about weekly |
| Film subtitles (word frequencies) | No: pinned to one version |
| Tatoeba (example sentences) | No: pinned to the 2023-04-12 release |

The two pinned ones change only when someone edits their address and sha256
in `crates/tilde-pipeline/src/sources.rs`.

1. **Get fresh copies.** The builder reuses whatever is in `data/`, however
   old, so delete the two Wiktionary files first:

   ```sh
   ./scripts/fetch-content-db.sh     # the version to compare with
   rm -f data/kaikki-spanish.jsonl.gz data/kaikki-eswiktionary.jsonl.gz
   ```

2. **Make a trial build**, about eight minutes. It changes nothing in the
   repository:

   ```sh
   cargo run --release -p tilde-pipeline -- --out /tmp/content.db
   ```

3. **Read the report it ends with.** It is worth a rebuild when common words
   gained a better meaning or a missing one. It is not when the changes are
   only rare words or rewording. Look hard at the words that *left*: a
   player's cards for them are kept but no longer shown. An `ERROR` about a
   word's id means stop.

4. **If it is worth it**, build for real, test, publish, and commit the two
   files that change:

   ```sh
   cargo run --release -p tilde-pipeline
   cargo test --workspace
   ./scripts/publish-content-db.sh   # needs `gh`, signed in
   git add src-tauri/resources/content.db.pin crates/tilde-pipeline/curation/word_ids.tsv
   ```

5. **Add a line below either way**, so the next person knows when it was last
   looked at.

| Date | Outcome |
| --- | --- |
| 2026-11-11 | Built the current version, `content-db-c49f992f8158` |
