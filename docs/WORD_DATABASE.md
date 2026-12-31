# The word database

`src-tauri/resources/content.db` holds every word, meaning, conjugation and
example sentence Tilde teaches. It is built from open data and from Tilde's
own corrections.

![Film and YouTube subtitles, Wiktionary, Tatoeba and Tilde's own fixes are built into content.db, which is kept on a release page instead of inside git](content-db.svg)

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

## What it is built from

The sites the data comes from replace their files in place, and drop some:
the Spanish file of the English Wiktionary, which the builder read until
December 2026, is marked for removal. So a build never reads the sites. It
reads saved copies, one file per source with only the Spanish in it, 150 MB
together. They are on a release of their own, and
`crates/tilde-pipeline/sources.tsv` names it and pins each file by its
sha256. The builder downloads those missing from `data/`.

| Source | What for | Changes? |
| --- | --- | --- |
| English Wiktionary, by [kaikki.org](https://kaikki.org/dictionary/rawdata.html) | Meanings, forms, genders, pronunciation, synonyms, phrases | Yes, but it can stand still for months |
| Wikcionario, by kaikki.org | Spanish definitions | Yes, more often |
| [Tatoeba](https://tatoeba.org/en/downloads) | Example sentences | Every week, by a little |
| [FrequencyWords](https://github.com/hermitdave/FrequencyWords) | How common words are in films | Not since 2018 |
| [TUBELEX](https://github.com/naist-nlp/tubelex) | How common words are on YouTube | Hardly ever |

What was considered and left out is in [STATUS.md](STATUS.md#decisions-and-the-reason-for-each).

## Every couple of weeks: is a rebuild worth it?

1. **See whether anything has moved**, without downloading it:

   ```sh
   cargo run --release -p tilde-pipeline -- --check
   ```

   Tatoeba says "NEWER" every week. On its own that is worth a rebuild
   about twice a year. If neither Wiktionary has moved, go to step 6.

2. **Get fresh copies and make a trial build.** This downloads about 3.5 GB,
   nearly all of it the Wiktionary file that covers every language, and
   needs that much disk. It rewrites `sources.tsv`; the database goes only
   where `--out` says.

   ```sh
   ./scripts/fetch-content-db.sh     # the version to compare with
   rm -rf data/upstream              # what the last refresh downloaded
   cargo run --release -p tilde-pipeline -- --refresh --out /tmp/content.db
   ```

   Later trial builds, after a change to a curation file, take a minute:
   leave out `--refresh`.

3. **Read what changed.** The build ends with a report on the word list and
   the English glosses. It says nothing about the Spanish definitions, so
   list those too, commonest words first:

   ```sh
   sqlite3 -readonly src-tauri/resources/content.db "
     ATTACH '/tmp/content.db' AS new;
     SELECT n.lemma, o.gloss_es, n.gloss_es
       FROM words o JOIN new.words n USING (lemma)
      WHERE n.gloss_es IS NOT o.gloss_es ORDER BY n.rank"
   ```

   It is worth a rebuild when common words gained a better meaning, a
   missing one or a better example. It is not when the changes are only
   rare words or rewording: then `git checkout crates/tilde-pipeline/sources.tsv`
   and go to step 6. Look hard at the words that *left*: a player's cards
   for them are kept but no longer shown. The report also says how many
   sentences each word of `curation/unfit.tsv` kept out, and which lines of
   the curation files no longer find anything.

   A build that stops with "changes the id of published words" has written
   nothing: `curation/word_ids.tsv` was damaged, or a word renamed without
   what its header asks for. New sources never cause it.

4. **Play a few lessons with it.** What reads well in a table can still be a
   poor first example. [STATUS.md](STATUS.md#finding-data-problems) lists
   the checks that find most problems.

5. **If it is worth it**, build for real, test, publish both the database and
   the saved copies, and commit the three files that change.
   `scripts/check.sh` comes after publishing: before, it would swap the new
   database for the one the pin still names.

   ```sh
   cargo run --release -p tilde-pipeline
   cargo test --workspace
   ./scripts/publish-sources.sh      # both need `gh`, signed in
   ./scripts/publish-content-db.sh
   git add src-tauri/resources/content.db.pin crates/tilde-pipeline/sources.tsv crates/tilde-pipeline/curation/word_ids.tsv
   ```

   If `every_question_is_a_sentence_of_the_dictionary` fails, Tatoeba has
   changed or dropped a sentence that a grammar lesson asks about. The
   message says which: put its new text in the file in
   `crates/tilde-app/lessons/`, or take the question out.

6. **Add a line below either way**, so the next person knows when it was last
   looked at.

| Date | Wiktionary file | Wikcionario file | Outcome |
| --- | --- | --- | --- |
| 2026-11-11 | 2026-10-30 | not noted | Built `content-db-c49f992f8158` |
| 2026-12-30 | 2026-10-30, unchanged | 2026-12-18 | Rebuilt with everything the sources have: YouTube word counts, Tatoeba as of 2026-12-26, genders, pronunciation, synonyms and phrases |
| 2026-12-31 | not looked at | not looked at | Rebuilt from the same sources, with the rude words, sentences and set phrases marked for the 18+ sessions, and without the example sentences that are only horrific |
