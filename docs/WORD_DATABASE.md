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
| Wiktionary (English glosses, inflections, conjugations) | Yes, but it can stand still for months |
| Wikcionario (Spanish definitions) | Yes, more often |
| Film subtitles (word frequencies) | No: pinned to one version |
| Tatoeba (example sentences) | No: pinned to the 2023-04-12 release |

The two pinned ones change only when someone edits their address and sha256
in `crates/tilde-pipeline/src/sources.rs`.

1. **See whether either file has moved**, without downloading it:

   ```sh
   curl -sIL https://kaikki.org/dictionary/Spanish/kaikki.org-dictionary-Spanish.jsonl.gz | grep -i last-modified
   curl -sIL https://kaikki.org/eswiktionary/raw-wiktextract-data.jsonl.gz | grep -i last-modified
   ```

   If neither is newer than the dates in the last line of the log below,
   there is nothing to rebuild for: go to step 6.

2. **Get fresh copies.** The builder reuses whatever is in `data/`, however
   old, so delete the two Wiktionary files first:

   ```sh
   ./scripts/fetch-content-db.sh     # the version to compare with
   rm -f data/kaikki-spanish.jsonl.gz data/kaikki-eswiktionary.jsonl.gz
   ```

3. **Make a trial build**, about eight minutes. It changes nothing in the
   repository:

   ```sh
   cargo run --release -p tilde-pipeline -- --out /tmp/content.db
   ```

4. **Read what changed.** The build ends with a report on the word list and
   the English glosses. It says nothing about the Spanish definitions, so
   list those too, commonest words first:

   ```sh
   sqlite3 -readonly src-tauri/resources/content.db "
     ATTACH '/tmp/content.db' AS new;
     SELECT n.lemma, o.gloss_es, n.gloss_es
       FROM words o JOIN new.words n USING (lemma)
      WHERE n.gloss_es IS NOT o.gloss_es ORDER BY n.rank"
   ```

   It is worth a rebuild when common words gained a better meaning or a
   missing one. It is not when the changes are only rare words or
   rewording. Look hard at the words that *left*: a player's cards for them
   are kept but no longer shown. An `ERROR` about a word's id means stop.

5. **If it is worth it**, build for real, test, publish, and commit the two
   files that change. `scripts/check.sh` comes after publishing: before, it
   would swap the new database for the one the pin still names.

   ```sh
   cargo run --release -p tilde-pipeline
   cargo test --workspace
   ./scripts/publish-content-db.sh   # needs `gh`, signed in
   git add src-tauri/resources/content.db.pin crates/tilde-pipeline/curation/word_ids.tsv
   ```

6. **Add a line below either way**, so the next person knows when it was last
   looked at.

| Date | Wiktionary file | Wikcionario file | Outcome |
| --- | --- | --- | --- |
| 2026-11-11 | 2026-10-30 | not noted | Built the current version, `content-db-c49f992f8158` |
| 2026-12-30 | 2026-10-30, unchanged | 2026-12-18 | Not rebuilt: only 35 Spanish definitions would change |

**If the Wiktionary download fails**, the file has probably been taken down:
[kaikki.org](https://kaikki.org/dictionary/Spanish/) marks it as deprecated
and due to be removed. The pipeline then has to read the raw data instead
([rawdata.html](https://kaikki.org/dictionary/rawdata.html)), which covers
every language and is about 3 GB.
