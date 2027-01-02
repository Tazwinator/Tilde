# Architecture

How Tilde is put together: what runs where, where data lives, and the rules
the code keeps. Read this before a change that crosses a module boundary.
For building and running, see the [README](../README.md).

## The shape of it

Tilde is one app in two shells, both written in Rust, over one web UI (SvelteKit
and Svelte 5). On a desktop a [Tauri 2](https://tauri.app/) shell shows the UI in
the system webview, and the two talk only through Tauri commands. The web shell
serves the UI to a browser, and takes the same commands over HTTP. Neither needs
the internet to play: the dictionary, the example sentences and the voice are all
on disk. The one thing that leaves the machine is a message to the player's
phone if their progress or its backups are in trouble, when the web shell is told
of an ntfy server ([SERVER.md](SERVER.md#messages-to-your-phone)).

```
 ┌───────────────────────── webview ─────────────────────────┐
 │  SvelteKit SPA (src/)                                     │
 │  routes: home, play, sidecar, explore, grammar, stories,  │
 │          life, sentences, stats, placement, settings      │
 │  lib/api.ts ── typed invoke() wrapper, 30 s timeout       │
 └────────────────────────────┬──────────────────────────────┘
          Tauri commands (JSON), or POST /api/<command> (JSON)
          via src-tauri (desktop) or crates/tilde-server (web)
 ┌────────────────────────────▼──────────────────────────────┐
 │  Rust app (crates/tilde-app/src)                          │
 │  lib.rs      commands, AppState, startup helpers          │
 │  session/    round generation, scoring, badges            │
 │  deck.rs     FSRS scheduling      content.rs  word lookup │
 │  reading.rs  readable sentences   tenses.rs   verb tenses │
 │  lessons.rs  grammar lessons      (texts in lessons/)     │
 │  stories.rs  mini stories         life/  Spanish away     │
 │  own.rs, ear.rs  their own words         from the screen  │
 │  topics.rs   topics to pick       (word lists in topics/) │
 │  progress.rs what the player can do, and what has stuck   │
 │  gifts.rs    what each level brings                       │
 │  adults.rs   what is only for adults  (notes: adults.txt) │
 │  db.rs       user DB + migrations backup.rs   zip backups │
 │  tts.rs      Piper / espeak-ng, wav cache                 │
 │  hearing/, said.rs  what was understood of a recording    │
 └──────┬──────────────────────┬─────────────────────┬───────┘
        │ read-only            │ read-write          │ child process
  content.db              tilde_user.db         piper or espeak-ng
  (words, forms,          (cards, reviews,      (optional; rounds
   conjugations,           events, badges,       work silently
   sentences)              mined, settings)      without them)
        ▲
        │ built offline by crates/tilde-pipeline from open data
```

## Repository map

| Path | What it is |
| --- | --- |
| `src/` | The UI: SvelteKit in SPA mode (`adapter-static`, `ssr = false`) |
| `src-tauri/` | The desktop shell (`tilde`): the window, and a Tauri command wrapping each `tilde-app` command |
| `crates/tilde-app/` | The app itself, with no window: commands, state, the user database, speech, backups |
| `crates/tilde-app/stories/` | The mini stories, a text file each |
| `crates/tilde-app/life/` | The missions and the party pieces, a text file for each kind |
| `crates/tilde-app/topics/` | The words of the topics, a text file each |
| `crates/tilde-app/situations.txt` | The everyday situations a player can have the words for, with a few sentences each |
| `crates/tilde-app/gifts.txt` | What each new level brings: an expression used in Spain |
| `crates/tilde-app/adults.txt` | What to know about each word that is only for adults: how strong it is, who says it, who a slur hurts |
| `crates/tilde-server/` | The web shell: serves the built UI and the same commands over HTTP (see [SERVER.md](SERVER.md)) |
| `docs/pictures/` | The README's pictures. What they say about the rules is checked by `crates/tilde-app/src/session/tests/readme.rs` |
| `docs/archive/` | Documents that are out of date and still good to look things up in; its README says how to add one |
| `CLAUDE.md` | Five questions to ask of every change, and why |
| `deploy/` | Installs the web shell on a Debian server and keeps it up to date |
| `Dockerfile` | The web shell as an image, to run by hand |
| `scripts/check.sh` | Every CI check, on your machine |
| `scripts/check-advisories.sh`, `deny.toml` | Known security holes in the packages, and which are let through and why |
| `src-tauri/resources/content.db` | The word database, bundled; a release asset, not in git |
| `src-tauri/resources/content.db.pin` | Which release holds this commit's `content.db`, and its sha256 |
| `crates/tilde-core/` | Shared types (the wire format), XP levels, badges, the search key, subtitle parsing |
| `crates/tilde-pipeline/` | Builds `content.db` from open data; not shipped |
| `crates/tilde-pipeline/curation/` | Hand-made corrections fed into the pipeline, and the registry of word ids |
| `crates/tilde-pipeline/sources.tsv` | Which release holds the source data a build reads, and the sha256 of each file |
| `scripts/setup-tts.sh` | Installs Piper and the Castilian voice (pinned, checksummed) |
| `scripts/setup-hearing.sh` | Installs the speech recogniser and its Spanish model for the web server, the same way |
| `scripts/fetch-content-db.sh` | Downloads the pinned `content.db` and checks it |
| `scripts/publish-content-db.sh` | Uploads a rebuilt `content.db` as a release and updates the pin |
| `scripts/publish-sources.sh` | Uploads the snapshots `crates/tilde-pipeline/sources.tsv` pins, as a release |
| `tests/` | Frontend unit tests (`node --test`) |
| `tests/browser/` | The robot player: Tilde in a real browser (Playwright) |
| `.github/workflows/ci.yml` | CI: checks, tests, clippy, formatting, and an install as a server |

## Runtime

### State and threads

All app state is one `AppState` (`crates/tilde-app/src/lib.rs`), managed by
Tauri in the desktop app and shared by the request handlers in the server:

- `content`: the open `content.db` (`ContentDb`), behind a mutex.
- `user`: the open `tilde_user.db` connection, behind a mutex.
- `tts`: the speech engines, shared (`Arc`) with background threads.
- `hearing`: the speech recogniser's process, if there is one. Off in the
  desktop app.
- `sessions`: sessions in progress, by id, in memory only.
- `finished`: the summaries of the last few sessions that ended, for a page
  that didn't hear its own.
- `keeper`: writes the automatic backups on a thread of its own, and knows
  why the latest one failed, if it did (`keeper.rs`).
- `app_dir`: the per-user data directory.

Every command is a plain blocking function over `&AppState`. The desktop
shell wraps each as `#[tauri::command(async)]`, so it runs on Tauri's
thread pool; the server runs it with `spawn_blocking`. A slow command
(speech, a large subtitle file, a backup) never blocks the window or other
requests. Two rules keep this safe:

- **Lock order is backup folder → sessions → user → content.** A command
  that needs more than one lock takes them in that order. The first is
  `Keeper::turn`, the right to write into the backup folder: waiting for it
  takes as long as the drive does, so it is asked for before anything else
  is locked. Helpers take `&Connection` rather than `&AppState`, because
  `std::sync::Mutex` deadlocks if the same thread locks it twice.
- **Locks are taken with `.locked()`**, which recovers a poisoned mutex. A
  command that panics mid-way (SQLite rolls its statement back) must not
  take every later command down with it.

### Startup

`run()` registers the single-instance plugin first: a second launch brings
the window of the Tilde already running forward and ends there. Setup then
resolves the app data directory, and:

1. Takes `tilde.lock` in that directory (`lock_instance`). The plugin works
   over the session bus; the lock file is the backstop where there is none.
   If another Tilde holds it, a native dialog says so and the app exits.
2. Opens `content.db`, and checks the whole file (`PRAGMA quick_check`) and its
   schema version. If it is missing, damaged or made for another Tilde, a
   native dialog says which and that reinstalling fixes it, and the app exits.
3. Opens `tilde_user.db` with `recovery::open_progress`. `db::find` checks
   the whole file (`PRAGMA quick_check`) before it migrates it. If the file is
   damaged, this computer's newest backup that can be read takes its place,
   and the damaged one is kept as `tilde_user.db.damaged-<time>`. A file that
   is gone, or empty, is the same if there are signs that it was there: this
   computer has made backups, or there are some in Tilde's own folder. If
   not, it is a first start.
   - The new file is made whole beside the old one, `notice.json` says what is
     about to happen, and only then is anything moved. So the power can go
     at any step, and the next start goes on from there. A test cuts it at
     each one.
   - `notice.json` also tells the player, on whatever screen comes up
     (`RecoveryNotice.svelte`), until they say that they have read it, and on
     a server their phone.
   - A file is set aside only on proof of damage. One from a newer Tilde is
     refused with a message and left as it is, and so is one that can't be
     opened or written to: a check that couldn't run proves nothing.
   - Before a new Tilde changes the schema (`db::migrate`), a copy of the
     progress as it was goes to the backups (`backup::before_update`). If it
     can't be written, nothing is changed and Tilde doesn't start.
   - Recovery recovers nothing if this computer's newest backup is one made
     before a reset or a restore. The player's last act was deliberate, and
     undoing it is theirs to choose in Settings; they start fresh and are told
     so. If a backup can't be unpacked because of the disk, Tilde doesn't
     start: a full disk is no reason to begin with nothing.
   - What a new word database or an older Tilde left to be done is done then
     (`settle`): progress with words that became part of another goes over to
     it ([Word ids](#contentdb-what-there-is-to-learn)), and a pile of reviews
     is [spread out](#scheduling-and-progression). A restored backup is
     settled too.
4. Discovers the speech engines (`Tts::discover`).
5. In the background (`AppState::tidy_up`), deletes the temporary files a
   killed run left behind (`backup::sweep_stale`): in the data directory, the
   audio cache and the backup folder, by exact name, and only those over an
   hour old. Then it makes the backup that the last run owed, if what was
   played isn't in one. Also in the background, `AppState::warm_up` reads what every example sentence takes
   to be understood (about half a second), which the first session would
   otherwise wait for.

Both shells call `AppState::close` as the last thing they do, when the window
is closed or systemd stops the server: a session left halfway is finished,
what is owed is backed up, and the log that SQLite keeps beside the progress
goes into the file.

### Commands

The UI sees only these commands, all in `lib.rs` and wrapped in
`src/lib/api.ts`:

| Area | Commands |
| --- | --- |
| Profile and settings | `profile_get`, `settings_get`, `settings_set`, `badges_list` |
| Play | `session_start`, `round_submit`, `round_undo`, `session_finish` |
| What the player can do | `progress_get`, `progress_words`, `gifts_list` |
| Unfair questions | `disputed_list`, `disputed_remove` |
| Verb tenses | `tenses_list`, `tense_open`, `tense_check_start` |
| Grammar lessons | `lessons_list`, `lesson_get`, `lesson_start` |
| Stories | `stories_list`, `story_get`, `story_finish` |
| Missions | `missions_get`, `mission_pick`, `missions_rest`, `missions_places`, `mission_done`, `said_note`, `said_remove` |
| Party pieces | `pieces_list`, `piece_save`, `piece_delete`, `piece_rehearsed`, `piece_performed` |
| Placement | `placement_status`, `placement_start`, `placement_submit` |
| Words | `word_search`, `phrase_search`, `word_detail`, `word_mark_known`, `word_reset` |
| Their own words | `own_list`, `own_lookup`, `own_add_word`, `own_add_text`, `own_edit_text`, `own_remove` |
| Topics | `topics_list`, `topics_choose`, `topic_get`, `topic_set_word`, `topic_create`, `topic_rename`, `topic_delete` |
| Speech | `tts_speak`, `tts_info` |
| What the player says | `hearing_wake`, `hearing_listen` |
| Sentence mining | `srt_import`, `sentences_list`, `sentence_add_to_deck` |
| Stats and credits | `stats_get`, `content_credits` |
| Backups | `backup_folder`, `backup_folder_set`, `backup_export`, `backup_import`, `backup_restore`, `progress_reset` |
| What happened while Tilde was closed | `notice_get`, `notice_seen` |

Their argument and result types live in `crates/tilde-core/src/types.rs`
(serde, camelCase on the wire) and are mirrored by hand in
`src/lib/contract.ts`. Two tests read `contract.ts` and fail if the two
drift apart: `round_wire_format_matches_contract_ts` for the `Round`
variants, and `stats_word_and_sentence_wire_formats_match_contract_ts` for
`Progress`, `WordHit`, `SentencePage`, `StatsData`, `SessionSummary`, `TenseList`,
`Story`, `Disputed`, `RoundFeedback`, `BackupFolder`, `Notice` and the like.

Where there is nothing to say yet, the wire says `null` and not a zero that
would read as an answer: `StatsData.accuracyAllTime` is null until a round
has been answered.

A command that can fail to save returns a `Result`. Its error is a sentence
in Spanish for the player, which the UI shows as it is: `db::user_error`
words a failed write to the progress, and `backup.rs` a failed backup.

**An answer can get lost on the way back, and then the page asks again.** It
must not count twice. `round_submit`, `round_undo` and `session_finish` know
by themselves what they have done before, and say the same again. For every
other command that saves something the server sees to it: the page gives each
question a name (`Idempotency-Key`), keeps it if no answer comes
(`src/lib/http.ts`), and the server remembers what it answered to the last 32
(`Answered`). So what is sent again has to be word for word the same.

## Data

### `content.db`: what there is to learn

Read-only, and opened with SQLite's `immutable=1` (`sqlite_file_uri` writes
the path as a URI, a Windows path included). It is built by the pipeline,
kept on a release page and bundled as a Tauri resource. Its schema version
(`version` in `meta`) has to be the one that this Tilde reads,
`tilde_core::CONTENT_VERSION`; any other file is refused.

| Table | Holds |
| --- | --- |
| `words` | One row per lemma: its `id`, its frequency `rank` (1 = most common), `lemma_key` (the lemma as a search is matched against it), `pos`, `gloss_en`, `gloss_es`, for a noun its `gender` and the `article` it is learned with ("el agua" is feminine), the pronunciation in Spain (`ipa`), and the flags `homograph` (written like a form of another word, which it mostly is: *era*), `region` (`latam`: used only outside Spain) and `register` (`vulgar`, or `slur` for an insult to a group of people): what has one is only for [adults](#what-is-only-for-adults) |
| `forms` | Every written form and the lemma it belongs to, with a tag (`plural`, `participio`, `tense\|person`) |
| `form_keys` | The search key of every form that has an accent or an ñ, so that a search typed without them finds its word |
| `conjugations` | Verb tables from Wiktionary: `(word_id, tense, person) → form` |
| `sentences`, `sentence_links` | Es–en pairs, with where each is from and who wrote the Spanish and the English, and the words each one is an example of. Ids run from the easiest sentence to the hardest. A link records the token that is the word (`form`) and whether the English shows the word's gloss (`quality` 0 when it does). A sentence that only the 18+ sessions may show has a `register` of `vulgar` |
| `synonyms` | Words that mean the same, each under the part of the gloss it shares (*pasar* is *ocurrir* in "to happen" only) |
| `phrases`, `phrase_words` | Set phrases (*echar de menos*) with an example and whose it is, and the words each is shown with. `register` is as in `sentences` |
| `merged` | The ids of words that became part of another (*nuestras*, *fué*), and of which |
| `meta` | Schema version, build time, counts, attribution text and the sha256 of each source and of the curation files |

**Word ids.** A word's `id` is not its rank. It is the same in every build
of the database (see [the pipeline](#the-content-pipeline)), because the
player's cards are keyed by it. A rebuild can find that a word is really part
of another, as *nuestras* is of *nuestro*. Then `merged` names both, and
`moved.rs` hands over what the player has: the answers, the card (unless the
other word has one that was asked about), what they typed in and the sentences
they mined. It does the same for a set phrase that got another wording (`REWORDED`).
A rebuild can also drop a word altogether. Its card then stays in the user
database, untouched, and works again if the word returns; meanwhile it is
neither served, counted nor reset. `ContentDb`
reads the set of ids once (`word_ids`), and whatever feeds sessions and
numbers in `deck.rs` takes that set and filters by it. The words that are only
for adults are not in it: they are in a set of their own (`adult_ids`).

`content.rs` wraps the queries:

- **Search** (`search`) tidies the query (`as_asked`: punctuation and extra
  spaces out, pasted accents made one with their letters), folds it with
  `tilde_core::search_key` (lowercase, no accents, ñ as n) and looks for it in
  `lemma_key`, in `forms` and `form_keys`, and in the English gloss. "la casa"
  is looked for as it is, and then without its article. Results come in tiers:
  the word as typed, the word without its accents, a word the query is a
  form of, a word that starts with it, a gloss that has it as a whole word,
  then anything that merely contains it. Within a tier the commoner word
  comes first, except that among the words the query is a form of, those
  that have it as typed come before those that have it with other accents.
- **What may be taught.** One SQL condition, `TEACHABLE`, says which words
  may be introduced, placed by or offered as wrong answers: those with a
  gloss that have neither a `register` nor a `region`. `new_candidates`
  gives the commonest of them that the player has no card for.
  `TEACHABLE_TO_ADULTS` is the same for the words of the
  [sessions for adults](#what-is-only-for-adults).
- **Wrong answers.** `distractor_candidates` gives teachable words with no
  meaning in common with the answer, its own part of speech first, the
  nearest in frequency first. `similar_words` keeps to the answer's part of
  speech, for the cloze.
- **Example sentences** (`sentences_for_word`) are those of 15 to 140
  characters. Each comes with the token that is the word. Those whose
  English shows the word's gloss come first, and among them the easiest.
  Explorar lists these; sessions take theirs from the reading index.
- **What a sentence takes** (`reading`) is a `ReadingIndex`: for every token
  of every sentence, the words and tenses it can be. It is built once per run
  and kept (about 10 MB). See [below](#which-sentences-are-shown).
- **Set phrases** (`phrases_of`, `search_phrases`) are listed with their
  words in Explorar, and found by a search of more than one word.
- **Whose an example is** (`credit`) comes with it, for Explorar to show.
- **`FormIndex`** maps a written form back to one word, for sentence
  mining. A form that is itself a headword is that word, unless the word is a
  `homograph`: *era* in a subtitle is *ser*, not an age. Otherwise it goes
  to a teachable word that has it in its tables, and not only as an
  imperative; among those, to the commonest. An exact spelling wins over
  the accent-free fallback. The index is built on each call (about 0.2 s in
  a release build) rather than kept in memory.

### `tilde_user.db`: the player's progress

Lives in the app data directory, in WAL mode with foreign keys on. All
progress is in this one file, which is why backups are simple.

| Table | Holds |
| --- | --- |
| `cards` | FSRS state per word the player has met: stability, difficulty, due time, reps, lapses |
| `items` | The same FSRS state for what is learned apart from words, by `kind` and `key`. The verb tenses (`tense`, by the key in `tenses.rs`), the genders of nouns (`gender`, by the word's id), set phrases and the player's own texts (`phrase`, by the phrase itself, never by `phrases.id`, which every rebuild of the word database hands out anew) and what the grammar lessons teach (`grammar`, by the name of the point in the lesson's file) |
| `reviews` | Every grade a word was given, with what was answered (`given`), for history and stats |
| `events` | One row per session, per story read to its end, per mission said and per party piece rehearsed or performed: XP, seconds played, kind. Total XP is `SUM(xp)`; `PRACTICE` in `lib.rs` says which kinds are time spent on Spanish |
| `round_log` | One row per round submitted, for per-skill badges and stats |
| `finished` | What the player got through, a row each time, by `kind` and `id`. A row of kind `tense` means that tense is open, with the share answered right if a check or a lesson opened it. One of kind `lesson` means that lesson is finished. One of kind `story` is a story read to its end, with the share of its questions answered right at once. One of kind `piece` is a party piece rehearsed from its first line to its last, with how much of it was done without help (0, 0.5 or 1), and one of kind `piece_performed` is one performed for somebody |
| `said` | What the player told Tilde they had said to somebody, a row each time: the mission, its text as it was then, how it went, and their note |
| `pieces` | Party pieces of the player's own: a title, and the lines as JSON |
| `disputed` | Questions the player found unfair: the round as JSON without its audio, what was answered, and why |
| `own` | What the player typed in ("Mis palabras"), and when: a word of the dictionary (`word_id`, with what they typed in `es`), or a text of their own (`es`) with its meaning (`en`), which may be missing. How well they know it is in `cards` or `items` |
| `badges` | Earned badges and when |
| `mined`, `mined_words` | Sentences imported from subtitles, and the words each was matched to at import. `mined_words` is a record: nothing reads it back |
| `settings` | Key/value: definition language, session length, sound, whether sessions ask for sentences aloud, whether Home brings up missions, how fast Tilde speaks, the mission shown and the places left out, the placement result and the rank it cut at, and which topics are on and what the player changed in them (`topics`, as JSON) |

**Migrations.** `db::MIGRATIONS` is an append-only list of SQL steps.
`PRAGMA user_version` records how many have run. Today there are five: the
schema, a data fix that takes "Termina tu primera sesión" back from a
player who was given it for the placement quiz alone, the tables `items`,
`finished` and `disputed` with `reviews.given`, the tables `said` and
`pieces`, and the table `own`. `db::TABLES` says
which version brought each table: a backup is checked against the tables of
its own version, not of the newest. `db::migrate` runs
the steps a database has not had in one transaction, and refuses a database
from a newer Tilde rather than guessing. To change the schema, append a
step: never edit or reorder an old one.

**Writes.** A command that writes more than one row runs its writes
through `db::in_transaction`: one `IMMEDIATE` transaction, so all of them
are saved or, on any error, none. While it runs, nothing else can be
committed on the connection. A full disk or an I/O error makes SQLite end
the transaction by itself, and without that guard whatever the command
wrote next would be saved on its own. So nothing that commits by itself
(`VACUUM`, a nested `BEGIN`) may run inside it.

## How a session works

1. **`session_start`** calls `session::generate`, which builds every round
   up front from the deck and the content DB:
   - `gen_mixed` (Quick, Standard, Deep) mixes due reviews, new words (each
     an intro card followed by a first quiz), games, conjugation drills and
     match rounds. The intro blocks come first; the rest is shuffled. A word
     that the player has met is asked about once: up to half of those that are
     due on a card to turn over, the others in a game. Each
     word gets a game that it is ready for (`ladder.rs`), of the kind that
     has come up least so far, and less often multiple choice the better it
     has stuck (`Mix`). One game in four is about an article
     or a set phrase instead, once there are any to ask about.
   - `gen_reviews` (Solo repaso) serves only what is due: words, as review
     cards, and the player's own texts.
   - `gen_sidecar` serves choice, listening and dictation
     rounds on words that have a card. With no cards it has no rounds, and
     the page says to play a session first.
   - `gen_articles_phrases` ("El, la y frases") asks twelve questions about
     articles and set phrases, up to three phrases in it new.
   - `tricky::rounds` ("Palabras difíciles") goes over up to ten words the
     player keeps missing: a few cards, a question about each of those
     words, the next few, and at the end each word once more in another way.
     A word that has stuck before is asked to be picked once and written once.
   - `adults::rounds` ("Tacos y palabrotas") is about what is only for adults,
     and nothing else is: see [below](#what-is-only-for-adults).
   - `gen_speaking` (Hablar) is eight sentences to say aloud: up to four of
     the player's own, and the rest on the words they know best. Without a
     speech engine it has no rounds.

   The page says whether it can record (`can_record`): an ordinary session
   has nothing to say aloud unless it can. It also drops the sessions nobody
   has answered for six hours (`session::STALE_S`): ones whose page went away
   without finishing them.

   **`tense_check_start`** starts the check of a verb tense: five
   conjugation rounds that grade nothing (`session::tense_check`). To the
   rest of the app it is a quick session; `session_finish` opens the tense
   if at most one answer was wrong. **`lesson_start`** starts the ten
   questions of a grammar lesson in the same way, but those are graded.

2. **Audio** in generated rounds is cache-only, so generation never waits
   for a speech engine. Texts that aren't cached yet are synthesised in
   play order on a background thread, and a round asks `tts_speak` for
   anything still missing.

3. **`round_submit`** grades one round:
   - It finds the round by index and id. A repeat gets the feedback it got
     the first time, and changes nothing. A session that isn't open any more
     (Tilde has restarted, or other progress was restored) is an error, and
     the page ends the session there (`SESSION_GONE` in `src/lib/errors.ts`).
   - Everything it writes is one transaction (`grade_round`). If that
     fails, nothing is saved, the session in memory is put back as it was
     (`Session::mark` and `rewind`), and the page sends the answer again.
   - What a round grades is kept beside it (`session::Grades`): nothing,
     one `deck::Subject` (a word, or a row of `items`), or each pair of a
     match round on its own, so that one slip doesn't fail all four.
     `deck::grade` schedules any subject with FSRS.
   - The grade is right or wrong, or on a review card the one the player
     gave (`RoundResult.quality`). Two rounds are fairer than that
     (`grade_of`): a dictation grades its word by whether that word was
     written (`RoundResult.wordCorrect`), whatever became of the rest of the
     sentence, and tiles in the wrong order leave the word as it was.
   - An intro round creates the word's card only now that it has been seen.
     A session abandoned before then leaves no half-met words behind. If
     the player answers the card with "Ya me la sé" (`quality` 4), the word
     is saved as known instead (`deck::mark_known`).
   - An intro card is shown, not answered (`session::is_answered`): it
     counts in neither the session's rounds, its accuracy nor the combo, and
     earns no XP. Neither is a sentence said aloud, but taking part earns
     what a right answer does without a combo.
   - The session's length is the time spent on its rounds: each round
     reports its `duration_ms`, and at most two minutes of it count
     (`session::ROUND_MS_CAP`), so a window left open is not play.
   - It scores XP and combo, upserts the session's `events` row and writes
     to `round_log`. XP is kept per round, so quitting mid-session loses
     nothing.
   - Level-ups compare total XP before and after the round.

4. **`round_undo`** takes back the miss just shown ("No ha sido culpa mía").
   - The session keeps what that takes (`session::Miss`) until the next
     answer or the end, so only the last round can be undone, and no grade
     that came after it is ever overwritten.
   - The word's card, its `reviews` row and the round's `round_log` row go
     back to what they were, and so do the accuracy and the combo. The XP
     and the time stay. A card that has changed since is left alone.
   - A match round is forgiven the missed pairs only; the others were
     answered. With a single slip it counted as right, and still does.
   - The round can't be answered again. The undo can be sent again with a
     reason: "my answer is right too" and "I couldn't hear it" put the
     question in `disputed`, a slip of the finger stores nothing.

5. **`session_finish`** checks badges, opens what the session was for and
   returns the summary, all in one transaction. If it can't be saved the
   session stays open, to be finished again. If the
   player got through at least one round, an intro card included, it also
   has an automatic backup made. The UI calls it when the last round is
   answered, when the player leaves, and at once for a session that
   arrives with no rounds.

**An answer that doesn't arrive waits** (`src/lib/outbox.ts`). Answers, undos
and the finish go through one queue for the whole app, in order, one at a
time. What fails is sent again after a pause, or as soon as the next answer
is given, until Tilde has it. Meanwhile the player plays on: nobody waits
more than five seconds for a reply, and the score follows when it comes. A
strip above the page says how many answers aren't saved and why
(`Unsent.svelte`), and the end of the session waits for them ("Guardando tu
sesión…") before it shows the summary. Answers still waiting when the page is
closed are kept in the browser's storage and sent the next time. They are
lost only with their session, when Tilde restarts before they arrive, and
then the screen says how many.

**Answer checking** for typed answers is in the UI (`src/lib/grading.ts`).
An answer is right, wrong or a *slip*: right but for an accent, or for an "n"
where an "ñ" belongs, as an English keyboard writes it. A slip counts as right,
and the round stays up to show how the word is spelled. The one exception is a
verb form that an accent or an "ñ" makes another form of that verb: the round
brings those along (`Conjugation.twins`, "hablo" for "habló"), and they are
wrong. An "ñ" typed for an "n" is wrong too: nobody types one by accident. An
article before a word and a pronoun before a verb form are fine. `graded_as` in `session/rounds.rs` is the Rust
twin of its `norm`, used to deal build tiles: a change to one is a change
to both.

### What gets taught, and when

- **New words** come by frequency (`session/teach.rs`): starting from the
  commonest each time leaves no gap between the words a player knows and the
  ones they are taught. Two things change the order a little. Of the forty
  commonest without a card, the first that has a sentence the player can
  read goes first. And every third is a noun or an adjective, or the first
  weeks would be all *de*, *que* and *no*. When none of them has a sentence,
  as for the first word of all, the commonest is taught without one.
- **Topics bring some new words forward** (`topics.rs`). While any is on, one,
  two or three in four of the new words are from those (`topics::places`),
  and the rest are the commonest, as above. The topics take turns, starting
  with the one the player has met least of, and within a topic the commonest
  word that has a sentence to read goes first. The card says which topic
  brought it (`Round::NewWord.topic`). A topic only decides what is *new*: it
  never touches a card, so switching costs nothing. The choice is one row of
  `settings`: which are on, the share, the words the player put in or took out
  by topic, and the topics they made. Words are kept there by id.
- **What the player typed in comes first** (`own.rs`, `session/own.rs`): the
  last thing they added, and then what has waited longest. It takes up to two
  in three of a session's places for new words. The rest stay with the
  commonest, because no sentence can be read without those. A word they typed
  in is in the deck at once, but it waits (`Mine::waiting`) until its card
  has been shown: no game asks about it, and it isn't counted as due.
- **A text of their own is learned whole**, under the kind of `items` that
  set phrases have; if it is one of the dictionary's, it simply is that one.
  First its card and a question. When it is due, a card to turn over, until
  the meaning has stuck for four days; then it is written, if it is one or
  two words, or put in order, up to twelve. A longer one stays a card. Due
  texts get at most half of a session's reviews while there are words due.
  One with no meaning yet waits on the list and is never asked about.
- **Nothing unseen is quizzed.** Games are played with the words that have
  a card and the ones this session introduces, and no others. While the
  deck is too small to fill the games, the session introduces more words
  instead, at most twice the usual number, and is otherwise shorter.
  `session::planned_new_words` is that number; Home shows it too.
- **New words slow down while there is much to go over**
  (`planned_new_words`, from `session::Load`). What is due counts, and what
  was met today, which will be due in a few days. When that would take two
  sessions like this one, two thirds of the new words come; when it would take
  three or four, a third; from five on, none. The rounds that this frees go to
  what is due. Whoever plays on works that off, and then the new words are
  back, on the same evening too. Of what the player typed in one always comes.
- **What is nearest to being forgotten comes first** (`deck::urgency`): not
  what has been due for longest, but the word for which the most of the time
  that it was expected to last has gone by. The games take their words in the
  same order, so after those that are due come the ones not seen for longest.
  A word that was asked three times on a day has a rest until tomorrow
  (`ENOUGH_FOR_A_DAY`), unless it was missed and is due again.
- **Each word climbs a ladder** (`session/ladder.rs`), which says what it can
  be asked in. A miss that weakens it takes it back down.

  | Rung | Reached | Rounds | Picked |
  | --- | --- | --- | --- |
  | `Meet` | with its card | read the word and pick its meaning; match | all |
  | `Hear` | answered right on an earlier day | also pick the word for a meaning, listening, cloze; match | all |
  | `Make` | FSRS expects it to last four days | also write the word, build, dictation, and its forms if it is a verb; no more match | 40 in 100 |
  | `Say` | ten days, or the player said they know it | also a sentence to say aloud | 15 in 100 |

  A word that will last ten days is on the top rung whatever its history.
  Review cards are for every word. What a word can do from some rung on is
  asked with `>=`: there may be another rung above.
- **Multiple choice fades as a word sticks.** The last column is how many of
  a word's games in Quick, Standard and Deep have the answer on the screen
  to be picked (`Rung::picked`, `Game::is_picked`). `Mix` draws for each
  word whether it gets one of those, and takes the other kind only when the
  word has no round of the kind it drew. The sidecar, the placement quiz and
  the questions about articles, phrases and grammar are not part of this.
- **The verb tenses open one at a time** (`tenses.rs`): presente, perfecto,
  pretérito, imperfecto, futuro, condicional, imperativo, subjuntivo. The
  present always is open. The player opens the others in Gramática, by
  passing a check of five questions or without one ("Abrir de todos modos"),
  in any order. Each comes with the number of words it is worth waiting for
  (`Tense::words`), which is advice and locks nothing.
- **A tense has review dates of its own.** A conjugation round grades the
  tense, not the verb. One that is due, or was never asked, comes first; it
  is asked for *yo*, *tú* and *él* until it has stuck for four days, and
  then for every person. The verbs are common ones, on `Make` or higher.
- **A noun's article is asked for once its meaning is known**: after two
  right answers about the word (`session/articles.rs`). It has review dates
  of its own, so *el mano* says nothing against knowing what *mano* means.
  "Reiniciar" in Explorar starts over with both (`word_reset`), and the
  article isn't asked for again before the word has come back.
  `Hint` says what the noun's ending tells: *la casa* is `Usual`, *la noche*
  `Silent`, *la mano* `Misleading`, and *el agua*, a feminine noun, counts
  with the last. Something new to ask is drawn by those weights, and *el* and
  *la* are about as common, or saying *el* each time would do well. Where the
  ending gives it away, a right answer is graded as easy.
- **A set phrase opens once the player has met every word in it**, and those
  of at least one sentence that has it (`Reader::phrases`), commonest first.
  It arrives on a card, like a word (`session/phrases.rs`), then asks for its
  meaning, and from a later day on for the phrase itself in the gap of a
  sentence. It has review dates of its own too.
- **A word is tricky** (`session/tricky.rs`) when it was missed twice or more
  in the last sixty days and isn't known yet. That is read off `reviews`, so
  a miss that was taken back doesn't count. The one missed most comes first,
  and one that went well today makes room for the others.
- **Two words are mixed up** when they were taken for each other twice or
  more, whichever of them was asked. `reviews.given` says what was answered:
  a word, a form or a meaning, looked up among the wrong answers that a
  question about the word offers, and then, since it may have been written,
  in the whole dictionary. The two then share one card
  (`TrickyWord.mixed_up`).
- **"Known"** has one definition, `deck::KNOWN`: the card is in review and
  FSRS expects the word to be remembered three weeks from now. Home, Explore
  and the stats all use it. `deck::mark_known`
  (placement, "Marcar como conocida", "Ya me la sé") only ever strengthens
  a card. If such a word is then missed, it isn't known any more, on the same
  day too, which FSRS alone would take for a slip (`next_states`).
- **How common a word is** is said in words, "entre las 500 más usadas"
  (`commonness` in `format.ts`), and never as a level from A1 to C2.

### Grammar lessons

A lesson (`lessons.rs`) is half a screen of simple Spanish, with the English
of each paragraph a tap away, and ten questions. A question that is missed
says why its answer is the right one. There is one lesson so far, *ser o
estar*.

- **A lesson is a text file** in `crates/tilde-app/lessons/`, built into the
  app. The top of `lessons.rs` says how one is written. `lessons::FILES`
  lists them in the order to take them in.
- **A question is a sentence of the word database**, by its number on
  Tatoeba, with its gap, three wrong answers and the reason written by hand.
  That is how Tilde knows who can read it: the rule for sentences below
  holds for these too.
- **A lesson is ready when the player can read ten of its questions**; for
  *ser o estar* that takes about 130 words. Home proposes it then. Until
  then Gramática says how many they can read, and "Abrir de todos modos"
  opens it all the same. The questions are picked by point in turn, the
  readable ones first (`session/grammar.rs`).
- **What it teaches comes back.** Each heading in a file is a point
  (`ser-que-es`), with review dates of its own in `items`. When a point is
  due, an ordinary session asks one of its questions, among the games: one
  or two a session at most, and only one the player can read. No word is
  graded by it. A point keeps its name, or players lose its dates.
- **Playing it to the end finishes it**, however it went: `session_finish`
  adds a row to `finished`, and opens the tense the lesson is about, if its
  file names one (`opens:`).

`tests/lessons.rs` reads every file against the word database: the sentences
and their English are there word for word, the wrong answers are forms that
exist, and the Spanish keeps to the 1,500 commonest words and the tenses
that are open. It can't tell whether a rule is true: a lesson's rules are
compared with two published grammars, and somebody who hasn't seen the key
answers its questions, before it goes in.

### What is only for adults

No word is left out of Tilde for being rude. The words that the dictionary
marks (`words.register`) have sessions of their own, `SessionKind::Adults`, and
come up in no others. A card on Home starts one, and nothing asks for it.

- **What it is.** Every word with a `register`, whatever it says there; the
  sentences and set phrases with one; those linked to such a word; and those
  with a token that only such a word explains. The player's own texts count
  by their words (`adults::is_text`). A `content.db` without the columns on
  `sentences` and `phrases` has nothing marked there. Sentences on horrific
  subjects are not in this group: the pipeline leaves them out.
- **How it stays apart.** `ContentDb::word_ids` doesn't have these words, so
  no session, no number and no badge does. A `Reader` made with `new` takes
  such a sentence for one that nobody can read, even for a player who has met
  every word in it. `GenCtx` is made for one side or the other, and `Mine`,
  the topics and the set phrases follow it. A new session or screen gets this
  for free if it takes its words from `word_ids` and its sentences from a
  `Reader`; one that asks SQL for either has to leave them out itself.
- **A session** (`session/adults.rs`) has up to three new words, the player's
  own first and then the commonest; what is due; a few games up the same
  ladder; a sentence to say; and three rude sentences with four translations
  to choose from. Those are for fun and grade nothing (`Round::Choice` with
  `word_id` 0). The sentence on a card need not be readable, unlike anywhere
  else: its English stands beside it, and a beginner would have none.
- **The wrong answers are rude too** (`options::adults_like`), or it would be no
  question. Words that could stand for each other (*mierda*, *joder*, *hostia*)
  are in one group in `adults.txt` and never next to each other.
- **A slur is taught to be understood.** Its card says who it hurts. It is
  asked for its meaning and comes back as a review card, and that is all: it
  is never written, spoken, matched, offered as an answer or shown in a
  sentence. They come after all the other words, one a session.
- **What is due there is counted apart** (`Profile::adults_due`), and the words
  learned there are in no other number on Home, whose cards show what a session
  of each kind goes over (`Profile::reviews_by_kind`), not all that waits. XP and minutes count as in
  any session.
- **The dictionary has them all.** Explorar and "Mis palabras" find a rude word
  like any other, marked "+18" and with its note, but don't show one before
  it is looked for.

### Which sentences are shown

A sentence in a session, on a card or in a game, has only words the player
has met, and only tenses they have open (`reading.rs`). A word counts as met
once it has a card, or from its intro card on in the session that introduces
it.

- What a token is follows the pipeline's links where the sentence has one:
  *vino* is *venir* if the English says "came". Otherwise any word it can be
  a form of will do.
- A tense is read off the tags in `forms`. *He* before a participle is the
  perfecto, and takes both that and the present. A form that is two tenses
  (*hablamos*; *escucha*, "listen!" or "they listen") goes by the English.
  Infinitives, gerunds and participles are no tense.
- A verb with pronouns on it (*dámelo*) takes the pronouns too.
- A name takes nothing. A token nobody can explain makes the sentence
  unreadable to everybody.

Of those it can use, `by_length` prefers sentences about as long as the
player is ready for (`longest_sentence`: 5 words at 100 met, 8 at 500, 11 at
2,000), picks one of them at random, and doesn't use one twice in a session
while there is another. A word with no sentence the player can read shows its
card without one, and is asked in rounds that need none.

The same goes for the sentences with a set phrase. `ReadingIndex` finds them
when it is built: every sentence that has the phrase's words in a row, its
verb in any form and with the pronoun that goes with it (*me doy cuenta*),
and whose English says what the phrase means (`phrases::shows`). So *a la
vez* is not found where it is "to the time". `phrases.rs` also lists the phrases
that mean nearly the same (`ALIKE`), of which one is never a wrong answer to
another.

`tests/progression.rs` plays a month with three players, from nothing, from
300 words and from 2,000, and checks all of this against the `forms` table
alone.

### What a round promises

- **One option builder.** Every round that offers words or meanings to
  pick from, the placement questions included, gets its options from
  `options_for`: four options, no two that read the same, and none that is
  right as well. No wrong answer shares a meaning with the word, or with
  another wrong answer ("a, an" next to "a, an; one" would rule both out);
  where the word is only heard, none sounds like it or like another option.
- **One language per round.** With "Español primero" a round shows Spanish
  definitions if its word has one, and is otherwise in English throughout
  (`meaning_lang`). It never mixes the two.
- **A miss waits.** Whatever the round, the sidecar's too, it stays up after
  a miss until the player goes on, with the right answer on screen and "No
  ha sido culpa mía" beside "Seguir" (`components/Held.svelte`). So does a
  slip, to show how the word is spelled. Enter or Space goes
  on (in the sidecar Enter, as Space replays); the undo has no key, so that
  nobody presses it by accident.
- **Match** rounds are groups of four words, no two of which share a
  meaning (`match_chunks`). A word with no meaning in the round's language
  is left out.
- **Cloze** rounds need an English translation, which is shown with the
  gap. The gap is the token the example is linked by. The other two or
  three options are similar words in the same form (`similar_words`),
  without any the translation names.
- **Write** (read the meaning, write the word) shows the first letter and
  how many follow, so that *coche* isn't marked wrong for *automóvil*. A word
  that this can't tell from another (*los* and *las*, "the") isn't asked for
  this way (`ContentDb::has_a_double`). There is a sentence with a gap if one
  has the word as the dictionary does, and once only. A slip is
  [forgiven and shown](#how-a-session-works), and *el perro* is fine for
  *perro*.
- **Whatever is typed has a way to say "I don't know"**: "No lo sé" is a miss
  like any other, and nobody has to make something up, or find the keyboard's
  way out, to get on. Build has it too. An empty box is never an answer.
- **Build** tiles are never dealt in an order that is already graded as
  right (`build_tiles`). Other orders can be good Spanish too, so a miss
  says what Tilde expected and isn't held against the word.
- **A set phrase's gap** takes out the part that tells: the whole of *por
  favor*, but only *cuenta* of *darse cuenta*, whose verb stays in the form
  the sentence has it in. The wrong answers are parts of other phrases of the
  same shape. The phrase and its meaning are shown after a miss.
- **"¿El o la?"** says why after a miss (`src/lib/articles.ts`): the ending's
  rule, that this noun breaks it, or that there is none. Nouns that go by
  the person (*el/la cliente*), that people disagree on (*azúcar*) or that
  change their meaning with it (*la orden*) are not asked about.
- **Dictation** (hear a sentence, write it) takes a sentence of at most 40
  characters that the session has not used yet. It is for words on `Make` or
  higher only, once or twice in a normal session; in the sidecar every third
  round may be one.
- **Speaking** (say a sentence, hear Tilde and yourself, and see [which words
  were understood](#what-the-player-says)) grades nothing and is no judge of
  anything: the player is. In an ordinary session it comes
  once at most, or twice in a deep one, and every word of the sentence was recognised
  on an earlier day; "Hablar" takes any sentence the player can read when
  those run out. The recording is gone with the round. "Ahora no puedo hablar" sends nothing, and takes the other sentences
  out of the session too.
- **Conjugation** hints at the first letter of each word of the answer. The
  perfecto is asked whole, "he comido".
- **Without a speech engine** no listening round and no dictation is
  generated in any session: the word is quizzed in writing instead. Nor is a
  sentence to say, which would have nothing to be compared with.

### Scheduling and progression

- `deck.rs` uses the [`fsrs`](https://crates.io/crates/fsrs) crate at 87%
  desired retention (`DESIRED_RETENTION`). FSRS copes with gaps, and new words
  wait for reviews (above), so time away never builds a backlog the player is
  punished for. `tests/year.rs` plays a year to see that it stays so.
- **A day is one of the calendar, and starts at 04:00** where the player is
  (`day.rs`). Whatever counts days asks there: the days since the last
  answer, which FSRS gets as a whole number; the day a card is due, from its
  start; "on an earlier day" on the ladder; the statistics. A card that FSRS
  wants back within half a day, one that was missed, is due after that many
  hours instead.
- XP levels (every 500 XP) and the badge list live in
  `crates/tilde-core/src/lib.rs`. Badges are awarded where their condition
  can change: in `score_round` (combos), `session_finish`, `srt_import`,
  `mission_done` and `piece_performed`.
  - "Termina tu primera sesión" takes a finished session with at least one
    answer in it, or a sentence said aloud; intro cards alone are not one.
  - The "Aprende N palabras" badges count known words the player has
    answered at least once (`deck::learned_count`). Placement and "Marcar
    como conocida" say a word is known; they don't make it one learned here.
- **Placement** asks up to 18 words (`placement_quiz`), each less common than
  the one before by the same factor, from about the 60th to the 6,000th. The
  word at each step is any noun, verb or adjective that is about as common,
  unless it looks like its English (`looks_english`), so that knowing English
  isn't taken for knowing Spanish. With the third miss it is over: the server
  says how many (`PlacementQuiz.stop_after_misses`), and the page stops.
  - Each miss takes away the hardest right answer that is left, and the cut is
    just past the hardest one that then remains, at most 5,000
    (`placement_cut`). With four options a guess is right one time in four, so
    where the right answers fall says more than how many there are.
  - Every teachable word commoner than the cut that has no card is taken as
    known. Up to three right answers before the third miss mark nothing.
  - **Those words are asked about bit by bit** (`take_as_known`): from a week
    later on, the rarest first, spread over at least half a year and at most
    three a day. That finds the ones that they don't know after all, and
    leaves room for the words they are learning.
  - "No lo sé" is sent as a miss. "Empiezo de cero" skips the questions and
    submits no answers, so nothing is marked.
  - It happens once: `placement_submit` sent again returns the stored result.
    With `again`, from Ajustes (`/placement?again`), it is taken anew. Then
    words that the quiz took as known the last time and doesn't now lose their
    card and are new, but only those the player never answered about
    (`deck::never_asked`) or typed in.
- **Fifty or more known words due on one day are spread out**
  (`session::spread_out`), if they were never asked about. That is what the
  quiz left behind until January 2027: every word it took as known was due on
  the same day, half a year later. It is looked for whenever progress is
  opened or a backup restored, not in a migration, so an older Tilde can still
  open the file. Done once, it finds nothing the next time.

### What the player can do

`progress.rs` reads off the answers what a player can do by now, for the card
on Home and for `/progress`. It stores nothing: a rule that changes needs no
migration.

- **A word has stuck** once it was right on one day and right again on a
  later one, with no miss since (`Held::of`). How long it has lasted is the
  time between the first and the last of those right answers, not the time
  since: what nobody has asked for lately shows nothing. A miss starts the
  count again, and so does "Reiniciar": `cards.reps` says how many of the
  answers in `reviews` came after it.
- **A word that was only said to be known**, in the placement quiz or by
  hand, is `Assumed`. It counts for what the player can read, which is what
  they said, and never as a word that has stuck. One they type into "Mis
  palabras" after that isn't assumed any more until they are asked for it.
- **A word they typed in** counts like any other once it is answered. A text
  of their own doesn't: `items` keeps its review dates, but no answers, so
  nothing says on which days it was right.
- **The sentences on Home** are ones `Reader` says the player can read, those
  of the words that have stuck last first. Each names the word that opened it.
- **A situation** ("pedir agua") is the player's when every word of its three
  sentences has stuck or is assumed, and the verb tense it takes is open.
  `ReadingIndex::words_of` says which words those are. They are in
  `situations.txt` in the order in which a beginner meets their words, which
  a test checks, and that no wait between two is long at the start.
- **The end of a session** names what has stuck since it began
  (`progress::stuck_since`), and the situations that this completed.
- **A gift** comes with each level, from level 1 to the last in `gifts.txt`.
  `level_info` hands it over with the level, so every screen that says
  "¡Nivel 3!" has it. Which ones a player has follows from their XP.

## Stories

A mini story is a text file in `crates/tilde-app/stories/`, compiled in and
read once per run (`stories.rs`). It is written for a player who has met
about its `level` of words, in the order in which words are taught: 150, 500
or 1,200. `tests/stories.rs` holds every file to what the player is promised:

- 95 in 100 of its words are among those first ones, names included;
- it is 150 to 400 words long, and uses only the tenses it names;
- every form belongs to the dictionary word it is filed under;
- three questions of three options, each answered by a sentence of the text.

What an automatic test can't tell is whether it is good Spanish: a story is
read by somebody else, and run through LanguageTool by hand, before it goes in.

```
title: ¿Eres tú, hijo?            every Spanish line has its English under it
= Is that you, son?
about: Todas las noches, …
= Every night, …
level: 150
tenses: presente                  comma-separated, the keys of tenses.rs

-- story
Pero la mujer vuelve a llamar.    a sentence; an empty line starts a paragraph
= But the woman calls again.
~ vuelve a llamar: calls again    what these words mean here, where the
                                  dictionary's answer would mislead
> ir: fue                         only in this sentence, "fue" is from "ir"

-- questions
¿Por qué llama Carmen a Luis?
= Why does Carmen call Luis?
+ Porque está sola.               the right one; "-" is a wrong one
= Because she is alone.
@ —Porque estoy sola, Luis.       the sentence that answers it, word for word

-- words
volver: vuelve                    a dictionary word: its forms in this story
-: Luis Carmen                    names
```

(The remarks on the right are not part of a file; a line that starts with `#`
is a comment.) The words are listed by hand, because a form can be several
words: *vino* is wine, or somebody came. A form that is a dictionary word
itself, and is that word here, needs no line. The parser names the line of
anything it doesn't understand.

**When a story is worth reading.** `stories_list` counts how many of a
story's words the player has a card for. From 95 in 100, and with its tenses
open, it is `ready`: Home proposes it, until it has been read. Below that the
list says what is missing, and "Abrir de todos modos" opens it.

**What reading earns.** `story_finish` writes a row in `finished` and one in
`events`, for its XP and its time (at most 20 minutes). It grades no card: to
follow a story says little about any one word of it. A word the player adds
while reading goes to "Mis palabras" (`own_add_word`).

## Their own words

`own_lookup` takes what the player typed in "Mis palabras" and says what it
may be. It changes nothing. They heard it, so it may be spelled as it
sounded:

1. **The word itself**, one of its forms, or, for something typed in
   English, what it means (`ContentDb::search_by_tier`).
2. **What sounds like it** (`ContentDb::sounds_like`). `ear::key` writes down
   how a word sounds to a learner: no *h*, *b* as *v*, *ll* as *y*, and *z*
   as *s*, since they may not hear the difference, or it may have been said
   in Seville. "apetese" and *apetece* have one key. A key that is a slip or
   two away counts too, after those, unless the word is very short. The
   nearest in spelling comes first, then the commonest. With a word that is
   just what they typed, others are offered only if they sound the same.
3. **For more than one word**, the set phrases in it, in any form of their
   verb ("echar de menos" in "te echo de menos"), the words it is made of,
   and its English if a sentence of the word database says the same.

What fits none of that is kept as it was typed, with the meaning the player
gives it: a nickname, a family word, a whole sentence. `own_add_text` puts
one that is a word of the dictionary there too, for whoever wants another
meaning for it. To add something that is on the list already has it shown
again. `own_remove` takes it off the list and nothing else: a card goes with
it only if it was never answered.

## Spanish in real life

`/life` is for Spanish away from the screen, and `life/` is its code: small
things to say to somebody (`missions.rs`) and short texts to learn by heart
and perform (`pieces.rs`). Tilde hears none of it. It believes what the player
says, and nothing here grades a word.

The texts are in `crates/tilde-app/life/`, two files, compiled in and read
once per run. How they are written is at the top of `src/life/mod.rs`; the
parser names the line of anything it doesn't understand. `tests/life.rs`
holds them to a few promises:

- every word is in the dictionary, `NOT_IN_IT` aside, and a text uses only
  tenses that are open by its level;
- each level has a mission for every place;
- a mission is short: one thing to say, at most two answers to expect.

**Which mission.** One is shown at a time, `Player::now`: of those not said
yet, in the places the player wants, the hardest they have the words for
(`level` is a number of words met). It stays until it is said or changed.
There is no accepting one, no date and no "failed", so there is nothing to be
behind with. "Otra misión" goes round them all, and the list opens any,
whatever its level.

**On Home** one is proposed now and then: `propose` is false for three days
after something was said and for seven after "Ahora no", before the first
practice, when the player hasn't the words for it yet, and with "Misiones en
Inicio" off in Ajustes.

**What it earns.** `mission_done` writes a row in `said` with the text as it
was, so that the diary outlives a mission that is reworded or dropped, and
40 XP, the same however it went. Removing an entry keeps the XP.

**Party pieces** are Tilde's or the player's own, `own:<number>`. Changing one
of Tilde's makes a copy. A piece is rehearsed line by line with as much help
as the player likes (all the text, first letters, nothing), and the help can
change on the way: `finished` keeps the most that was used. A rehearsal to the
end is worth 15 XP and its time; saying it was performed, 100 XP.

## Speech

`tts.rs` speaks with Piper and the `es_ES-davefx-medium` voice when
`setup-tts.sh` has installed them, and otherwise with `espeak-ng`.

- The text always goes in on stdin, never as an argument, so text starting
  with "-" can't be read as an option.
- Every run has a 10 s timeout, after which the process is killed.
- After two failures in a row, Piper is skipped for the rest of the run.
- Output is cached as wav files in `audio_cache/`, keyed by engine, voice,
  pace and text. A cache file is written under a temporary name and renamed into
  place, so a killed run never leaves half a file.

**The speed of the voice** ("Velocidad de la voz") is one setting,
`speech_pace`, for all that Tilde says: `normal`, `slow` (30% slower) or
`slower` (50%). The backend reads it whenever it speaks, so a page asks for a
text and never for a pace. The engine itself speaks slower (`length_scale` in
`tts.rs`): 4.6 or 3.2 syllables a second instead of 6.5. At half the pace it
loses a little clarity, by the measure of a speech recogniser. Every press of
the 🐢 in the listening rounds and the stories (`PaceButton.svelte`) goes on to
the next pace of the same setting, and from the slowest back to normal
(`pace.ts`). The rounds of a session bring audio along, made at the pace it
was started with, so another pace drops that (`setPace` in `sessionFlow.ts`)
and each round asks again. A round that says its answer stays up a little
longer.

Without either engine, rounds carry no audio, and the rounds that need it
are not generated (see above).

## What the player says

On a server, Tilde can also listen. When a sentence has been said aloud
(`SayAloud.svelte`), the screen shows which of its words were understood.
`setup-hearing.sh` installs what that takes in `hearing/` next to Piper: the
sherpa-onnx library and Kroko, a small Spanish model. Everything runs on the
server itself, and the recording is only ever in memory.

- **It is help, never a mark.** The recogniser mishears, and more so a
  learner, so nothing is saved, scored or shown in red. A word that wasn't
  understood stays grey and says that it may be Tilde's fault; a tap says it
  aloud, and what was heard instead. When less than half was understood,
  Tilde says it didn't hear well and shows no words (`said.ts`).
- **It listens three times** (`LISTENS` in `hearing/engine.rs`), each a
  little shifted, and a word counts if it was understood once. Of 128 words
  read by a learner that left 14 grey, where one listen left 21, and of 39
  deliberate slips it hid no more.
- **Words are compared by ear** (`said.rs`): spellings that sound alike are
  the same word, accents don't count, and numbers are never grey. What was
  heard instead is only told when it was the same all three times.
- **The model lives in a process of its own**, `tilde-server hear <dir>`: it
  takes some seconds to load and about 270 MB. `hearing_wake` starts it when
  the player is about to speak, and it ends after ten minutes with nothing to
  do. Recordings go in on stdin, and what was understood comes out as a line
  of JSON. If it crashes or takes over 25 s, only it is gone; after two
  failures in a row Tilde does without it until it starts again.
- **The library is opened when it runs, not linked** (`hearing/engine.rs`),
  so Tilde builds and works without it. The layouts there are those of one
  version, which is checked first and which `setup-hearing.sh` pins: change
  the two together.

The desktop app doesn't listen: it has no microphone (see `canRecord` in
`mic.ts`).

## Sentence mining

`srt_import` turns a subtitle file into study material:

1. **Decode.** The UI decodes the file (`src/lib/decode.ts`): UTF-16 with a
   BOM, then strict UTF-8, then windows-1252, which old Spanish `.srt` files
   often use.
2. **Parse.** `tilde_core::srt::parse_subtitles` reads SRT, WebVTT or plain
   text. It normalises the text to NFC first, so a decomposed file (as
   macOS tools write them) reads like any other. It drops tags and sound
   descriptions, and splits a cue into one line per speaker turn (a leading
   dash).
3. **Make sentences.** `lines_to_sentences` joins lines into sentences and
   splits a line that holds more than one. A sentence that trails off with
   "..." and is picked up by the next subtitle stays whole, and dots that
   only mark the continuation are dropped. Sentences under three or over
   forty words are dropped.
4. **Match words.** Each sentence is matched against the `FormIndex`, where
   a written form leads to one word. Stopwords don't count. A spelling the
   dictionary knows is judged as written, so "está", "sé" and "té" are
   words while "esta", "se" and "te" are stopwords. A sentence with nothing
   to learn in it (only stopwords or numbers), or with fewer than 35% of
   its words in the dictionary, is skipped.
5. **Store.** A sentence already mined is skipped, even from another file
   or with other punctuation: `srt::sentence_key` compares its words and
   numbers, lowercased and without accents. The rest go into `mined` and
   `mined_words`, the whole file in one transaction.

`sentences_list` serves the mined sentences a page at a time, newest first
(`before_id`, `limit`), with their total (`SentencePage`).

`sentence_add_to_deck` matches the sentence again, as an import would match
it today, and gives each word found a card. It does not read `mined_words`,
which may hold what an older dictionary matched.

## Backups

`backup.rs` writes zip files holding a consistent snapshot of the user DB
(`VACUUM INTO`) plus a small JSON description. The file name says what made
a backup, and decides whether it is ever deleted:

| Prefix | Made by | Kept |
| --- | --- | --- |
| `tilde-backup-` | "Exportar ahora" in Settings | always |
| `tilde-auto-` | the end of every session and story, choosing a backup folder, and a start or an end of Tilde with something in the progress that no backup has | the newest 10, one of each of the last 7 days, and one of each of the last 8 weeks |
| `tilde-before-reset-` | "Reiniciar progreso" | always |
| `tilde-before-restore-` | a restore | always |
| `tilde-before-update-` | the first start of a Tilde with a newer schema | always |

After that the name says when, in UTC, which one of its computer's it is, and
which computer that was: `tilde-auto-20270101-150400Z-000123-1a2b3c4d.zip`.

**Where backups go.** They go to `backups/` in the app data directory, or to
a folder the player picks, such as a Syncthing or Nextcloud folder. That
choice is stored in `device.json` next to the database rather than in it,
because it describes this machine and must not travel inside a backup.
If the folder can't take a backup, it goes to `backups/` after all. Tilde
never makes the chosen folder anew, and looks for its own backups in it
first: what is on that path may be the empty place where a drive belongs.

**Whose a backup is.** Several computers may put theirs in one synced
folder, and each has its own progress. `device.json` holds a random id and a
count, and both go in the name. So:

- Only a backup with this computer's id is ever deleted, or recovered from
  without asking. Settings lists all of them, and says whose each one is.
- The count and not the time says which is the newest: a clock can be wrong,
  and goes back an hour every October.
- Backups from before January 2027 say neither. In Tilde's own folder they
  are this computer's; in any other nobody can tell, so they are left alone.
- Whoever copies the whole data directory to another computer copies the id
  with it. That is right for a move. If both are played on and share a
  folder, delete `device.json` on one of them and choose the folder again.

**They are written in the background** (`keeper.rs`). The copy is taken at
once, in memory, and a thread puts it in the folder: a network drive that
takes a minute holds up no session.

**When one fails.** Nobody is waiting for an automatic backup, so a failed
one interrupts nothing. Settings shows why (`BackupFolder.lastError`) until a
backup into the folder works again. A damaged database is never written as a
backup: `VACUUM INTO` reads every row and refuses it. The one exception is
the copy taken before a restore, which is how a player gets out of a damaged
database: what is being replaced is kept page by page, marked
`"damaged": true` in its description.

**Restoring.** A restore checks the backup before touching anything:

1. The zip must contain a Tilde database, in a folder or not, of at most
   512 MB. A bare `tilde_user.db` will do too.
2. That database must pass `integrity_check` and have the tables of its own
   schema version (`db::tables_at`).
3. Its schema must not be newer than the app's. An older one is migrated
   while it is still a separate copy.

Only then does the app back up the current progress and copy the checked
database into the open one through SQLite's backup API, as one transaction.
The connection and the file stay the same ones. If any step fails, the old
progress stays as it was, and the safety copy just written is removed
again. Once it has worked, the sessions being played end: their rounds belong
to the progress that was replaced.

**Resetting.** "Reiniciar progreso" backs up the current progress first, then
deletes it in one transaction.

## The UI

| Route | Screen |
| --- | --- |
| `/` | Home: what the player can do now and what has stuck (`NowCard.svelte`), sessions to start, badges |
| `/progress` | "Lo que ya es tuyo": all of that: the situations, the words by how long they have lasted, and the gifts. The card on Home leads here |
| `/play?kind=` | A session. `+page.svelte` gives every session a `PlaySession.svelte` of its own, with one component per round type in `lib/components/rounds/` |
| `/sidecar` | "Modo secundario": a dimmed quiz on words already met, to run next to a film and answer by keyboard or by touch. A page of the main window without the app chrome, not a window of its own |
| `/placement` | The placement quiz, which the player can skip. With `?again`, from Ajustes, it is taken another time |
| `/play?tense=` | The check of a verb tense, on the same page |
| `/play?lesson=` | The questions of a grammar lesson, on the same page |
| `/grammar` | "Gramática": the lessons, and the verb tenses: what each is for, which are open, and the ways to open one |
| `/grammar/lesson?id=` | A grammar lesson to read |
| `/stories` | "Historias": the mini stories, and how many of its words the player knows of each |
| `/stories?id=` | One story, on the same page: the text, what a tapped word means, reading aloud, and the questions |
| `/words` | "Mis palabras": what the player heard and typed in, and how far they are with each. `?add=` opens it ready to type, and `?add=nevera` with that looked up |
| `/words/topics` | "Temas": the topics to switch on and off, how many of the new words are to come from them, and a way to make one. With `?id=`, the words of one of them, to take out or put in |
| `/life` | "Vida real": a mission, the places to have them for, the diary of what was said, and the party pieces |
| `/life?piece=`, `/life?edit=` | On the same page, a party piece and its rehearsal, and the editor for one of the player's own |
| `/explore` | Word search and detail, with conjugation tables. A word is marked as known, as being learned (it has a card: `WordHit.inDeck`) or as new |
| `/sentences` | Subtitle import and mined sentences. Reached from "Mis palabras" |
| `/stats` | Minutes, XP and vocabulary over time |
| `/settings` | Definitions language, session length, sound, the pace of the voice, speaking, missions on Home, backups, unfair questions, credits, the placement quiz once more |

Shared pieces in `src/lib/`:

| File | Does |
| --- | --- |
| `api.ts` | Calls the commands; a call that never answers fails after 30 s |
| `http.ts` | A command over HTTP, in a browser. An answer that can't be read is a failure, never "nothing there" |
| `sessionFlow.ts` | One session from start to summary, with no framework in it: `createFlow` sends each answer at once, holds the reveal, waits after a miss, takes it back, moves on, pauses under the exit dialog and finishes the session exactly once. `/play` and `/sidecar` both run on it |
| `celebrate.svelte.ts`, `badgeQueue.ts` | The badge toasts, which the layout shows on every page: at most three at a time, four seconds each, one sound for a batch |
| `errors.svelte.ts`, `errors.ts` | The error toast in `+layout.svelte`, and the English of every message that can stand in it |
| `keys.ts` | What a key press means. `typingInto()`, so window shortcuts leave text fields alone; `onControl()` and `activates()`, for Enter or Space as a screen's main action, unless a button has the focus; `optionFromKey()` and `choiceFromKey()`, for what a digit key picks; `tileKey()` and `tileFromKey()`, for the keys printed on the tiles of match and build rounds; `replaysDictation()`. None of them takes a key that is held down or a shortcut of the browser's |
| `components/TypedAnswer.svelte` | The box that Spanish is typed into, for every round that has one: it takes as many lines as it needs, and has "Comprobar", "No lo sé" and the letters |
| `letters.ts`, `components/Letters.svelte` | The buttons for ñ, á, é, í, ó, ú and ü under a box, and the apostrophe that does the same on a keyboard: `n'` is ñ |
| `components/Hear.svelte` | The 🔊 of a round that isn't about listening |
| `components/LeaveQuestion.svelte`, `back.ts` | Asks before Back or a link throws out what was begun (a quiz, a story's questions); and what a phone's Back closes first: see "Phones and tablets" below |
| `components/PageTitle.svelte` | The name of a page in its tab, and for a screen reader. `tests/css.test.ts` fails on a page without one |
| `components/Modal.svelte` | Dialogs. An open dialog takes all key presses and keeps focus inside |
| `components/Held.svelte`, `held.ts` | What a round that waits says and asks: "Seguir", "No ha sido culpa mía", and what happened; after a question about grammar, also why its answer is right |
| `english.svelte.ts`, `components/EnglishButton.svelte` | "EN": shows the English of its part of the screen, and puts it away again |
| `components/En.svelte`, `components/English.svelte` | The English under a text in the markup or on a button; a Spanish text with its English under it, for one that comes in both |
| `components/EnglishPart.svelte`, `components/Section.svelte` | A part of a page with an "EN" of its own; the same as a card with a title, as in Ajustes |
| `progress.ts`, `components/NowCard.svelte` | What the screens say about what the player can do by now, and the card that Home starts with |
| `components/GiftCard.svelte` | What a level brought, where it is handed over and on its page |
| `tenses.ts` | What the screens say about each verb tense, in both languages, and which one comes next |
| `lessons.ts`, `components/Marked.svelte` | What the screens say about the grammar lessons, which one comes next, and the *emphasis* in their texts |
| `stories.ts` | What the screens say about the stories; which sentence and word is which; the text as the voice should read it; the time spent reading |
| `own.ts` | What "Mis palabras" says about each entry, and what it asks about a text that isn't on the list |
| `adults.ts` | What is said around the words that are only for adults: how strong one is, and that it has sessions of its own |
| `topics.ts` | What "Temas" says about the topics and the share |
| `life.ts` | What the screens say about missions and party pieces; the hints of a rehearsal; a pasted text as lines |
| `components/SayAloud.svelte` | Say a text, then hear Tilde and yourself: the speaking round, a mission and a rehearsal all use it |
| `said.ts`, `components/Understood.svelte` | Which words of it Tilde understood, and how it says so without calling anything a mistake |
| `readAloud.ts` | Reads a text aloud sentence by sentence, from where it was stopped |
| `disputed.ts`, `clipboard.ts` | The unfair questions in words, and copying them, also where a browser offers no clipboard (plain HTTP) |
| `grading.ts` | Answer checking |
| `defs.ts` | Which meaning of a word is shown under the definitions setting, the Spanish names of the parts of speech and of the kinds of round, and smaller type for long texts |
| `audio.ts`, `clipPlayer.ts` | Plays round audio: one clip at a time, or several in turn (`playInTurn`), and none that arrives after the player has moved on |
| `mic.ts`, `recorder.ts` | The microphone. `recorder.ts` is the order of things: asking, recording, thirty seconds at most, and what went wrong. `mic.ts` is what the browser does, whether it can (`canRecord`), and turning a recording into sound (`readRecording`) |
| `voice.ts` | A recording as numbers: the silence cut off, made as loud as Tilde's voice, drawn as bars, written as a WAV |
| `sfx.ts` | Sound effects, muted until the saved setting has been read |
| `speaker.ts` | The one audio element that every spoken clip is played on, and the tap that unlocks it on an iPhone |
| `confetti.ts` | The celebrations |
| `format.ts` | Spanish wording: plurals, how common a word is, due times, a session's minutes, the accuracy ring |
| `chart.ts` | Where the stats charts put their points and labels |
| `screen.ts` | The variants of `app.css` that a script has to know too: is it for fingers, and do a list and its card share one column |
| `pace.ts` | The three speeds of the voice, their names, and which one a press on the 🐢 brings |
| `newest.ts` | Loads the page again when the server has a newer Tilde than the page. The layout asks on every change of page, and `/play` before another session |
| `motion.ts` | Transition durations that respect reduced motion |
| `wordCard.ts` | Which word's card Explore shows when answers come back out of order |
| `deal.ts` | How a match round's columns are dealt: never both in the same order |
| `placement.ts` | What the placement quiz sends for an answer, for "No lo sé" and for "Empiezo de cero", and when the quiz is over |
| `overflow.ts` | Whether a box that scrolls inside the page has more below; the session summary packs itself tighter by it |

Most of these have no runtime imports (types only), so that `node --test`
can load them as they are. Logic worth testing goes in such a module and
the Svelte file stays thin. Where logic needs Svelte or the commands, the
testable part is split off: `celebrate.svelte.ts` wraps `badgeQueue.ts`,
`audio.ts` wraps `clipPlayer.ts`, `mic.ts` is given to `recorder.ts`.

Around the pages:

- **Sound** follows the saved setting and nothing else. `+layout.svelte`
  reads the settings when the app starts and switches `sfx.ts` on from
  them; the setting is kept in the user database only.
- **The microphone** is on from "Grabar" to "Parar" and never otherwise: a
  dialog, another tab in front and leaving the round all let go of it. A
  browser gives one only to a page that came over HTTPS, or from the same
  computer. Where there is none nothing asks for one: no speaking rounds, no
  "Hablar" on Home, and Ajustes says why. The desktop app counts as having
  none, because the web view it uses on Linux doesn't.
- **The nav** has its width in one place, `--nav-w` in `src/app.css`, which
  the page, the feedback pill and the badge toasts all read. The bar beside
  the active link is one element that slides between the links, placed by
  measuring the link.
- **Phones and tablets.** The variants are in `src/app.css`, and
  `lib/screen.ts` asks the same of some from a script. Each answers one
  question, so choose by what the style is for and not by "a phone":

  | Variant | Is for |
  | --- | --- |
  | `phone:` and `side:` | Where the nav is: a bar at the bottom in a window under 768 px wide or 500 px high, beside the page in any other |
  | `touch:` | Fingers, on a screen of any size: how large a button is, and whether a keyboard covers half the page |
  | `stacked:` and `beside:` | Whether a list and its card share one column: under 1024 px wide, as on a tablet held upright, or on a phone |
  | `lying:` | A phone on its side: low, and wide enough to put two things beside each other |

  - **With a finger, what can be pressed is 44 px high** or more. `app.css`
    does it for every `button`, and a link that looks like one needs
    `touch:min-h-11` or the like. Something that has to look smaller, such as
    "EN", gets the rest from an `::after`. The robot player measures them all.
  - **Back closes what is open**, and only then leaves the page: a phone has no
    Esc. A dialog, "Más" and a word's panel each tell `closesOnBack`
    (`back.ts`). A session in which something was answered, the placement quiz
    and a story's questions stop Back and the links of the nav with `hold`,
    and ask first. (The side screen doesn't: it has no end to get to, and what
    was answered there is saved.) They also take their own place in the history
    (`replaceState`), so that Back never starts a second session.
  - The nav is a bar at the bottom there: the first four of `NAV` in
    `+layout.svelte`, and the rest under "Más". The bar has room for one word
    each (`inBar`). A session has no bar, only
    its ✕, which asks before it ends the session.
  - Whatever has a fixed place reads what is taken of the window from the
    variables in `app.css`: `--bottom` is the bar and what the phone draws
    at its lower edge, `--pad-t` and `--pad-b` the room round the page. Give
    a new toast or button `bottom-[calc(1.5rem+var(--bottom))]`, never a
    bare `bottom-6`.
  - `.key-hint` is for what names a key ("(Enter)", the digit on an option)
    and is hidden where there is no mouse. `tests/css.test.ts` finds the ones
    that lack it. `.touch-only` is the opposite.
  - `.fit-word` with `fitWord()` makes a line smaller when its longest word
    wouldn't fit, inside a box marked `@container`. A column on a phone is
    narrower than *desafortunadamente*.
  - In Explorar a word's card takes the place of the list, as an entry in the
    browser's history (`pushState`), so that the phone's Back returns to the
    list.
  - An iPhone lets a page speak without a tap only on an audio element that a
    tap has loaded or started before. So clips go through `startClip`
    (`speaker.ts`), never a new `Audio`, and the first tap anywhere unlocks
    its element.
  - `static/manifest.webmanifest` and `static/icons/` make Tilde an app that
    a phone can install. Android cuts the maskable icon to its own shape, and
    an iPhone takes the `apple-touch-icon` in `app.html`. There is no service
    worker: installing doesn't need one, and it would keep an old
    `index.html` after an update.
- **Small windows.** The app opens at 1160×780 and allows 940×620. `short:`
  is a Tailwind variant (`src/app.css`) for a window under 45rem high, which
  is 720 px, or more where the browser's letters are set larger. `tight:` is
  one for a box marked `data-tight`; a screen that has to fit
  without scrolling packs tighter with them. The nav does too, so that nine
  links fit; a tenth would not. With larger letters it scrolls.

### Interface text

The screens are in Spanish: reading them is practice too. What explains
something is written simply, and every text has its English one tap away.

- **"EN" stands at the top right of what it answers for**, and one tap shows
  the English of all of it. A screen that is read in one go has one. A page
  with several parts has one for each, so that asking about one doesn't give
  the rest away.
- **How.** The component that draws the part calls `ownEnglish()`, or wraps it
  in an `EnglishPart` (`Section` and `Modal` do that by themselves), and puts
  an `<EnglishButton />` in it. Inside, `<En text="…" />` goes right after a
  Spanish text, in the same element, with `plain` on a coloured button;
  `<English text={…} />` draws a `Bilingual`. Both find their button by
  themselves, also in the components further in. Where there is no room for
  two texts, as in an empty box, `englishHere().shown` chooses one.
- **A text that Rust or a script makes is a `Bilingual`**, never a string.
- **An error is said in Spanish** by the command that failed, and has its
  English in `errors.ts`.
- **A session puts the English away with every question**, and never shows
  what would be the answer.
- **The browser is told not to translate Tilde** (`app.html`), or it would give
  the answers away.

`tests/english.test.ts` reads the source of every screen, of `src/lib` and of
the Rust side, and fails on a text, a hint in a box or an error without
English, and on English that no button shows. What may stand without it is
listed there, each with its reason. It can't tell whether the English is
right, or notice a `Bilingual` drawn without its `.es`, which shows as
`[object Object]`. The [robot player](#tests-and-ci) notices that one: it taps
every "EN".

The CSP in `tauri.conf.json` allows no remote content. Audio is played from
`data:` URLs.

## The content pipeline

`cargo run --release -p tilde-pipeline` rebuilds `content.db` in five steps
(`crates/tilde-pipeline/src/main.rs`):

1. **Sources** (`sources.rs`). The sites the data comes from replace their
   files in place, and drop some, so a build never reads them. It reads
   snapshots: one file per source, holding only what is Spanish.
   `sources.tsv` pins each by sha256, a release holds them all, and a build
   downloads the ones missing from `data/`. `--refresh` makes new snapshots
   from what the sites have today; `--check` says whether that would bring
   anything.
   - English Wiktionary and Wikcionario, both from kaikki.org's raw
     extractions. The English one covers every language in 3 GB, of which
     the snapshot keeps 74 MB.
   - Tatoeba's own weekly export. Sentences its reviewers marked as wrong
     are left out, and so are those by people who say they speak the
     language poorly.
   - Two word counts: FrequencyWords (film subtitles) and TUBELEX (YouTube
     subtitles).
2. **Index** (`lexicon.rs`). One pass over English Wiktionary's Spanish
   entries notes which written forms belong to which lemma.
   A variant (*quizás*, *sólo*) belongs to the word it is a variant of.
   Where Spain writes the variant (*vídeo*), `curation/spellings.tsv` makes
   it the headword. A word that is really another one (*fué*, *nuestras*) is
   in `curation/merged.tsv`: it goes, and its count and the player's progress
   with it go to the other.
3. **Rank.** Each count is lemmatised (*tengo* and *tiene* count for
   *tener*), and a word is common when both say so (`frequency.rs`): films alone
   teach *sheriff* before *gestión*, and YouTube alone overrates
   *suscribirse*. The 12,000 commonest lemmas that get a gloss are kept,
   and so is every word that was ever in the list, however rare it now
   looks, so that nobody's card loses its word, and the everyday words of Spain
   in `curation/wanted.txt`, which films from elsewhere hardly have. More
   curation lists steer the count: a form in `curation/exclude.txt` counts for nothing, a form in
   `curation/inflections.txt` counts for the word it inflects, a form in
   `curation/lemmas.txt` stays a word of its own, a noun in
   `curation/homographs.tsv` shares its count with the verb it is written like
   a form of (nine *velas* in ten are candles, and one is *ver*), and a word in
   `curation/uncounted.txt` goes behind all the others because its count is
   really another word's (*mas* for *más*).
4. **Details.** A second pass collects glosses, inflections and
   conjugation tables for those lemmas:
   - Which senses, and in what order, is decided by how people translate
     the word (`evidence.rs`): the dictionary gives *sapo* as a telltale
     first, but the sentences that have it say "toad".
   - A gloss is up to three senses within 48 characters. Senses that are
     Latin-American, vulgar, archaic or slang are passed over when there is
     a plainer one. A sense that names Spain is Peninsular, whatever other
     regions it names.
   - What a verb means with *se* only comes after what it means without, and
     says so: "to lift; to get up (levantarse)".
   - A sense that is a list is cut after a whole alternative. One that is a
     long description can only be cut in the middle: it then ends in "…"
     and is left out when the word has a whole sense. A word left with only
     such a gloss wants a row in `curation/glosses.tsv`.
   - A sense that only repeats the word (*hotel*: "hotel") is its gloss
     when it leads the entry: a cognate is its own translation. A noun or
     adjective with no sense of its own takes the meaning of the word it
     points to (*moto*, a clipping of *motocicleta*).
   - `curation/glosses.tsv` overrides glosses that read badly out of
     context, and the part of speech where its third column gives one. Only
     a word whose part of speech is verb gets a conjugation table.
   - No word is left out for being rude: it is marked, and taught in the
     18+ sessions. `curation/registers.tsv` says which words are `vulgar`,
     which are a `slur`, and which are plain whatever their label (*culo*).
     A word it doesn't list is `vulgar` when every sense of it is, or when
     the gloss it would be taught by comes from a vulgar sense or can only
     be said rudely. *Cubana* had such a gloss, and got a better one.
   - A word is flagged `latam` when every sense is labelled as used outside
     Spain, unless `curation/not_regional.txt` lists it, or when
     `curation/regional.txt` does: Wiktionary doesn't say it of *celular*.
   - A noun, pronoun or article loses the forms of the other gender when
     that counterpart is a word of its own: *padre* is no form of *madre*.
   - A noun gets its gender and article, from `curation/genders.tsv` where
     Wiktionary's is not Spain's.
   - How a word is said in Spain is worked out from how it is written
     (`say.rs`), which is right for every word that is Spanish. Borrowed words
     have Wiktionary's pronunciation, or that of `curation/ipa.tsv`.
   - Verb tables are Wiktionary's, without the cells that
     `curation/conjugations.tsv` takes out (*habe*).
   - Synonyms are Wiktionary's, kept only when both words are taught and
     share a meaning on their cards. `curation/bad_synonyms.tsv` lists the
     pairs a learner should not take for each other.
   - Spanish definitions come from Wikcionario (`definiciones.rs`): a current
     Peninsular sense of the word's part of speech, without wiki markup, if
     there is one that it translates as the word's card does. That is often
     not the everyday one, or worded for scholars, and Wikcionario changes
     every week, so the commonest words take their definition from
     `curation/definiciones.tsv` instead.
5. **Sentences and phrases** (`sentences.rs`). Pairs whose words are mostly in the list
   are kept, about a dozen for each word, and linked to the words they show.
   They are Tatoeba's, and Wiktionary's own usage examples for words still
   short of them. Pairs written with *vos* forms are left out: they are not
   Castilian.
   - A pair that would teach a mistake is left out (`flaw`): an accent missing,
     a question that isn't opened, a day that is another one in English.
   - The sentences that Tilde's own texts quote by their number on Tatoeba, in
     the lessons, the situations and the gifts, are always picked
     (`quoted.rs`). The build stops if one is gone.
   - Before anything is picked, for a word or for a phrase, every pair is
     judged by its words, Spanish and English (`unfit.rs`), against
     `curation/unfit.tsv`. It is plain, or for the 18+ sessions, or for none.
     An example of a marked word is always for the 18+ sessions, and so is
     talk of sex. Rape, suicide, gore and slurs are for none, unless a `keep`
     line says that somebody read the sentence and it is a fact or a joke.
     Nor are those listed in `curation/bad_sentences.txt`.
   - Only what somebody read and found right is picked (`read.rs`). A
     sentence with a wrong translation gets one of our own from
     `curation/english.tsv` when it is worth keeping, and then names only who
     wrote the Spanish.
   - The test `the_database_keeps_to_the_lists_of_what_is_fit_to_show` judges
     the words, sentences and phrases of the database itself once more, so
     one built before a line was added can't be pinned.
   - The easiest come first, by the rarest word in them: whoever meets *ser*
     knows hardly any other word yet.
   - A token is a run of letters. Letters that touch a digit are none: the
     *CO* of "CO2" is no example of *co*.
   - A token that is a word's own headword is that word, unless the English
     shows another reading and not that one: *vino* with "came" is *venir*.
     Somebody doing it shows a verb: "I work in Milan" has no *el trabajo*. A
     word in `curation/homographs.tsv` that mostly is a form of another has to
     be shown itself.
   - A token that is nobody's headword goes to the readings the English
     shows, or to all of them when it shows none.
   - The English shows a reading when it has every word of one sense of
     that word's gloss, in any form: regular forms are known by their
     endings, the others are listed in `curation/english_forms.tsv`.
   - What stands before a token can rule readings out: *sus nombres* is no
     form of *nombrar*, and after *haber* comes a participle.
   - Each link stores its token (`form`) and whether its word is shown
     (`quality`). It is not when the token has two readings that fit, or is
     part of a name (*Estados Unidos* is no example of *estado*). A word that
     the sentences always write with a capital is a name (*Marco*).
   - A pair with a word used only outside Spain, or a way to say it that
     `curation/not_from_spain.txt` lists, is numbered after all the others. It is picked only for words still short of examples, and the app
     shows it last.
   - The pairs for the 18+ sessions are numbered after even those. They are
     few, so all of them are picked, and they take no other pair's place.

   Of Wiktionary's set phrases (`phrases.rs`), those are kept that at least
   three sentences have, and whose gloss the English shows often enough. A
   sentence that is not fit to show counts for this, but is never the
   example. `curation/phrases.tsv` corrects a phrase's meaning, or adds one that
   the dictionary doesn't have (*de nada*), and a line in
   `curation/bad_phrases.txt` leaves a phrase out. A phrase is judged like a sentence, by its own words and those of its gloss; one
   that Wiktionary has only as vulgar is for the 18+ sessions too. For those
   one good example is enough, and no other phrase gets one of theirs.

**Word ids.** The app keys progress by `words.id`, so an id has to mean the
same word in every build. `curation/word_ids.tsv` records the id of every
lemma ever selected (`ids.rs`): a build looks its lemmas up there, only new
lemmas get new ids, and no line is ever removed.

- `curation/merged.tsv` and the registry together say where the progress with
  a word that is gone belongs, and the build stops if the word of a published
  id has gone nowhere.
- Every build first holds the registry against the published database, the
  one `content.db.pin` names, and stops before writing anything if a
  published word would get another id. It downloads that database when
  `content.db` is another one.
- A build to the default path rewrites the registry. Commit it together
  with the database.
- A build with `--out <path>` is a trial: it reads the registry and leaves
  it alone, so it can be run freely.
- Renaming a headword without losing its id is a hand edit of the registry;
  the file's header says how.
- The test `committed_content_matches_the_word_id_registry` fails when the
  pinned database (the one `content.db.pin` names) and the registry
  disagree.

**What was mended stays mended** (`audit.rs`). The sources change, and nobody
reads 13,000 words again. So every fault that somebody found in a published
word is a row in `curation/promises.tsv`: *pila* means "battery" first, it is
*el pijama*, *sed* is among the 3,000 commonest. A build that breaks a promise
stops before it writes anything. So does one that finds hardly anything in a
source, loses much of what the published database has, or leaves one of the
2,000 commonest words without an example.

**Nothing rests on one reader's word.** Two guards stop the build. Every
meaning in `curation/glosses.tsv` has to be in the English Wiktionary, among
the translations of the Spanish one or in those on Tatoeba, or to have a row in
`curation/backing.tsv` that says who else has it (`backing.rs`). And every
word, set phrase and pair of synonyms has to have been read as it is now, which
`curation/read_cards.tsv` knows by a mark of its text; sentences that nobody
read are left out (`read.rs`, `curation/read_sentences.tsv`). The test
`everything_in_the_database_was_read` holds `content.db` against both lists.
[WORD_CHECK.md](WORD_CHECK.md) says how something is read, and by whom.

**The build report.** The build prints what a person should look at: meanings
and definitions that read oddly or may be of another meaning than the card's,
curated rows for words no longer in the list, sentences listed in the
curation files that no source has any more, every word marked for the 18+
sessions, how many pairs each word of `curation/unfit.tsv` kept out, the commonest *vos* tokens (a name among them
belongs in `curation/exclude.txt`), and the commonest words left without a
usable example. It ends with what changed against the published database
(`ids::report`): the lemmas that entered and left, pairs that look like one
word under a new headword, and the glosses that changed among the 5,000
commonest words.

The database is written under a temporary name and renamed into place. It
records the sha256 of the curation files, and the test
`the_database_was_built_with_the_corrections_as_they_are` fails when one was
changed and the database not rebuilt. What was built is noted in
`content.db.rebuilt`, so `fetch-content-db.sh` doesn't put the published one
back over a rebuild that isn't published yet.
Rebuild when the pipeline or curation changes, or when the sources have
enough that is new, and check what changed before publishing
it. [WORD_DATABASE.md](WORD_DATABASE.md) has the steps, and a check to make
every couple of weeks.

## Resilience, in one place

| What goes wrong | What happens |
| --- | --- |
| `content.db` missing, damaged anywhere in the file, or made for another Tilde | A native dialog that says which, then the app exits; progress untouched |
| User DB damaged, anywhere in the file, or gone | This computer's newest backup takes its place. The first screen says so, with the backup's date and where the damaged file is kept. On a server, a message to the player's phone too |
| The power goes while that is being done | The next start goes on where it stopped |
| User DB can't be opened or written to (permissions) | Tilde doesn't start and says why; the file is left as it is |
| User DB from a newer Tilde | Refused, with a message; the file is left as it is |
| User DB from an older Tilde, and no room for a copy of it | Tilde doesn't start and says why; the file is left as it is |
| Tilde is started twice | The window already open comes forward; failing that, the lock file refuses the second one with a dialog |
| A write fails (full disk, busy file, damage) | Nothing of the command is saved, and the player is told why in plain words. An answer is sent again by itself; anything else can be tried again |
| The connection goes, or an answer is lost on the way | Play goes on. Answers wait, in order, and are sent again until they arrive, also after the page was closed. None counts twice |
| Tilde restarts in the middle of a session | The session ends there. What was answered is saved, and the screen says how many of the last answers aren't |
| An automatic backup fails | Play goes on; Settings shows why until a backup works. On a server, a message to the player's phone too, tried again for as long as it takes |
| The backup folder is slow, full or not there | The backup is made in the background, and goes to Tilde's own folder if it has to; Settings says so |
| Two computers share a backup folder | Each deletes and recovers only its own; Settings says whose each backup is |
| A nightly update of the server fails | The version before it goes on; a message to the player's phone, once |
| The server was updated while a page was open | The page loads itself again as soon as the player goes to another one or starts a session: an old page doesn't know the rounds a newer server sends |
| The speech recogniser fails | The player is told that it wasn't their fault, and can say it again; after two failures in a row Tilde no longer listens, until it starts again |
| ntfy doesn't answer | The log says so, nothing waits for it, and the message is sent again, later and later, up to an hour apart |
| A word becomes part of another in a new dictionary | What the player knows of it goes over to the other |
| A word leaves the dictionary | Its card is kept but neither served nor counted, and works again if the word returns |
| A command panics | The lock it held recovers, so later commands still work; the UI shows an error |
| A command never answers | The UI gives up after 30 s and shows an error; after 10 minutes if it is a whole backup |
| A speech engine hangs or breaks | Killed after 10 s; Piper is dropped after two failures |
| The speech recogniser is missing, hangs or breaks | Speaking goes on without saying what was understood; it is dropped after two failures |
| No speech engine at all | Rounds carry no audio, listening rounds become written ones, and nothing is asked for aloud |
| The microphone is refused, missing or in use, or hears nothing | The round says which in plain words and can be tried again or skipped. Once it is refused in the browser, sessions stop asking |
| A session is never finished | What it earned was saved round by round; it is finished when Tilde ends, or dropped from memory once it is six hours stale |
| A bad or foreign backup | Rejected before anything is replaced |
| A crash mid-write | Backups, the content DB and audio files are written under temporary names and renamed; what a killed run left behind is swept at the next start |

## Tests and CI

| Command | Covers |
| --- | --- |
| `cargo test --workspace` | Unit tests in each module, command-level tests and smoke tests |
| `npm test` | The modules of `src/lib` that run without a browser: the session flow, the answers that wait to be sent, commands over HTTP, answer checking, key handling, the toast queue, the clip player, the recorder, what is done to a recording and what is said about it, text decoding, wording, text sizes, chart geometry, the match deal, placement answers, Explore's card, the texts about the tenses, the lessons, the stories, the topics, the missions, the party pieces and the player's own words, reading aloud, the overflow watch, the sound switch, and source checks of `src/app.css` and of the English of [every text](#interface-text) |
| `npm run check` | Svelte and TypeScript types |
| `npm run test:browser` | The robot player, in a real browser over a real `tilde-server`. Wants `npm run build` and `cargo build -p tilde-server` first, and once `npx playwright install chromium` |

About the Rust tests:

- The command-level tests are in `crates/tilde-app/src/tests.rs`. They call
  the real commands on an `AppState`, against the real `content.db` and a
  temporary user DB, with speech switched off or a stand-in engine. Those of
  one screen or feature are in `tests/`, among them the simulated month
  (`progression.rs`) and the checks of the story files (`stories.rs`) and of
  the missions and party pieces (`life.rs`).
- In tests, every `ContentDb` over the same file shares one `ReadingIndex`: a
  debug build takes seconds to make it.
- `year.rs` plays a year with a few players: weeks away, one answer in three
  wrong, placed at the top, half an hour a day. It asserts what a player is
  promised (a new word is asked again within a week, what waits can be played
  off in a week, half an hour has enough in it), not how. Time passes by
  moving the clock of the test (`deck::AHEAD`), which nothing else may do.
- `backups.rs` has two computers in one folder, drives that come and go, and
  a start of Tilde with the power cut at every step of it
  (`recovery::POWER`).
- SQLite and a few other packages are optimised in debug builds too
  (`Cargo.toml`). Without that the tests take more than twice as long.
- The smoke tests are in `crates/tilde-app/tests/smoke.rs`.
- The pipeline's tests use small inline fixtures and download nothing. They
  also read the real curation files, so a malformed row fails a test before
  it fails a build.

About the robot player (`tests/browser/`):

- `rounds.spec.ts` answers every kind of question right and wrong, by mouse,
  by keyboard alone and by touch on a phone. `deal` finds one real question of
  each kind; `player` knows how each is answered. TypeScript complains if a
  kind of round is missing there.
- `sessions.spec.ts` plays one session of every kind to its end, as it comes.
  TypeScript complains if a kind of session is missing there.
- `speaking.spec.ts` says a sentence and looks at what was understood of it.
  The recogniser is too large to have there, so the page is told what it
  would have said.
- `screens.spec.ts` opens every screen in six sizes of window and looks for
  what sticks out, lies behind something else or says "undefined", with the
  English put away and with all of it shown. Four of the sizes are for fingers,
  and there a button that is too small to be hit is a flaw too. It reads the
  screens from `src/routes`, so a new one is looked at without a line being
  added.
- `lost.spec.ts` takes the connection away, loses Tilde's answers, restarts it
  in the middle of a session and damages the progress file. Every answer has
  to be counted once, or the screen has to say that it is lost. It also goes
  through the backups in Ajustes.
- `first.spec.ts` is a new player's first five minutes, and the placement quiz
  taken again.
- `keys.spec.ts` presses keys that are meant for something else, twice, or too
  soon. `fingers.spec.ts` is what only somebody with a phone or a tablet runs
  into: a keyboard over half the page, Back, and a screen held sideways. With
  keys the robot writes an "ñ" as `n'`, and with a finger by its button.
- Progress to play with is made by Tilde itself before the tests (`setup.ts`),
  so there is no file of it to keep up to date. The voice is a beep.
- Each test has a Tilde of its own over a copy of that progress, so what one
  plays never matters to another. Any error on the page, and any request that
  fails, fails the test, unless the test says which one it `expected`.

**A known problem has a test before it has a fix.** The test says what Tilde
should do, and is marked with the number the problem has in the review of
December 2026: `#[should_panic(expected = "PLAY-03")]` in Rust,
`stillBroken("PLAY-03", …)` in the browser. It passes while the problem is
there, so the checks stay green, and fails when it is mended. Then the mark
goes and the test stays. So look for the number before you mend something:
`grep -rn "PLAY-03" crates tests`. None is left in the browser since January
2027; `stillBroken` is there for the next one.

CI (`.github/workflows/ci.yml`) runs all of these on Ubuntu, plus a build
of the UI, `cargo clippy -D warnings` and a `rustfmt` check of the pipeline
crate, on every pull request and on `master`. A second job installs Tilde as
a server in a bare Debian machine and updates it (`deploy/test.sh`). Run
`scripts/check.sh` before pushing, with `--server` when the server or
`deploy/` changed.

Every week, and when a pull request changes the packages,
`.github/workflows/dependencies.yml` runs `scripts/check-advisories.sh`: is
there a known security hole in them? What the weekly run finds is in an issue.

## Conventions

- **The player's progress is sacred.** Anything that replaces or deletes it
  takes a backup first and validates before it replaces.
- **Schema changes are new migration steps.** Old ones are never edited.
  Going back to an older Tilde afterwards takes the `before-update` copy:
  reverting the commit doesn't undo a migration.
- **A command that writes more than one row does it in one transaction**
  (`db::in_transaction`), and a write that fails is
  reported in the player's language (`db::user_error`).
- **A command that saves may be sent twice.** Word for word the same, it must
  count once: see [Commands](#commands).
- **Only this computer's backups are this computer's** to delete, or to
  recover from without asking.
- **A word's id never changes.** `curation/word_ids.tsv` is committed with
  the database it was written for.
- **Wire types change in two places.** `tilde-core/src/types.rs` and
  `src/lib/contract.ts` must agree.
- **Locks go backup folder → sessions → user → content.** They are taken with `.locked()`.
- **Nothing slow runs while holding a lock**, if it can be avoided: speech
  is made after the locks are released, or in the background.
- **A fix for one word goes in a curation file, not in code.** Code holds
  rules; the lists hold the exceptions.
- **Only the pipeline crate is formatted with `rustfmt`**, and CI checks
  it. The other two crates are not: don't reformat them.
- **Comments say why, not what.** Commit messages say what was broken, what
  changed and how it was tested.

### Where common changes go

| Change | Files |
| --- | --- |
| A new round type | Add a `Round` variant in `types.rs` and `contract.ts`, generate it in `session/rounds.rs` (its options from `options_for`), say which rung a word must be on for it (`Rung::games` in `session/ladder.rs`, and leave it out of `Rung::questions` if it has no right answer), what it grades in `Grades::of` (and in `grade_of` if that is not simply right or wrong), send what was answered as `given`, render it with a component in `lib/components/rounds/` from `play/PlaySession.svelte`, and give it a reveal time in `PLAY_REVEAL_MS` (`sessionFlow.ts`), a name in `GAME_LABELS` (`defs.ts`), a sentence in `disputed.ts` and a way to answer it in `tests/browser/player.ts` |
| A new badge | `all_badges()` in `tilde-core`, and an `award_badge` call where its condition can change (with `?` when inside a transaction) |
| A new box that Spanish is typed into | `TypedAnswer.svelte` for an answer; otherwise `Letters.svelte` under the box, with `autocapitalize="off"` and the like as there |
| A new screen | Its folder in `src/routes/`, with a `<PageTitle>` and its English. The robot player finds it by itself. What opens over the page closes by `closesOnBack`, and a page that can lose something has a `LeaveQuestion` |
| A new setting | `Settings` in `types.rs` and `contract.ts`, `settings()` and `settings_set` in `lib.rs`, and the settings page. One that must hold from the first screen on, as sound does, is also read in `+layout.svelte` |
| Two set phrases that mean nearly the same | `ALIKE` in `phrases.rs` |
| A noun that is said with either article, or with none, so that it shouldn't be asked | `NOT_ASKED` in `session/articles.rs` |
| A set phrase under another wording in the new `content.db` | `REWORDED` in `moved.rs`, so that progress with the old one goes over |
| The layout of `content.db` | `db.rs` in the pipeline, `content.rs`, and `CONTENT_VERSION` in `tilde-core`, which is what makes an older file be refused |
| A verb tense, or when one is worth opening | `TENSES` in `tenses.rs`, and its texts in `src/lib/tenses.ts` |
| A grammar lesson | A file in `crates/tilde-app/lessons/`, written as the top of `lessons.rs` says, and its line in `lessons::FILES` |
| An everyday situation | A few lines in `crates/tilde-app/situations.txt`, as the top of `progress.rs` says. `cargo test -p tilde-app --lib tests::progress` says if a sentence isn't in the dictionary word for word, takes another tense, or comes at the wrong place |
| What is said about a rude word | Its entry in `crates/tilde-app/adults.txt`, as the top of `adults.rs` says. A word that a new `content.db` marks needs one: a test names those without |
| What a level brings | A few lines in `crates/tilde-app/gifts.txt`, as the top of `gifts.rs` says. Only at the end: a gift belongs to the level it was given for |
| A new story | A file in `crates/tilde-app/stories/` and its line in `FILES` (`stories.rs`), then `cargo test -p tilde-app --lib stories`. `cargo test -p tilde-app --lib -- stories::show --ignored --nocapture` prints the words outside its level, and what a tap on each word says |
| A new mission or party piece | An entry in `crates/tilde-app/life/missions.txt` or `pieces.txt`, then `cargo test -p tilde-app --lib life`. An `id` that players have never changes |
| A topic, or its words | A file in `crates/tilde-app/topics/`, written as the top of `topics.rs` says, and its line in `topics::FILES`. Its name is its key, which is stored: never rename one. `cargo test -p tilde-app --lib topics` finds words that the dictionary doesn't have or doesn't teach |
| A schema change | A new step at the end of `db::MIGRATIONS`; for a new table also a line in `db::TABLES`, with the version that brings it. `progress_reset` empties what is listed there |
| Something more that grading changes in a `Session` | The field, and `SessionMark` with it, so a failed save can put it back |
| Anything below that was wrong in a published word | The row that mends it, and one in `curation/promises.tsv`, so that it stays mended |
| A bad English gloss, or a wrong part of speech | A row in `curation/glosses.tsv`: lemma, gloss of at most 48 characters, and the part of speech as an optional third column |
| A wrong Spanish definition | A row in `curation/definiciones.tsv`: lemma and definition, or `-` for none |
| A form taught as a word of its own (*nueva*, *pienso*) | A line in `curation/inflections.txt`, the forms that are no words of their own. Its count goes to the word it inflects, and so does the count of whatever is a form of it |
| A word that is really another one: an old spelling, the same word in another gender | A row in `curation/merged.tsv` |
| A form that should be a word of its own (*muy*, *fuera*) | A line in `curation/lemmas.txt` |
| A noun that goes unseen behind a verb it is written like a form of (*vela*) | A row in `curation/homographs.tsv`: the noun, and how many in a hundred are it |
| An everyday word of Spain that is missing | `curation/wanted.txt` |
| A name, an English word or a misspelling in the list | A line in `curation/exclude.txt`. Such a form counts for nothing, is never a word, and is stored as a form of none |
| A word far too early in the list because its count is another word's | A line in `curation/uncounted.txt` |
| A noun with the wrong gender, or an article where it has none ("mayo") | A row in `curation/genders.tsv`; `-` for no article |
| Two synonyms that aren't | A row in `curation/bad_synonyms.tsv` |
| A set phrase with the wrong meaning, or a missing one | A row in `curation/phrases.tsv` |
| A set phrase not worth showing | A line in `curation/bad_phrases.txt` |
| A wrong pronunciation | `say.rs` if the rule is wrong, a row in `curation/ipa.tsv` if it is that word |
| A verb form that nobody uses | A row in `curation/conjugations.tsv` |
| A rude word in a normal lesson, or a harmless one marked as rude | A line in `curation/registers.tsv` |
| A word wrongly flagged Latin-American | A line in `curation/not_regional.txt` |
| A word, or a way to say something, that Spain doesn't use | A line in `curation/regional.txt` for a word nobody should be taught; in `curation/not_from_spain.txt` for what makes a sentence a poor example |
| A bad example sentence | A line in `curation/bad_sentences.txt` |
| A good example with a wrong or too polite English | A row in `curation/english.tsv`: the Spanish as Tatoeba has it, and what it says |
| A meaning that the build says has no source | Another wording, or a row in `curation/backing.tsv` with who else has it |
| Whatever of these changes what a player reads | Two read it, and `--read` notes it: [WORD_CHECK.md](WORD_CHECK.md) |
| A word that makes a sentence one for the 18+ sessions, or for none; a sentence wrongly judged by such a word | A line in `curation/unfit.tsv` |
| An example under the wrong word because an English form wasn't recognised | A row in `curation/english_forms.tsv` |
| A headword that should be spelled differently | A row in `curation/spellings.tsv`, and a hand edit of `curation/word_ids.tsv`, as its header says |

Every curation file starts with a comment that says what belongs in it and
how a line is written. A change to any of them takes a pipeline rebuild. The two
that start with `read_` are written by the pipeline.
