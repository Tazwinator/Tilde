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
   cargo run --release -p tilde-pipeline -- --refresh --out /tmp/content.db --unread /tmp/unread
   ```

   Later trial builds, after a change to a curation file, take a minute:
   leave out `--refresh`.

3. **Read what changed.** The build ends with a report on the word list, the
   English glosses, and the meanings and definitions that read oddly. It
   doesn't say which Spanish definitions changed, so list those too,
   commonest words first:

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

   A build that stops has written nothing, and says why:

   - **"what was mended once is wrong again"**: the new sources bring back a
     fault that `curation/promises.tsv` rules out. Mend it in the curation file that
     [the table](ARCHITECTURE.md#where-common-changes-go) names.
   - **"changes the id of published words"**: `curation/word_ids.tsv` was
     damaged, or a word renamed without what its header asks for. New sources
     never cause it.
   - **A word that went nowhere**, or a quoted sentence that is gone: the
     message says which, and where to put it.
   - **Hardly anything in a source**: it changed its layout, or came half.
   - **"nobody has read these"** or **"no source for these meanings"**: what is
     new or changed has to be read by two first. Add `--unread /tmp/unread` to
     the trial build; [WORD_CHECK.md](WORD_CHECK.md) has the steps. New sentences
     that nobody read don't stop a build: they are left out.

4. **Play a few lessons with it**, in a profile of its own (`HOME`, as in
   [STATUS.md](STATUS.md#testing-the-real-app-without-a-screen)): a trial
   build makes up ids for new words, and progress with them would end up with
   other words. What reads well in a table can still be a
   poor first example. STATUS.md lists the checks that
   [find most problems](STATUS.md#finding-data-problems). Whatever you mend gets a row in
   `curation/promises.tsv` too.

5. **If it is worth it**, build for real, test, publish both the database and
   the saved copies, and commit the three files that change. Until it is
   published the checks run with your rebuild, and say so.

   ```sh
   cargo run --release -p tilde-pipeline
   ./scripts/check.sh
   ./scripts/publish-sources.sh      # both need `gh`, signed in
   ./scripts/publish-content-db.sh
   git add src-tauri/resources/content.db.pin crates/tilde-pipeline/sources.tsv crates/tilde-pipeline/curation/word_ids.tsv
   ```

   With `CONTENT_DB_REPO=owner/name` the scripts publish to another repository,
   and the pipeline downloads from that one.

   If `every_question_is_a_sentence_of_the_dictionary` fails, Tatoeba has
   changed a sentence that a grammar lesson asks about. The message says
   which: put its new text in the file in `crates/tilde-app/lessons/`, or take
   the question out.

6. **Add a line below either way**, so the next person knows when it was last
   looked at.

| Date | Wiktionary file | Wikcionario file | Outcome |
| --- | --- | --- | --- |
| 2026-11-11 | 2026-10-30 | not noted | Built `content-db-c49f992f8158` |
| 2026-12-30 | 2026-10-30, unchanged | 2026-12-18 | Rebuilt with everything the sources have: YouTube word counts, Tatoeba as of 2026-12-26, genders, pronunciation, synonyms and phrases |
| 2026-12-31 | not looked at | not looked at | Rebuilt from the same sources, with the rude words, sentences and set phrases marked for the 18+ sessions, and without the example sentences that are only horrific |
| 2027-01-01 | 2026-10-30, unchanged | 2026-12-18, unchanged | Rebuilt from the same sources, which had nothing newer: the words, meanings, articles, definitions, phrases and example sentences that the review of December 2026 found wrong or missing. Never published: the next one took its place |
| 2027-01-02 | 2026-10-30, unchanged | 2026-12-18, unchanged | The same with everything in it read by two, and a source behind every meaning written by hand ([WORD_CHECK.md](WORD_CHECK.md)) |
