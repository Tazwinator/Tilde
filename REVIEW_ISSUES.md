# Tilde: list of review issues

Full review of commit `c55b8e4` (31 December 2026): app, server, interface, word data, lesson and story, pipeline, deployment, packaging, CI, tests, docs and licences. Nothing in the project was changed.

The four pull requests open at the time are not covered: [20](https://github.com/Tazwinator/Tilde/pull/20), [21](https://github.com/Tazwinator/Tilde/pull/21), [22](https://github.com/Tazwinator/Tilde/pull/22) and [23](https://github.com/Tazwinator/Tilde/pull/23). Number 23 says it fixes eight of the issues below; they are marked, but its code was not reviewed.

**716 separate issues**, merged from 1,330 reports.

| Severity | Meaning |
|---|---|
| High | Wrong for many players in normal use, progress lost in plausible conditions, a real security hole with a precondition, or a feature that doesn't work |
| Medium | Wrong in less common cases, a real accessibility barrier, wrong teaching on common words, or a risky gap in tests or operations |
| Low | Rare, cosmetic or a small inconsistency |
| Info | Harmless today, worth knowing |

No critical issue was found.

Every one of them was checked a second time by somebody other than its finder, by running it again or by reading the code and data. Of 758 reports checked that way, 2 were refuted and are left out, and 222 needed a detail corrected; the entry then says so under "Second check". Each of the nine high ones was confirmed again by a run of its own.

## Overview

| Area | High | Medium | Low | Info | Total |
|---|---:|---:|---:|---:|---:|
| [Progress, sessions and backups](#progress-sessions-and-backups) | 1 | 5 | 34 | 6 | 46 |
| [Security](#security) | 1 | 7 | 5 | 4 | 17 |
| [Scheduling, placement and what a session contains](#scheduling-placement-and-what-a-session-contains) | 3 | 16 | 28 | 2 | 49 |
| [Playing: rounds, keys and session flow](#playing-rounds-keys-and-session-flow) | 1 | 8 | 17 | 8 | 34 |
| [Home, Explorar, Gramática, Historias, Frases, Estadísticas and Ajustes](#home-explorar-gramática-historias-frases-estadísticas-and-ajustes) |  | 8 | 35 | 9 | 52 |
| [Speech and sound](#speech-and-sound) |  | 6 | 31 | 7 | 44 |
| [Accessibility](#accessibility) |  | 11 | 19 | 2 | 32 |
| [Phones, layout and appearance](#phones-layout-and-appearance) |  | 7 | 34 | 4 | 45 |
| [Wording of the interface](#wording-of-the-interface) |  | 2 | 32 | 4 | 38 |
| [Subtitle and text import](#subtitle-and-text-import) |  | 5 | 17 | 1 | 23 |
| [Word database: words, glosses, definitions](#word-database-words-glosses-definitions) |  | 15 | 37 | 5 | 57 |
| [Word database: sentences and set phrases](#word-database-sentences-and-set-phrases) | 1 | 6 | 16 | 4 | 27 |
| [The lesson and the story](#the-lesson-and-the-story) |  | 1 | 10 | 5 | 16 |
| [Web server and web delivery](#web-server-and-web-delivery) |  | 3 | 15 | 11 | 29 |
| [Installing and updating a server](#installing-and-updating-a-server) |  | 2 | 18 | 8 | 28 |
| [Desktop app and packages](#desktop-app-and-packages) | 2 | 4 | 25 | 9 | 40 |
| [Word-database pipeline](#word-database-pipeline) |  | 1 | 15 | 10 | 26 |
| [CI, scripts, dependencies and toolchains](#ci-scripts-dependencies-and-toolchains) |  | 3 | 13 | 10 | 26 |
| [Tests](#tests) |  | 5 | 18 | 4 | 27 |
| [Code structure and leftovers](#code-structure-and-leftovers) |  |  | 5 | 14 | 19 |
| [Documentation](#documentation) |  | 1 | 8 | 12 | 21 |
| [Licences, credits and privacy](#licences-credits-and-privacy) |  | 1 | 9 | 10 | 20 |
| **All** | **9** | **117** | **441** | **149** | **716** |

### The high ones

1. **DATA-01** Two computers sharing one backup folder delete each other's automatic backups, and recovery takes the other computer's progress
2. **SEC-01** tilde-server sends no X-Frame-Options/CSP frame-ancestors: clickjacking destroys the player's progress
3. **LEARN-01** The placement quiz always asks the same ten words, and most of the hard ones are English cognates, so a near-beginner is placed at B2 with 1,794 words 'known'
4. **LEARN-02** Every word placement marks as known falls due on the same day 180 days later, and from then on newly taught words wait months for their first review
5. **LEARN-03** Any backlog of more than 36 due words starves newly taught words: they are introduced and then not asked again for weeks
6. **PLAY-01** Typing rounds mark correct answers wrong when the player has an English keyboard: no way to enter ñ or accents is offered
7. **SENT-01** Sexual, hateful and violent sentences are served as ordinary examples, one of them sexual and about a child
8. **DESK-01** On Ubuntu, `apt upgrade` replaces the installed Tilde .deb with an unrelated text editor also called `tilde`
9. **DESK-02** The AppImage that `npm run tauri build` makes has no sound at all, so every spoken word, listening round and dictation is silent

## Hand-off

### The project in numbers

About 42,000 lines of code, 15,500 of them tests.

| Part | Lines | Where |
|---|---:|---|
| Rust | 27,400 (11,900 are tests) | `crates/tilde-app` (rules, sessions, progress), `tilde-core` (types, subtitle parser), `tilde-server` (web shell), `tilde-pipeline` (builds the word database), `src-tauri` (desktop shell) |
| Svelte | 5,900 | `src/routes`, `src/lib/components` |
| TypeScript/JS | 3,600 | `src/lib` |
| Frontend tests | 3,500 | `tests/` |
| Scripts, deploy, CI | 1,000 | `scripts/`, `deploy/`, `.github/`, `Dockerfile` |
| CSS and HTML | 300 | `src/app.css`, `src/app.html` |

On top of that: 20,600 lines of hand-kept word lists (`crates/tilde-pipeline/curation`), 2,200 lines of docs and 490 lines of lesson and story text. The word database itself holds 13,633 words and 73,889 sentences and is a release download, not in git.

To work on it: `scripts/fetch-content-db.sh`, `npm ci`, then `scripts/check.sh` runs everything CI runs (`--server` adds the install test and needs Docker or Podman). It needs Node 22.18 and Rust 1.89 or newer, which no file says (CI-04). Read `docs/ARCHITECTURE.md` and the Decisions part of `docs/STATUS.md` first: many things that look odd are deliberate.

### How to use this list

- Numbers such as LEARN-02 are fixed. Line numbers are those of commit `c55b8e4`.
- **Read "Second check" before you apply a fix.** In these the first idea for a fix would do harm or nothing: WORD-02, WORD-09, WORD-08, WORD-14, WORD-05, WORD-03, LEARN-10, LEARN-07, A11Y-13, A11Y-05, SEC-17, SRV-27.
- Look at [pull request 23](https://github.com/Tazwinator/Tilde/pull/23) first. It says it settles SEC-08, DEP-01, DEP-07, DEP-09, DEP-10, DEP-11, DEP-22 and DOC-01. Pull requests 20 to 22 change Home, sessions, Speak and the word cards, so issues there may have moved.

### The tests there are today

630 automated tests, all passing, and one script that installs and updates a real server.

| Kind | Tests | What they do |
|---|---:|---|
| Backend commands (`tilde-app`, `src/tests*`) | 163 | Call the real commands on a temporary progress file and the real word database: sessions, undo 12, lessons 12, stories 11, migrations 7, speaking 6, tenses 5, tricky words 5, articles and phrases 4, a simulated month of play 3 |
| Backend modules (`tilde-app`) | 98 | Session building 39, progress file 15, word lookup 11, backups 7, days 5, reading 5, speech 5, phrases 4, scheduling 3, stories 2, tenses 2 |
| Smoke tests (`tilde-app`) | 4 | A whole session from start to finish |
| Shared code (`tilde-core`) | 28 | Subtitle parser 27, levels 1 |
| Word-database pipeline | 108 | Words 46, sentences 25, Spanish definitions 16, word ids 8, sources 5, database 4, frequency 2, phrases 2 |
| Web server | 11 | Password, static files, backup download, restart |
| Frontend logic (`tests/*.test.ts`) | 218 | Session flow 68; the other 150 cover grading, keys, charts, audio, tenses, stories and so on |
| Install and update (`deploy/test.sh`) | 1 script | A clean Debian machine: install, good update, versions that break, phone messages |

CI runs all of them, plus type checking, clippy and the web build, on every pull request and every push to `master`. The main job takes about four minutes.

**What they cover.** 93 % of the Rust lines and 96 % of the lines in `src/lib/*.ts`. The low spots: `tilde-server/src/main.rs` 60 %, `tilde-pipeline/src/sources.rs` 64 %, `frequency.rs` 76 %, the pipeline's `main.rs` 0 %, `sfx.ts` 47 %, `speaker.ts` 81 %.

**What they don't.**
- No test opens a screen, presses a key or looks at a phone-sized page (TEST-03, TEST-02, TEST-20). The 36 `.svelte` files, 5,900 lines, are only type-checked.
- `src-tauri` has no tests, and no check builds or starts a package (CI-01).
- `api.ts`, the one path from the screens to the backend, is never run (TEST-14).
- The updater's risky paths: an interruption, another address or data folder, two runs at once (TEST-19).

**Coverage is not checking.** 39 of 49 faults put into the backend on purpose pass every test (TEST-05); so do 385 of 1,514 small changes in `src/lib` (TEST-23), and a password check that accepts any password of the right length (TEST-04).

**What makes them fragile.** Each backend command test has 30 seconds of real time, so a busy machine fails healthy code (TEST-06). Three tests fail in the days around a clock change (TEST-25). All 25 frontend test files switch type checking off (TEST-07).

### What kind of issues these are

| Area | Issues | High | Medium |
|---|---:|---:|---:|
| Look, accessibility and wording | 115 |  | 20 |
| Words, sentences, lesson and story | 100 | 1 | 22 |
| Playing and the other screens | 86 | 1 | 16 |
| Pipeline, CI and tests | 79 |  | 9 |
| Server, security and updates | 74 | 1 | 12 |
| Speech and subtitle import | 67 |  | 11 |
| Scheduling, placement and sessions | 49 | 3 | 16 |
| Progress and backups | 46 | 1 | 5 |
| Desktop app | 40 | 2 | 4 |
| Docs and leftover code | 40 |  | 1 |
| Licences and privacy | 20 |  | 1 |

Most of them follow eight patterns. The issues named are examples, not all of them.

1. **A failure is swallowed, or reported as something else.** Around 50 issues. A lost answer is never sent again, a failed read looks like an empty profile, a failed page loads for ever. PLAY-02, DATA-02, PLAY-04, PLAY-06, DATA-09, SCR-01, SCR-15, SCR-10, SCR-13, AUD-18, SRV-02, SRV-06.
2. **Right on day one, wrong after months.** Rules were tried on new or steadily played profiles, not after a holiday, after placement or with years of data. LEARN-02, LEARN-03, LEARN-15, LEARN-05, LEARN-13, AUD-12.
3. **Word data goes in without being screened.** Wiktionary, Tatoeba and word counts are trusted, and hand-kept lists fix single words afterwards. SENT-01, WORD-05, SENT-02, SENT-03, WORD-01, WORD-09, WORD-08, WORD-12, WORD-10.
4. **Screens were tried with a mouse, in one window size, with sight and hearing.** PLAY-03, PLAY-09, PLAY-08, A11Y-10, A11Y-09, A11Y-07, LOOK-01, LOOK-04, LOOK-05, SCR-05.
5. **Built but never started.** Packages, macOS speech and older browsers are offered and were not run. DESK-01, DESK-02, DESK-04, AUD-01, CI-03.
6. **The unusual setup or moment is not thought through.** Power cuts, moved folders, two computers, a host name for an address. DATA-01, DATA-06, DATA-28, DATA-04, DEP-01, DEP-02, SRV-01.
7. **Input from outside is believed.** Requests, backups and subtitle files. SEC-06, SEC-07, SEC-01, SEC-04, DATA-25, IMP-03, IMP-04, IMP-01.
8. **One fact is kept in several places by hand.** Types, limits, level scales, copied components. TEST-01, CODE-04, LEARN-04, CODE-03, CODE-02.

### How to have fewer of them

In order of what each would have caught.

**1. Tests in a real browser** (patterns 1 and 4; the play, screen, accessibility and layout areas hold 163 issues)
- Playwright against `tilde-server` works as it is: set `TILDE_ADDR`, `TILDE_DATA_DIR`, `TILDE_CONTENT_DB` and `TILDE_WEB_DIR`, and put a prepared `tilde_user.db` in the data folder. This review ran that way.
- Keep three profiles in the repository: empty, about 120 words, about 1,500 words with a backlog.
- First set: each round type answered right and wrong, by mouse and by keyboard only; every page opened at 1160x780, 940x620, 800x600, 390x844, 844x390 and 320x640; no sideways scrolling and no control outside the window.
- In each: axe with no serious finding, a page title of its own, and the focus somewhere sensible after every step.
- Would have caught PLAY-03, PLAY-09, PLAY-08, PLAY-07, A11Y-10, A11Y-03, A11Y-06, LOOK-01, LOOK-02, LOOK-03, LOOK-04, LOOK-05, SCR-05, SCR-02.

**2. A gate for the word data** (pattern 3; 84 issues)
- Before anything else, make the pipeline safe to run: PIPE-01 (compare ids before writing, and fail) and PIPE-03 (refuse options it doesn't know).
- Stop the build on a list of obscene, sexual and hateful terms, in the Spanish and in the English, for words, sentences and phrases alike.
- Report for reading: new or changed glosses, definitions, genders and first examples among the 3,000 commonest words; words whose rank is far from their own count (WORD-15); glosses that contain their own word (LEARN-14); nouns whose first example is a verb (LEARN-07).
- Have a native speaker read the first 3,000 words with their first examples once, and the lesson and the story (LES-16).
- Would have caught SENT-01, WORD-05, WORD-01, WORD-02, WORD-10, SENT-03, WORD-09, WORD-08, WORD-12.

**3. One way to handle failure** (pattern 1)
- In `api.ts`: an answer that can't be read is a failure, never `null`. In `sessionFlow.ts`: keep an answer until the server has it, and send it again before the next one and before the end.
- Every screen has three states: loading, failed with "try again", and loaded. One component for all of them.
- In the backend: a read that fails returns an error, not a zero. An unknown session is an error, not a success.
- Test it by making each command fail, time out and answer half, once per screen.
- Would have caught PLAY-02, DATA-02, PLAY-04, PLAY-06, SCR-01, SCR-15, SCR-13, SCR-10, DATA-09.

**4. Simulated players over a year** (pattern 2)
- `crates/tilde-app/src/tests/progression.rs` already plays a month without a break. Add: three weeks away, two years of play, placement at the top, a player who gets a third wrong, one session a day and five.
- Assert what the README promises: a new word comes back within days, the number due stays payable, no day has a wall of reviews.
- The simulator behind the decisions in STATUS.md is not in the repository (LEARN-48); add it or replace it with this one.
- Would have caught LEARN-02, LEARN-03, LEARN-15, LEARN-05, LEARN-13, PLAY-05.

**5. Nothing ships that was not built and started** (pattern 5)
- In CI: `docker build` and a health check; `tauri build` for the .deb and the AppImage, install, start under Xvfb, play one clip (CI-01).
- Give every build its own version (DESK-05) and the package a name of its own (DESK-01).
- Protect `master`, and let servers follow only what CI has passed (SEC-02).
- Watch dependencies: Dependabot alerts, `npm audit` and `cargo deny` once a week (CI-02).

**6. Check values, not lines** (pattern 8 and TEST-05)
- Generate `contract.ts` from `types.rs`, or compare the JSON of every command with it (TEST-01).
- One table test for all badges at their limit and just below; one profile whose Home, Estadísticas and word card are compared field by field.
- Run `cargo mutants` on `deck.rs`, `score.rs`, `day.rs`, `backup.rs` and the server's password check now and then, and add a test for what survives.

**7. A short list for every pull request**
- What happens when this call fails, and does the player see it?
- What does it look like after a year, and after a month away?
- Does it work with the keyboard only, at 390 px, and with a screen reader?
- Is this number or name written anywhere else?
- Does README, SERVER.md or ARCHITECTURE.md still tell the truth?

### Suggested order of work

| Step | What | Issues |
|---|---|---|
| 0 | Decide on pull request 23, then check its eight issues again | DEP-01, SEC-08, DOC-01 and the marked ones |
| 1 | Small changes with a large effect | SENT-01 (block the sentences, rebuild), SEC-01 (one header), SEC-07 (one dependency), SEC-06 (refuse list bodies), PLAY-06 (an unreadable answer is a failure), SRV-01 (host names in the health check), CI-02 (alerts on), SEC-02 (protect `master`) |
| 2 | Never lose progress or an answer | Backups: DATA-01, DATA-04, DATA-03, DESK-03, DATA-05, DEP-02. Recovery: DATA-06, DATA-28, SRV-03. Answers: DATA-02, PLAY-02, PLAY-04 |
| 3 | The browser tests and the year-long simulation, before the changes they protect | TEST-03, TEST-02, TEST-05 |
| 4 | Scheduling and placement | Due dates and backlog: LEARN-02, LEARN-03, LEARN-15. The quiz: LEARN-01, LEARN-19. Checking known words: LEARN-05, LEARN-13 |
| 5 | Typing, keyboard, screen readers and phones | Typing and keys: PLAY-01, PLAY-03, PLAY-09, PLAY-08. Screen readers: A11Y-08, A11Y-10, A11Y-09, A11Y-02. Hearing: A11Y-07. Phones: LOOK-04, LOOK-05, LOOK-01 |
| 6 | Word data, collected into one rebuild | PIPE-01 first, then the WORD and SENT areas |
| 7 | Desktop packages, if they are to be handed out | DESK-01, DESK-02, DESK-04, DESK-05, LIC-02 |
| 8 | The rest, area by area, when that code is open anyway | Low and Info |

### Decisions only the owner can make

- What a sentence may be about, and where the line is (SENT-01, SENT-04).
- Whether new words stop while reviews are waiting (LEARN-15), and whether "never a backlog" stays in the README.
- How somebody with an English keyboard is meant to type ñ and accents (PLAY-01).
- Whether to keep an MCER level at all: ten words can't measure one (LEARN-04, LEARN-01).
- How much English a beginner gets on the screens (COPY-01, COPY-02).
- Whether listening can be switched off, as speaking can (A11Y-07).
- Whether servers may install whatever is on `master` (SEC-02).
- Whether desktop packages are to be offered, and under which name (DESK-01, DESK-07).
- What replaces the speech engine, whose project has ended (AUD-06).
- Whether players are told that an AI model wrote the lesson, the story and many definitions (LIC-17).


## Progress, sessions and backups

#### DATA-01 · High · Two computers sharing one backup folder delete each other's automatic backups, and recovery takes the other computer's progress

- **Where:** `crates/tilde-app/src/backup.rs:136-167, 293-303, 441-470 …`, `crates/tilde-app/src/lib.rs:1459-1473`, `src/routes/settings/+page.svelte:315`
- **Problem:** Ajustes tells desktop players with several computers to pick a synced folder and says the progress will then be on all of them. Nothing is synced: only backups land there, and nothing in a backup's name or meta.json says which computer made it. prune() keeps the 10 newest tilde-auto-\* files whoever wrote them, and recover_newest() restores the newest one whoever wrote it. Choosing the folder on a new computer also writes an automatic copy of the still empty profile at once, which goes to the top of the list and pushes the oldest real copy out.
- **Effect:** In the setup the app itself recommends, the computer played less has no automatic backups left after ten sessions elsewhere, and if its file is damaged it silently becomes the other computer's profile.
- **Shown by:** Ran two tilde-server instances whose device.json pointed at one folder. A (1,503 words) played 3 sessions, then B (131 words) played 10: all of A's copies were gone (cards in the copies left: 130..121). Then A's cards page was damaged and A restarted: the log said 'Hemos recuperado tu copia de seguridad' and A had 130 cards. Second test, a Rust example calling backup_folder_set on a fresh profile with a folder holding 10 real 184 KB copies: a 1.5 KB empty copy became the first in the list, the oldest real one was deleted, and restoring the first one listed gave 0 words.
- **Fix:** Put a device id in device.json, in the file name and in meta.json. Prune and auto-recover only this device's copies, and show the device and the number of words in the list. Don't write an automatic copy of an empty profile when a folder is chosen.

#### DATA-02 · Medium · Answers to a session that was dropped are thrown away silently with a success reply, also on the server

- **Where:** `crates/tilde-app/src/lib.rs:267-272, 287-291, 635-652`, `crates/tilde-server/src/main.rs:180-190`
- **Problem:** round_submit answers Ok with 0 XP for a session id it does not know, and session_finish returns an all-zero summary. tilde-server's `refuse` turns that into an error only for ids from before the last restart. It does not cover the other two ways a live session disappears: begin() drops any session not answered for 6 h (STALE_S) as soon as another one starts, and a restore or reset on another device clears them all. The comment "There is one window, so one session being played at a time" does not hold for the server.
- **Effect:** The player finishes the rest of a session for nothing: no grades, no XP, and an empty summary, without being told.
- **Shown by:** tilde-server run with an accelerated clock: started a standard session and answered 2 rounds; 7 (fake) hours later started a second session; rounds 2 to 5 of the first all returned HTTP 200 with {xpGained:0, combo:0}, and session_finish returned rounds 0, xp 0.
- **Second check:** True as written. The neutral reply to an unknown session is documented (ARCHITECTURE.md, round_submit) and pinned by the tests a_stale_session_or_a_repeat_submit_grades_nothing and an_abandoned_session_is_dropped_when_a_new_one_starts, so the fix is simplest in the server's `refuse`; if done in tilde-app, those tests and the doc change too.
- **Same root, also seen as:** Answers to a session the backend has dropped are accepted with 200 and thrown away: after any restore attempt, even a refused file, after a reset, or after a pause of six hours; Answers to a session dropped after six idle hours, or cleared by a restore or reset, are silently thrown away; The play screen can't tell that its session is gone: answers are praised and silently discarded, or asked to the end after a restart; Answers to a session the server has dropped are silently thrown away for the rest of the session; Answers to a session the server has dropped are accepted without a word, and the page ends in "¡Sesión completada!" with 0 XP; After a restore or reset, a session still open on another device goes on to the end with nothing saved and no message; Answers to a session the server has dropped are accepted with 200 and thrown away; it ends in '¡Sesión completada! 🎊' with 0 XP; Answers to a session the server has dropped return 200 and are thrown away without a word
- **Fix:** Tell "unknown session" apart from "already answered": return an error for an id that is not in `sessions`, at least in tilde-server (check the map in `refuse`, not only first_session). Reserve the neutral reply for repeat submits.

#### DATA-03 · Medium · The automatic backup runs while the sessions/progress locks are held, so a slow backup folder freezes every command

- **Where:** `crates/tilde-app/src/lib.rs:635-761, 922-950, 1459-1478 …`, `docs/ARCHITECTURE.md:86-90`
- **Problem:** session_finish calls state.back_up(&user) (VACUUM INTO + zip + fsync into the backup folder) while it still holds the `sessions` and `user` mutexes. story_finish does it holding `user` and `content` (the `content` guard lives to the end of the function). backup_folder_set and backup_export hold `user` over the same work, and srt_import holds `user` for the whole match-and-insert of a file. Any other command that needs one of those locks waits. The backup folder may be a synced or network folder (Ajustes recommends one, and src-tauri/src/lib.rs says it "may be a slow network or synced one").
- **Effect:** With a slow or hanging backup folder the end of every session or story stalls the app or server: answers in another tab, Home and the health check all wait.
- **Shown by:** Release tilde-server with an LD_PRELOAD shim that makes fsync take 6 s only for files under /backups/. session_finish took 6.06 s, and settings_get waited 6047 ms, session_start 6.3 s and /healthz 6.2 s meanwhile.
- **Second check:** The defect stands; the scope and the fix need two notes. (a) It takes a slow mount (SMB, NFS, rclone). The Syncthing, Nextcloud or Dropbox folders that Ajustes suggests are normally local, and there the backup itself took well under 0.3 s here. (b) The fix must keep backups from overlapping.
- **Same root, also seen as:** Every command waits while a backup is written, so a slow or hung backup folder freezes all of Tilde; The automatic backup is written with the sessions and progress locks held, so a slow or hung backup folder freezes all of Tilde; With years of mined subtitles, the backup after each session holds up every command for seconds, and each import reads all earlier sentences again
- **Fix:** Take the snapshot (VACUUM INTO, a local file) under the `user` lock, then drop all locks before zipping and writing into the backup folder. Release `sessions` right after removing the session, and `content` before backing up in story_finish. Match subtitle sentences before locking `user`. Correct the comment and ARCHITECTURE.md.

#### DATA-04 · Medium · Backups are ordered by the local wall-clock time in their name, so after a clock or time-zone change new automatic backups are deleted at once or an older one counts as the newest

- **Where:** `crates/tilde-app/src/backup.rs:18, 146-155, 165 …`
- **Problem:** The stamp is local time without an offset, and list() trusts it before the file's own date. If ten automatic backups were made while the clock was ahead, each new one sorts last and is pruned by the write that made it, which still counts as a success. In the hour repeated in autumn, or after moving to a time zone further west, an older copy sorts as the newest. exported_at (UTC) is in meta.json but nothing reads it.
- **Effect:** Automatic backups can silently stop being kept until the clock catches up, and a recovery can lose more play than it has to.
- **Shown by:** Unit test: with ten tilde-auto-203001dd files present, a finished session left the same ten, its own backup was gone and last_error was None.
- **Fix:** Stamp in UTC or with the offset, sort by meta.exported_at or file time when they disagree, and never let prune delete the file that was just written.

#### DATA-05 · Medium · The desktop app leaves the latest progress in tilde_user.db-wal when it closes, though the docs say it is all in one file

- **Where:** `src-tauri/src/lib.rs:395-396`, `docs/ARCHITECTURE.md:237-238`
- **Problem:** When the window closes the process ends without closing the connection, so there is no checkpoint and the -wal file stays. SQLite moves it into the main file only every 1000 pages (about 4 MB), so the main file can be several sessions behind for good. ARCHITECTURE.md says 'All progress is in this one file'.
- **Effect:** Whoever copies or syncs only tilde_user.db after closing Tilde gets a file that misses the latest play. Tilde itself reads the WAL at the next start and loses nothing.
- **Shown by:** Desktop binary under Xvfb: chose 'Español primero' in Ajustes, then closed the window with WM_DELETE.
- **Second check:** Wording only: the main file is not behind 'for good'. It catches up each time the WAL passes about 1000 pages, then falls behind again. Nothing is lost for Tilde itself.
- **Fix:** Run PRAGMA wal_checkpoint(TRUNCATE) on RunEvent::Exit (or after each automatic backup), and say in the docs that -wal belongs to the file.

#### DATA-06 · Medium · A missing or zero-byte progress file starts a new player without a word, and ten sessions later the real automatic backups are gone

- **Where:** `crates/tilde-app/src/db.rs:237-244, 180-195`, `crates/tilde-app/src/lib.rs:1541-1548`, `src/routes/settings/+page.svelte:310-311`
- **Problem:** SQLite takes a file of 0 bytes, or none, for a valid empty database: quick_check says ok, no tables are found, and open_progress creates a fresh profile. Nobody checks whether the backup folder already holds this player's copies, so there is no message and no recovery. That is the hazard the comment on open_progress describes ('every session played on the empty database in between would push an automatic backup of real progress out'), handled for damaged files only.
- **Effect:** The player lands on the placement quiz with no hint that their progress can be restored, and playing on destroys the automatic copies.
- **Shown by:** Veteran profile (1,502 words) plus one session, server stopped, then the file deleted or truncated to 0 bytes: restart gave 0 words, placement null and nothing in the log, with the auto copy still in backups/.
- **Fix:** When the database is new or empty but the backup folder has copies, treat it like damage: recover the newest or ask, and tell the player. At least don't prune copies older than the new database.

#### DATA-07 · Low · Restoring from the browser takes about 40 times the zip's size in server memory

The zip is sent as a JSON array of numbers and parsed into a serde_json::Value tree before it becomes a Vec&lt;u8>, so each byte costs a whole Value on top of about 3.6 bytes of request text.  
**Also:** A request body can take about 40 times the size of the restored file in memory, so a 60 MB file outgrows the recommended 2 GB container; backup_import as a JSON array of numbers takes about 38 bytes of memory per byte of backup; One large request after login can use up the server's memory: a restore body takes 18 times its size; A restore is uploaded as a JSON array of numbers, 3.6 times the file's size, which a proxy with a 1 MB body limit rejects; A restore from the browser sends the zip as a JSON list of numbers, which caps it at about 70 MB and can outlast the 30 s timeout  
**Fix:** Take the backup as a raw application/zip body on a route of its own, with a limit of some tens of MB.  
`src/lib/api.ts:258-260`, `crates/tilde-server/src/main.rs:167, 222-229, 388-389`

#### DATA-08 · Low · "Reiniciar" does not start a word over: its old answers put it back on the higher rungs, and its article is asked, at once

word_reset deletes the card and the gender item but keeps `reviews`, which other rules read as if they belonged to the new life of the word.  
**Second check:** The title overstates one part: the word starts again on Meet and moves up to Hear only from the next session after one right answer, skipping the 'on a later day' step.  
**Fix:** Remember when the word was reset (a column, or a marker row in `reviews`) and have ladder.rs, articles.rs and tricky.rs ignore older reviews.  
`crates/tilde-app/src/lib.rs:1088-1100`, `crates/tilde-app/src/session/ladder.rs:105-118` +1

#### DATA-09 · Low · A failed read of the progress looks like an empty profile (0 XP, "Turista", placement quiz) or a panic, never like an error

Reads swallow every SQLite error (unwrap_or(0), .ok(), unwrap_or_default).  
**Second check:** The silent zeros and the false 'never placed' are true as written. The panic part is not.  
**Fix:** Return Result from the read commands Home depends on (profile_get, placement_status, badges_list) and show db::user_error.  
`crates/tilde-app/src/lib.rs:131-148, 154-175, 954-958 …`, `crates/tilde-app/src/deck.rs:305-319` +1

#### DATA-10 · Low · Badges earned by importing subtitles are never announced

srt_import awards 'Minero' and 'Veta Rica' but its report does not say so, and the page shows nothing.  
**Fix:** Return newBadges in ImportReport and pass them to celebrate().  
`crates/tilde-app/src/lib.rs:1170-1180`, `src/routes/sentences/+page.svelte:47-68`

#### DATA-11 · Low · Saving one setting overwrites all of them with what that page had loaded, undoing a change made on another device

settings_set always writes all four settings, and the page sends its whole copy for every click.  
**Fix:** Accept partial settings (Option fields) and send only the one that changed, or reload the settings before saving.  
`crates/tilde-app/src/lib.rs:1414-1425`, `src/routes/settings/+page.svelte:61-73`

#### DATA-12 · Low · On a server, the message about damaged progress tells the player to close and reopen Tilde, which does nothing there

'Cierra y vuelve a abrir Tilde: lo apartará sin borrar nada y recuperará tu última copia' is true of the desktop app.  
**Second check:** The advice is wrong on a server, but a restart is not the only way out. Restoring a backup in Ajustes works on a damaged live database (documented in ARCHITECTURE 'When one fails', tested by a_restore_works_when_the_live_progress_is_damaged).  
**Fix:** Have the server word it as restarting the service, or run the set-aside and recovery itself when it meets SQLITE_CORRUPT.  
`crates/tilde-app/src/db.rs:387`, `crates/tilde-app/src/backup.rs:253` +1

#### DATA-13 · Low · Two restores within one second overwrite or delete the safety copy of the original progress

Backup names have a resolution of one second, and rename replaces an existing file. A second restore in the same second writes its copy over the first one's.  
**Second check:** It is not only restores: two resets in one second do the same, and worse. On a real server with 120 words, two progress_reset requests in the same second left a single tilde-before-reset zip holding 0 cards.  
**Fix:** Create the target without overwriting and add a counter to the name when it exists.  
`crates/tilde-app/src/backup.rs:175-176, 224, 432`

#### DATA-14 · Low · A content.db damaged outside the `words` table passes the check at start, and then no session can be started

`ContentDb::open` reads one row and the ids of `words`. A damaged page in sentences, links or forms is not noticed.  
**Second check:** The fix is cheap: `PRAGMA quick_check` on the 60 MB file took 0.1 s here and reports this damage, so it can run in `ContentDb::open` itself.  
**Fix:** Run `PRAGMA quick_check` on content.db in the warm-up thread or at start and report a failure as an unusable dictionary; return an error from `reading()` rather than panic.  
`crates/tilde-app/src/content.rs:44-55, 612-613`, `docs/ARCHITECTURE.md:1014`

#### DATA-15 · Low · One lost answer leaves a grammar lesson unfinished, and the summary celebrates without saying so

A submit that fails is reported in a toast and never sent again. finish_lesson then finds fewer answered rounds than the session has and returns None.  
**Second check:** The facts stand. At the moment of the failure a toast does say 'Algo ha fallado 😕 No se puede conectar con Tilde', but not that the lesson can no longer be finished.  
**Also:** A lesson or tense check played to the end can end as "not finished" or "not passed" with no word about the save that failed; A failed session_finish is never retried, so a completed lesson or passed tense check is thrown away while the screen says nothing was lost; If the tense check's result can't be written, a perfect 5 of 5 is reported as not passed  
**Fix:** Send failed submits again before finishing. When a lesson session ends without `lesson` in its summary, say that it could not be noted as finished.  
`crates/tilde-app/src/lib.rs:829-842`, `src/lib/sessionFlow.ts:364-371` +1

#### DATA-16 · Low · A restore or reset that is refused still kills the session being played

restore_from and progress_reset clear state.sessions before anything has been checked.  
**Fix:** Clear the sessions only once the restore or reset has succeeded: hold the `sessions` lock across it, which keeps the lock order, and clear at the end.  
`crates/tilde-app/src/lib.rs:1480-1493, 1505-1510`

#### DATA-17 · Low · The "De Vuelta" badge is given for opening a session without playing, and missed by players who really came back

The check looks at the latest event older than the newest one, assuming the newest is the session just finished.  
**Second check:** The case 'even somebody who played yesterday' is narrow. The badge is given once, so yesterday's return would normally have earned it already; it only happens if what was done yesterday was a story or a session whose tab was closed.  
**Fix:** Remember the time of the latest practice before this session's row is created (for example in Session), require `played`, and compare with that.  
`crates/tilde-app/src/lib.rs:706-716`

#### DATA-18 · Low · Coming back through a story forfeits the "De Vuelta" badge, and story minutes earn no badge until the next session

Badges are checked only in session_finish. The return-trip check takes the last PRACTICE event before the current one, and stories are PRACTICE.  
**Second check:** Two corrections. (1) "Badges are checked only in session_finish" is too broad: combo badges are awarded in score_round and the mining badges in srt_import.  
**Also:** Time spent reading stories counts for the minutes badges, but finishing a story never checks them; Badges that depend on time or absence ignore stories: 'De Vuelta' is lost if a story is read first  
**Fix:** Move the badge checks that depend on time and absence into a helper that both session_finish and story_finish call, and return the badges in StoryDone.  
`crates/tilde-app/src/lib.rs:706-716, 922-951, 689-700`

#### DATA-19 · Low · Badges for finishing sessions are given without finishing any: "Perfecta" after 5 of 43 rounds, "Termina 10 sesiones" for intro cards alone

session_finish is also what ✕ → Salir and leaving the page call, and it does not check how much was played. perfect-session ("Termina una sesión sin un solo fallo") only needs 5 answers …  
**Second check:** The defect stands; the fix needs care. The backend never hears of skipped rounds (sessionFlow.skip sends nothing), so 'minus skipped rounds' can't be computed there today: leave rounds of type speak out of the comparison, or send the skip.  
**Fix:** For perfect-session require answered.len() == rounds.len() (minus skipped rounds).  
`crates/tilde-app/src/lib.rs:677-705`, `crates/tilde-app/src/session/score.rs:165-169`

#### DATA-20 · Low · A reset that fails leaves its 'before-reset' copy as the newest backup, which then blocks automatic recovery

restore() removes its safety copy when the restore fails, because 'kept, it would be the newest backup, the one recover_newest stops at'. progress_reset has the same situation (the copy is written, then the transaction fails on a busy file, a full disk or an I/O error) and keeps the copy.  
**Fix:** Remove the copy when the transaction fails, as restore() does.  
`crates/tilde-app/src/lib.rs:1505-1520`, `crates/tilde-app/src/backup.rs:428-434, 447-452`

#### DATA-21 · Low · A few damaged header bytes make Tilde refuse to start, crash or call the file 'from a newer Tilde', without ever trying a backup

quick_check doesn't look at user_version or the file-format bytes. A damaged user_version is taken for a newer schema and refused for good; a negative one is cast to usize and panics when slicing MIGRATIONS; one that is too low ends in a raw 'table items already exists'.  
**Second check:** The finding stands, but two parts of the fix would do harm. (1) 'A failed migration of an old version is damage' must not be blanket: a migration also fails on a full or busy disk or a stray table, and the test a_change_that_fails_leaves_no_copy_behind (tests/update.rs:109-120) requires such a file to stay where it is.  
**Also:** A negative user_version makes startup panic, and under the shipped systemd unit each retry leaves another permanent backup; A progress file or backup with a negative user_version makes migrate() panic instead of giving a message, and each start leaves another permanent backup  
**Fix:** Treat a user_version outside 0 to a plausible maximum, a failed migration of an old version and 'unsupported file format' as damage.  
`crates/tilde-app/src/db.rs:280-300, 216-228, 123-125`

#### DATA-22 · Low · A progress file that Tilde may read but not write opens as if all were well: healthz says ok and every answer fails

SQLite opens a file it can't write as read-only. For a file already in WAL mode at the current schema, connect(), quick_check and migrate() need no write, so startup succeeds.  
**Fix:** Check that a write works at startup (Connection::is_readonly, or an empty BEGIN IMMEDIATE), refuse with a message about permissions, and have healthz look at the same.  
`crates/tilde-app/src/db.rs:137-145, 216-228, 385-391`, `crates/tilde-server/src/main.rs:278-289`

#### DATA-23 · Low · A session that is being made while a restore or reset runs survives it, and its rounds are graded into the new progress

restore_from and progress_reset clear the sessions first and then wait for the user lock.  
**Second check:** The race is real but neither suggested fix closes it. session_start releases the user lock before begin() takes the sessions lock.  
**Fix:** Clear the sessions while holding the sessions lock through the whole replacement, or clear them again after it.  
`crates/tilde-app/src/lib.rs:1480-1483, 1505-1507, 215-224`

#### DATA-24 · Low · Finishing a session moves all of it to the moment of finishing, even days after the last answer

session_finish calls save_session_event, which sets events.ts = now although nothing was played since the last answer.  
**Second check:** It happens when the player leaves the old session inside the app: ✕ → Salir, or a click on another screen.  
**Fix:** Do not touch `ts` in session_finish: update only words_known in the meta, or use session.last_active as the timestamp.  
`crates/tilde-app/src/lib.rs:586-604, 658-666`

#### DATA-25 · Low · A restore checks only table names: a backup with other columns, or with triggers, is accepted and leaves Tilde broken or losing data

unpack() runs integrity_check and looks for tables by name. It doesn't compare columns and doesn't refuse triggers, views or extra tables, which then live in the progress file, survive 'Reiniciar progreso' and travel in every later backup.  
**Second check:** 'A profile that no screen opens' is too strong. Inicio, sessions and Estadísticas fail, but Ajustes still loads its settings and the list of backups, because the call that panics there (disputed_list) is the last one.  
**Fix:** Compare sqlite_master with a freshly migrated database (tables, columns, indexes, no triggers or views), or copy the rows of the known tables and columns into a new database.  
`crates/tilde-app/src/backup.rs:326-371`, `crates/tilde-app/src/db.rs:123-125`

#### DATA-26 · Low · With the chosen backup folder unreachable, Tilde neither lists nor recovers from the default folder, even though the copy before an update may be there

before_update falls back to the default folder when the chosen one can't be written, but describe(), sweep_stale and recover_newest look only in the chosen one.  
**Second check:** The defect stands, but the fix needs care. Before-reset and before-restore copies go only to the chosen folder.  
**Also:** Recovery after damage looks only in the chosen folder, and while that is unavailable neither restore nor reset works; Restore and reset are refused when the backup folder can't be reached, although the copy before an update falls back to the default folder  
**Fix:** List and recover from both folders when they differ, and mark where each copy is.  
`crates/tilde-app/src/backup.rs:241-245, 123-133`, `crates/tilde-app/src/lib.rs:1543-1546`

#### DATA-27 · Low · A session played while the clock is years off distorts cards, statistics and the welcome-back banner for good

Nothing checks the clock before it is written to the progress. Tilde is meant to work offline, so a PC with a dead clock battery, or a small board without a real-time clock and without network time, can play with a clock at 1970 or 2000.  
**Second check:** The effects of a wrong clock are as described. But After=time-sync.target alone changes nothing on Debian 13: systemd-time-wait-sync must be enabled too, it is skipped in containers, and on a machine without network time it would hold Tilde back for ever.  
**Also:** Answers given while the clock was ahead park their words for years, and nothing repairs it  
**Fix:** Refuse or warn when the clock is before the build date or before the newest saved event, ignore events in the future in the statistics, and add After=time-sync.target to tilde.service.  
`crates/tilde-app/src/deck.rs:81-88`, `crates/tilde-app/src/lib.rs:170-172, 1326-1331` +2

#### DATA-28 · Low · A recovery after damage that is interrupted or runs out of disk space is never finished: the next start is an empty profile, with no message, while good backups lie beside it

Setting a damaged file aside is a rename, then a new empty database, then recover_newest, and nothing records that a recovery is owed.  
**Second check:** The facts stand; the severity is lower. It takes a damaged file and, in the same start, a kill within a fraction of a second or an almost full disk.  
**Fix:** Build the recovered database in a side file and rename it into place last, or leave a 'recovery pending' marker that is removed only when recovery is done.  
`crates/tilde-app/src/lib.rs:1541-1548`, `crates/tilde-app/src/db.rs:255-268, 237-245` +1

#### DATA-29 · Low · A full disk during a restore or recovery is reported as 'La copia está dañada'

Every error while unpacking, writing to the local disk included, gets the text 'La copia está dañada: {e}', with the English OS message after it.  
**Fix:** Tell errors of writing dest (say 'No queda espacio en el disco') from errors of reading the zip.  
`crates/tilde-app/src/backup.rs:342-343, 346-353`

#### DATA-30 · Low · An unreadable device.json silently moves the backups back to the default folder, and the file is written without fsync

device() turns any read or parse error into an empty map, so the chosen folder is forgotten without a log line or last_error. save_device writes and renames without sync_all, so a power cut right after the first choice of a folder can leave an empty file.  
**Fix:** Log and show a problem when device.json exists but can't be read, and sync the temporary file before the rename.  
`crates/tilde-app/src/backup.rs:70-83, 89-95`

#### DATA-31 · Low · A chosen backup folder that is missing is made again without a word, so with a share not mounted the backups go to the local disk and count as saved

write() and describe() (even just opening Ajustes) call create_dir_all on the chosen folder.  
**Second check:** The finding stands, but the fix is not enough. If the chosen folder is the mount point itself, or already exists empty under it, it is not missing when the share is away and the backups still land on the local disk.  
**Fix:** Create the folder only when it is chosen. If it is missing later, set last_error ('la carpeta no está') and use the default folder.  
`crates/tilde-app/src/backup.rs:174, 123-126`

#### DATA-32 · Low · When tilde.lock can't be opened because of its owner, a second server starts on the same data directory

lock_instance returns Ok(None) for any error on opening the lock file, 'permission denied' included, though the reason given is network file systems that can't lock.  
**Fix:** Treat PermissionDenied as an error to report and stop on, or open the file read-only for the lock (flock works on a read-only descriptor).  
`crates/tilde-app/src/lib.rs:1582-1603`, `docs/SERVER.md:200-201`

#### DATA-33 · Low · Safety copies are renamed into place without syncing the folder before the old progress is overwritten, migrated or deleted

write() syncs the zip but not the directory after the rename. The new database state is synced to its WAL right after.  
**Second check:** Confidence is now proven, with a narrower scope. With the default folder on the same ext4 as the database, the database's own fsync commits the rename and nothing is lost.  
**Fix:** On Unix, open the backup directory and call sync_all on it after the rename.  
`crates/tilde-app/src/backup.rs:223-224, 425-428`, `crates/tilde-app/src/db.rs:245-246` +1

#### DATA-34 · Low · /healthz says ok while no session can start or nothing can be saved, and updates are accepted on its word

The health check only runs PRAGMA user_version. It ignores whether the progress can be written, whether its tables can be read and whether the word database works. tilde-update (`starts`) and Docker's HEALTHCHECK rely on it alone.  
**Fix:** Have healthz (or a deeper check for the updater) try a write transaction that is rolled back, read one row from cards and events, and confirm that the reading index was built.  
`crates/tilde-server/src/main.rs:276-289`, `deploy/tilde-update:45-56` +1

#### DATA-35 · Low · With the progress file locked, session_finish takes over a minute and blocks every other command

Each badge is its own INSERT OR IGNORE, which needs the write lock and waits the full 5 s busy timeout, one after another, with the sessions and user locks held.  
**Fix:** Write the session row and all badges in one transaction, so the busy timeout is paid once, or stop after the first busy error.  
`crates/tilde-app/src/lib.rs:635-761`, `crates/tilde-app/src/session/score.rs:132-138` +1

#### DATA-36 · Low · Problems with the backup folder's settings and listing are swallowed without a log line

A device.json that can't be read or parsed counts as "no folder chosen": backups go to the default folder without a word instead of the synced one.  
**Fix:** Tell a missing file from a broken one, log it and set lastError. Return the read_dir error from list().  
`crates/tilde-app/src/backup.rs:70-75, 89-95, 136-139 …`

#### DATA-37 · Low · The update that brought verb tenses closed all but the present for existing players, without telling them

Migration 3 creates `finished` empty and nothing fills it from what the player had been practising.  
**Fix:** In a next migration, or once at startup, open the tenses that such a player has the words for (Tense::words), or show a one-time note on Home that links to Gramática.  
`crates/tilde-app/src/db.rs:66-106`, `crates/tilde-app/src/tenses.rs:101-112` +1

#### DATA-38 · Low · Due dates are stored as 04:00 of the zone the answer was given in, so after a move or a corrected TZ cards come due at the wrong hour

due_after() saves an absolute instant, the start of the due day in today's zone, and everything compares it with now.  
**Second check:** The defect is as described, but treating a card as due when day::until(due_ts) is 0 is wrong after a move west: the old due instant falls on the previous day there, so the card would be due from 04:00 the day before, not just that evening.  
**Fix:** Treat a card in review as due when day::until(due_ts) is 0, or store the due day as a date and only the retry of a missed card as an instant.  
`crates/tilde-app/src/day.rs:55-58`, `crates/tilde-app/src/deck.rs:94-100, 271-279` +1

#### DATA-39 · Low · The English half of the damaged-progress message gives the backup's date as day/month

backup_time() formats '%d/%m/%Y %H:%M', and progress_damaged() puts the same string in the Spanish and the English text.  
**Fix:** Use an unambiguous date in the English text, such as '5 Apr 2027, 12:00' or 2027-04-05.  
`crates/tilde-app/src/lib.rs:1566-1571`, `crates/tilde-server/src/ntfy.rs:89-96`

#### DATA-40 · Low · An intact backup that was unzipped and zipped again is refused as 'not a Tilde backup'

unpack() wants meta.json and user.db at the top of the zip, and the zip crate is built with deflate only.  
**Fix:** Look for user.db and meta.json in any single folder of the zip, accept a bare SQLite file with Tilde's tables, and give a separate message for an unsupported compression method.  
`crates/tilde-app/src/backup.rs:326-341`, `Cargo.toml:14`

#### Info: harmless today

- **DATA-41** meta.json's 'format' and 'damaged' are written but never read, so a copy known to be damaged is offered like any other. *Fix:* Refuse format > 1 with the 'versión más nueva' message, and carry the damaged flag into BackupInfo so that the list can mark it. `crates/tilde-app/src/backup.rs:200-209, 330-336, 136-167`
- **DATA-42** All ten automatic backups can come from the same day, so there is no older copy for trouble noticed late. *Fix:* Thin them out by age: for example the newest ten, plus one a day for a week and one a week for two months. `crates/tilde-app/src/backup.rs:16, 231-233`, `docs/ARCHITECTURE.md:724` · *already noted in the docs*
- **DATA-43** A damaged file is not set aside as it was found: its WAL is written into it and deleted first. *Fix:* Set SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE on the connection used for the check, or correct the comment. `crates/tilde-app/src/db.rs:180-188, 211-214, 264-266`
- **DATA-44** A backup folder whose name ends in a space is replaced by a new folder without it. *Fix:* Use the trimmed text only to test for emptiness, and keep the path as it was given. `crates/tilde-app/src/backup.rs:101-116`
- **DATA-45** The summary can announce a level-up that something else earned and has already shown. *Fix:* Record in the session whether one of its own rounds reported a level-up, and use that in the summary. `crates/tilde-app/src/lib.rs:748-751`
- **DATA-46** A missed word that comes back in five hours is shown as 'en 1 día' late in the evening. *Fix:* Give the fraction of a day whenever the card is due in less than 24 hours and not at the start of a day, or say 'mañana' for 1. `crates/tilde-app/src/lib.rs:1032-1035`, `src/lib/format.ts:37-43` +1

## Security

#### SEC-01 · High · tilde-server sends no X-Frame-Options/CSP frame-ancestors: clickjacking destroys the player's progress

- **Where:** `crates/tilde-server/src/main.rs:317-323, 384-399`, `src/routes/settings/+page.svelte:485-515`
- **Problem:** The web server (documented 'home server behind a password') sets only Content-Type and Cache-Control on its responses; no X-Frame-Options, no Content-Security-Policy frame-ancestors, and the SvelteKit SPA has no frame-busting. So any web page the player visits can embed Tilde's authenticated UI in an invisible/overlaid &lt;iframe> and drive clicks into it (clickjacking). Because authentication is HTTP Basic, the browser attaches the player's cached credentials to the framed same-origin iframe, so the framed UI is fully logged in. Driving three overlaid clicks (Reiniciar progreso -> 'Si, confirmo' -> 'Borrar todo') runs progress_reset and wipes everything, defeating the two-step confirmation dialog. The Tauri desktop app is NOT affected (its tauri.conf.json CSP sets frame-src 'none' and it is not a server); this is server-only.
- **Effect:** A player who visits a malicious or compromised web page while their Tilde Basic credentials are cached, and whose Tilde origin the attacker knows (e.g. a guessable http://host:8080), can have all progress destroyed with no further interaction beyond clicking an attacker's decoy a few times. Progress is the asset the project calls 'sacred'. Settings changes are also drivable this way (restore-from-file is not, as it needs a real file picker).
- **Shown by:** Started a password-protected server (TILDE_PASSWORD=secreto1) with the 'veteran' seed (xp 14124). In Chromium 159: the player authenticated to http://127.0.0.1:PORT (Basic creds cached), then opened an attacker page on a different origin that framed /settings at opacity 0.001 covering the viewport. Three mouse clicks at the button coordinates reset the account: profile_get.xp went 14124 -> 0 and a tilde-before-reset-\*.zip appeared in the data dir. curl of /settings confirms response headers are only 'content-type' and 'cache-control' (no X-Frame-Options, no CSP). A parallel CSRF test (cross-origin fetch, text/plain form POST, and sendBeacon application/json) was correctly blocked (xp unchanged) by the Content-Type: application/json requirement and absent CORS, so clickjacking is the one working browser vector.
- **Fix:** Send 'X-Frame-Options: DENY' (or a Content-Security-Policy with frame-ancestors 'none') on all tilde-server responses, e.g. in the cache_headers middleware. The server already has a single middleware that stamps every response, so one added header closes it.

#### SEC-02 · Medium · Whoever can push to the public, unprotected master gets root on every server within a day, with no signature or CI check, and SERVER.md doesn't say so

- **Where:** `deploy/tilde-update:73-101, 32-37`, `deploy/tilde-update.timer:6`, `docs/SERVER.md:12-19, 119-124`
- **Problem:** Every night the updater fetches the tip of `master`, builds it, and installs that commit's `tilde-update` and unit files as root. The only test is that the server answers /healthz. It isn't checked that the commit is signed or that its CI passed. A stolen GitHub session, or a mistaken push, therefore runs as root on each server the same night. SERVER.md is written for anybody ("In the container, as root: git clone ...") and never says that installing means trusting this repository with root from then on. It also suggests changing the remote to `<url>` without asking for HTTPS or SSH.
- **Effect:** One compromised account becomes root code execution on every installed server; an ordinary broken push reaches them before CI has judged it.
- **Shown by:** Code: lines 73-74 take FETCH_HEAD, lines 97 and 34-35 install its files as root; there is no verify-commit and no CI query.
- **Fix:** Protect master and follow something only a passed CI run moves (a `stable` branch or signed tags checked with `git verify-commit` or `verify-tag`). State the trust plainly in SERVER.md, with the need for an authenticated transport.

#### SEC-03 · Medium · Wrong passwords are neither slowed down nor logged

- **Where:** `crates/tilde-server/src/main.rs:331-349`, `docs/SERVER.md:205-210`
- **Problem:** `require_password` compares and answers at once, any number of times and in parallel, and writes nothing to the log. SERVER.md allows putting Tilde on the internet behind an HTTPS proxy, and there the only barrier is one shared password with no user name, no delay, no lockout and no log line that fail2ban or the owner could act on. `deploy/install` accepts a password of any length.
- **Effect:** A short or common password falls to a dictionary attack in minutes, and the owner has no way to see that one is going on.
- **Shown by:** brute.py with 8 connections against the debug build on a busy machine: 21,702 wrong passwords in 8 s, all 401 (about 2,700 a second).
- **Fix:** Add a growing delay or a short lockout after several failures, and log each failure (at a limited rate, with the forwarded address when behind a proxy). Mention rate limiting in the SERVER.md section on the internet.

#### SEC-04 · Medium · Connections never time out: about 1,000 idle ones, no password needed, make Tilde unreachable

- **Where:** `crates/tilde-server/src/main.rs:494-501`, `deploy/tilde.service:11-26`
- **Problem:** `axum::serve` sets no timer, so hyper's header timeout is off, and there is no body, idle or TCP keepalive timeout and no limit on connections. Anyone who can open a TCP connection can hold sockets for good until the soft limit of 1,024 open files (systemd's default) is reached; then nothing is accepted, not even `/healthz`. Sockets of phones that leave the Wi-Fi without closing also stay open for good, since nothing probes them, so they add up slowly until a restart. The process stays alive, so `Restart=always` does not help.
- **Effect:** One device on the network can shut everybody out without the password.
- **Shown by:** slow.py with `ulimit -n 1024` and a password set: after 1,100 idle connections the server had 1,024 descriptors open, a login and `/healthz` timed out, and `tilde-server healthcheck` failed.
- **Fix:** Serve through hyper-util with a timer and `header_read_timeout`, close idle connections after a minute or two, set TCP keepalive on accepted sockets, cap concurrent connections, and raise LimitNOFILE in the unit.

#### SEC-05 · Medium · Without a password, a website can reach Tilde through DNS rebinding, because the Host header is never checked

- **Where:** `crates/tilde-server/src/main.rs:206-221, 21-23`, `docs/SERVER.md:247`
- **Problem:** The docs say that running without a password is fine on a private network. The content-type check protects only against other origins. If a site's name is made to point at the server's private address (same port), the browser takes both for one origin, so its script may send JSON and read the answers. The server accepts any `Host` and `Origin`. With a password the browser has none stored for that name, so the attack fails there. Some browsers now ask before a public page reaches the local network, which reduces it.
- **Effect:** On a server without a password, a page visited from the same network could read or reset the progress, though nothing but the private network can reach the port.
- **Shown by:** `curl -H 'Host: evil.example:18640' -H 'Origin: http://evil.example:18640' -H 'Content-Type: application/json' -d '{}' .../api/settings_get` on a server without a password: 200 with the settings.
- **Fix:** Without a password, accept only an IP address, localhost or configured names in `Host`. In every case refuse commands whose `Origin` differs from `Host`, or whose `Sec-Fetch-Site` is `cross-site`.

#### SEC-06 · Medium · backup_restore's "only listed backups" check is skipped when the JSON body is an array, so any file on the server is read

- **Where:** `crates/tilde-server/src/main.rs:180-196, 113-120`, `crates/tilde-app/src/lib.rs:1500-1503`
- **Problem:** refuse() looks at args["path"].as_str()? and lets the call through when that is not a string. dispatch() then deserialises the same Value into the derived Args struct, and serde also accepts a JSON array as positional fields. The body ["/any/path"] therefore reaches backup_restore with an unchecked path. The sessionId check for round_submit, round_undo and session_finish is bypassed in the same way.
- **Effect:** Whoever has the password (or reaches the port when none is set) can test which files exist, restore zips from anywhere the service can read, and make the server run out of memory with one request.
- **Shown by:** Real server, novice seed.
- **Fix:** Answer 400 for a body that is not a JSON object before refuse() and dispatch(), or run the checks on the deserialised arguments. Fail closed when `path` is missing or not a string. Add the array form to the existing test.

#### SEC-07 · Medium · A 1.5 KB backup file or a 127 KB request kills tilde-server through the locked serde_json 1.0.151 (RUSTSEC-2026-0650)

- **Where:** `Cargo.lock:3571`, `crates/tilde-server/src/main.rs:222-229`, `crates/tilde-app/src/backup.rs:328-333`
- **Problem:** axum turns on serde_json's `raw_value` feature, and with it serde_json 1.0.151 lets nested `$serde_json::private::RawValue` keys get past the 128-level depth limit. Every /api/ body is parsed into `serde_json::Value`, and so is meta.json inside an uploaded backup. Either can overflow a 2 MiB thread stack. That aborts the whole process; it is not a panic that spawn_blocking could catch.
- **Effect:** Anyone with the password, or anyone on the network when none is set, can stop the server with one request.
- **Shown by:** Advisory payload sent to servers I started myself. Release build (cargo build --release --locked -p tilde-server): a 126,701-byte body to /api/profile_get gave no reply, /healthz was dead, and the log said 'thread tokio-rt-worker has overflowed its stack ... aborting'.
- **Fix:** cargo update -p serde_json (1.0.157 or later, inside the current version requirement).

#### SEC-08 · Medium · The build user is root in effect: root installs tilde-update from a tree that npm and cargo build code has just been able to change

- **Where:** `deploy/tilde-update:92-101, 32-37`, `deploy/install:27-28, 46`
- **Problem:** `deploy/build` runs npm and cargo as tilde-build, so the build scripts and macros of every dependency run with write access to /opt/tilde/src. After that, root copies `src/deploy/{tilde-update,*.service,*.timer}` out of that same tree and installs them in /usr/local/sbin and /etc/systemd/system. Anything that ran as tilde-build can thus replace the script root runs the next night. `install`, which SERVER.md has root run from this clone and which its header calls harmless to run again, is owned by tilde-build as well.
- **Effect:** One compromised dependency gets persistent root on the server instead of being held by the separate build account.
- **Shown by:** In the container a build step running as tilde-build overwrote deploy/tilde-update. The update succeeded, and the next `systemctl start tilde-update` ran the replaced script: (a scratch path) said `tilde-build`, (a scratch path) said `root`.
- **Fix:** Keep a clone owned by root, and take deploy/\* from it with `git show $new:deploy/...` before any build code runs. Give the builder an exported copy to build in, and have root collect only out/.
- *open pull request 23 says it fixes this*

#### SEC-09 · Low · Free text and settings are stored without any length or value check

settings_set accepts any string for definitionLang and sessionLength.  
**Fix:** Check at the command boundary: enums for the two settings, clamp or refuse quality outside 1-4, cut `given` at about 500 characters, and limit the length of text to speak.  
`crates/tilde-app/src/lib.rs:1415-1425, 281-286, 1104-1106`, `crates/tilde-app/src/deck.rs:141-144` +1

#### SEC-10 · Low · The decompressed size of an imported backup has no limit: a 300 KB zip writes 300 MB beside the progress file

user.db is unpacked with std::io::copy to the end before any check, onto the disk that holds the progress.  
**Second check:** The missing limit is real, but the 70 GB figure doesn't hold for the documented container.  
**Fix:** Read through .take(limit), with a limit of a few hundred MB or based on the free space, and check the first 16 bytes before unpacking the rest.  
`crates/tilde-app/src/backup.rs:338-344`, `crates/tilde-server/src/main.rs:388-389`

#### SEC-11 · Low · The speech engines inherit the server's password and ntfy token in their environment

Command passes the whole environment on. Piper, a third-party binary, and espeak-ng receive TILDE_PASSWORD and TILDE_NTFY_TOKEN, which they have no use for.  
**Second check:** The fact stands, but the fix gains little by itself. The engine runs as the same user, and my stand-in also read both secrets from /proc/$PPID/environ, the server's own environment, which clearing the child's variables does not touch.  
**Fix:** Call env_clear() and pass on only PATH, HOME and the locale, or remove the two variables with env_remove.  
`crates/tilde-app/src/tts.rs:165, 190`, `crates/tilde-server/src/main.rs:461`

#### SEC-12 · Low · A password that isn't valid UTF-8 is dropped and the server starts open to everybody

`std::env::var("TILDE_PASSWORD").ok()` turns the "not unicode" error into "not set".  
**Fix:** Match on the result: only `NotPresent` or an empty value mean no password; on `NotUnicode`, exit with a message.  
`crates/tilde-server/src/main.rs:461`

#### SEC-13 · Low · The web version sends none of the desktop app's content security policy, nor nosniff or a referrer policy

The desktop window runs the same screens under a strict policy (scripts only from itself, no objects, no frames).  
**Second check:** The headers are missing, but the policy needs no blob: in media-src: recordings are played from data: URLs like all other audio.  
**Also:** Web server ships no CSP, X-Content-Type-Options or Referrer-Policy (desktop app has a strict CSP; the server has none); The web server sends no Content-Security-Policy or other protective headers, while the desktop app has a strict policy  
**Fix:** Send the desktop policy, adapted (`connect-src 'self'`, `media-src 'self' data: blob:` for recordings, and a hash for SvelteKit's inline start script), with `nosniff` and `Referrer-Policy: no-referrer`.  
`crates/tilde-server/src/main.rs:317-323`, `src-tauri/tauri.conf.json:23-33`

#### Info: harmless today

- **SEC-14** The progress file, its snapshots and the backup zips can be read by every user of the computer. *Fix:* Create the app data directory with mode 0700 on Unix. `crates/tilde-app/src/db.rs:137-145`, `crates/tilde-app/src/backup.rs:215` +1
- **SEC-15** No SECURITY.md and private vulnerability reporting is off, for a self-hosted server that people are told to expose. *Fix:* Turn on private vulnerability reporting and add a short SECURITY.md that points to it and says that only the newest master is supported. `docs/SERVER.md:193-207`, `README.md:1`
- **SEC-16** Any file in the backup folder can be downloaded, while a backup listed as a symlink can't. *Fix:* Look the path up in `backup::list(folder)` and use that entry, so that the list and the check can't differ. `crates/tilde-server/src/main.rs:189-204, 255-274`
- **SEC-17** Anyone can read the running commit from /healthz without the password. `/healthz` is outside the password and answers with the exact commit. The repository is public, so whoever reaches the port can see which fixes a server lacks. *Fix:* Without a login, give only `ok`, and the version when the request comes from the machine itself, which is where the updater and the health check ask from. `crates/tilde-server/src/main.rs:276-289, 396-397`, `docs/SERVER.md:82` · *already noted in the docs*

## Scheduling, placement and what a session contains

#### LEARN-01 · High · The placement quiz always asks the same ten words, and most of the hard ones are English cognates, so a near-beginner is placed at B2 with 1,794 words 'known'

- **Where:** `crates/tilde-app/src/session/placement.rs:11-27, 48-65`, `docs/STATUS.md:39-42`
- **Problem:** placement_items() takes the first teachable word at each of ten fixed ranks, so every player gets: bueno, pues, ningún, natural, sabor, ofender, ninja, temporalmente, holográfico, sobrevolar. An English speaker reads natural, ofender (to offend), ninja, temporalmente (temporarily) and holográfico without any Spanish; for 'ninja' the right option is the word 'ninja'. The cut comes from the second-hardest right answer before the second miss, so knowing only bueno, pues and ningún plus these cognates reaches the 1800 cap.
- **Effect:** A player with a few hundred words has about 1,400 unknown ones filed as known. STATUS itself says a word wrongly taken as known is never taught. The quiz runs once; the only ways back are resetting all progress or 'Reiniciar' word by word in Explorar. 'Placement is cautious' does not hold.
- **Shown by:** placement_start called twice returned the same ten words and the same options. On fresh profiles, answering bueno, pues, ningún, natural, ofender, ninja, temporalmente and holográfico right and missing sabor and sobrevolar returned {cefrEstimate: 'B2', frontierRank: 1800, wordsMarkedKnown: 1794}. Missing pues but getting ningún and sabor gave the same result.
- **Fix:** Draw several random words per band and leave out words that look like their English gloss. Ask more questions below rank 1800, where the cut is decided, and allow the quiz to be taken again.

#### LEARN-02 · High · Every word placement marks as known falls due on the same day 180 days later, and from then on newly taught words wait months for their first review

- **Where:** `crates/tilde-app/src/deck.rs:236, 270-276`, `crates/tilde-app/src/session/mod.rs:650-655`, `crates/tilde-app/src/session/placement.rs:86-93`
- **Problem:** mark_known() gives each word placement marks due_ts = in_days(180), the same instant for up to 1,794 words. On that day they all become due at once. due_card_ids() and learning_card_ids() both sort by due_ts ascending, so the placement block fills all 7 review cards and the 36-word games pool of every session. Any word taught afterwards has a later due date and waits behind the whole block, while each session still teaches 3 new words.
- **Effect:** For anyone who took the quiz, spaced repetition stops working for new words half a year in. Inicio jumps overnight to some 1,800 'repasos'. A cut of 351 gives the same effect with 350 words.
- **Shown by:** Drove the real tilde-server with libfaketime for 260 days: placement cut 1800, one normal session a day, 90% right answers. Due counts: day 179 = 87, day 180 = 1867, day 259 = 1687. Of the 105 words introduced on days 180-214, none was ever asked again after its first day (measured to day 259). At the end 618 of the 780 taught words were overdue, by 45 days on average. A second run with play only from day 165 to 234 gave the same picture: 6 to 1762 due overnight, 0 of 105 later words asked again, 206 of 210 taught words overdue.
- **Second check:** The block is worked off at about 11 words a normal session and is gone around day 350, so words taught after day 180 do come back, but only after months: a median of 171 days for those introduced on days 180 to 214, and 132 days for days 260 to 299. With 350 marked words the delay is about a month.
- **Fix:** Spread the due dates of placement and 'Ya me la sé' words over many months, for example at random or by rank. When more is due than fits, pick by retrievability or mix short-interval cards in, instead of strictly oldest due date first.

#### LEARN-03 · High · Any backlog of more than 36 due words starves newly taught words: they are introduced and then not asked again for weeks

- **Where:** `crates/tilde-app/src/deck.rs:271-280, 291-299`, `crates/tilde-app/src/session/mod.rs:650-655, 668, 261-264`, `README.md:17-19`, `docs/ARCHITECTURE.md:577-579`
- **Problem:** Review cards take the n_review cards with the oldest due_ts, and the game pool is only the 2n (Quick 20, Standard 36, Deep 68) cards with the oldest due_ts. A new word falls due 2 days after it is taught, so it queues behind every card that was already overdue. planned_new_words never looks at the number due, so each session keeps teaching 3 more words that join the back of the queue. The words that need repetition most (stability 2 days) wait behind strong words with months of stability.
- **Effect:** After a holiday, or months at one session a day, newly taught words are mostly forgotten before their first review, while Home shows a growing '🔔 N repasos'. This contradicts README ('There is never a backlog punishing you... it quietly reschedules') and ARCHITECTURE ('time away never builds a backlog the player is punished for'). The month-long simulation in the test suite plays without a break, and in a comparable run the due count was still 0 to 2 up to day 50, so the tests never meet a backlog.
- **Shown by:** Scratch test driving the real commands (session_start, round_submit, session_finish) with timestamps shifted day by day. (1) 150 daily Standard sessions, then 21 days off: 142 due. In the next 14 daily sessions, all answered right, 42 words were taught, only 8 were ever asked again on a later day, and 31 were overdue by up to 13 days. (2) seeds/veteran.db (1,004 due): 90 words taught in 30 days, 0 asked again. (3) Even without a break, the median wait for the first re-ask grows from 1 day to 5 days by day 250.
- **Second check:** The mechanism is right, but the title overstates it: 36 due is only where the delay starts. The wait is roughly the backlog divided by what a session clears. It is 3 to 4 days with 40 to 70 due, 7 to 13 days with 100 to 170 due, and has no end in sight at about 350 or more. It also does not need a holiday: at a realistic 85% accuracy and one Standard session a day, the backlog grows by itself and the median first re-ask is 13 days by day 250. The figure '0 to 2 due up to day 50' comes from a player who never errs. At 85% accuracy, which is what the repo's month-long test uses, I saw 5 to 25 due by day 50. The conclusion still holds: that 30-day test never gets past 36. STATUS.md:153 already admits that a backlog builds up ('124 of 723' waiting after eight months). It does not say that new words then go unreviewed. A partial way out exists: after 3 or more days away, Home's banner offers 'Solo repaso', which brings no new words. The suggested fix is sound. Current lines: deck.rs:270-278 and 287-295.
- **Fix:** Order due cards by how endangered they are (lowest retrievability, or overdue days divided by stability) instead of raw due_ts, or reserve slots for low-stability words. Reduce new words when the backlog exceeds what a session can clear. Add a test that starts with 100 or more due cards.

#### LEARN-04 · Medium · The 'MCER' level is inflated and contradicts the app's own word levels: 121 known words is A2, 501 is B1, and ten vocabulary questions can give B2

- **Where:** `crates/tilde-app/src/session/placement.rs:106-116`, `crates/tilde-core/src/lib.rs:7-16`, `src/routes/+page.svelte:107`, `src/routes/placement/+page.svelte:212-222`
- **Problem:** cefr_estimate() maps known words to A2 from 121, B1 from 501, B2 from 1,201 and C1 from 2,201. cefr_for_rank(), printed on every new-word card and in Explorar, calls all of ranks 1-1000 A1 and 1001-2500 A2. So a player who knows 501 words, nearly all labelled A1, is shown as B1. Only receptive vocabulary is counted, yet it is presented as a CEFR level, with 'Estimación CEFR' only in a tooltip and nothing on the placement result.
- **Effect:** Learners are told a level one to two bands too high, by a scale they may use for courses or exams.
- **Shown by:** Placement with 1,794 marked words returned 'Tu nivel de salida: B2'; that player's next new words, from rank 1800, are labelled A2 on their cards.
- **Second check:** Home already shows '📖 N palabras' beside the level, so the second fix comes down to dropping the MCER chip and the level on the placement result.
- **Fix:** Derive both scales from one table with realistic sizes, or replace the label with 'vocabulario: N palabras' and drop the CEFR claim.

#### LEARN-05 · Medium · Games do not draw on the whole deck: a placed player is quizzed on 16 of 1,794 placement words in six months

- **Where:** `crates/tilde-app/src/session/mod.rs:652-655, 687`, `crates/tilde-app/src/deck.rs:286-294`, `docs/STATUS.md:46-47`
- **Problem:** STATUS says 'Games draw on the whole deck, words from placement included, and a miss lowers the word's strength', which is the safety net for a wrong placement. The pool is really the n\*2 cards due soonest (36 in a normal session). Placement words are due at day 180, so newly taught words push them out of the pool within days, and the few that were played return sooner than the rest.
- **Effect:** Words wrongly marked as known by placement are not discovered, contrary to the documented decision.
- **Shown by:** Simulated daily normal sessions for 180 days after a 1,794-word placement. Before day 180 only 16 different placement words came up in any graded round, 63 answers in all, some of them up to 9 times.
- **Fix:** Add a random sample of known words that are not due to the games pool, or correct the documentation and schedule placement words for an early check.

#### LEARN-06 · Medium · Inicio puts the whole deck's overdue count in a red bell on every session card, and greets returning players with 'Un repaso de 4 minutos y a tope'

- **Where:** `src/routes/+page.svelte:119-123, 140-157`
- **Problem:** The '🔔 N repasos' chip shows profile.reviewsDue, the total for the deck, on Sesión rápida, normal, profunda and Solo repaso alike. The '✨ N nuevas' chip beside it is per session. A quick session serves 3 of those reviews, a normal one 7, Solo repaso 20. The welcome-back banner promises that a 4-minute review catches the player up whenever anything is due.
- **Effect:** This is the guilt mechanic the README says Tilde has none of, shown largest to whoever has been away, and it reads as if a 3-minute session held 1,306 reviews.
- **Shown by:** Home in Chromium with the veteran profile, clock moved 22 days ahead: four cards each read '🔔 1306 repasos' in red, under a banner saying 'Tus 640 palabras siguen aquí, esperándote.
- **Second check:** Small nuance: the 3 or 7 are the review cards of a quick or normal session. Its games also draw on the cards due soonest, so a session works off somewhat more due words than that. Any number shown per session should say what it counts.
- **Fix:** Show how many reviews that session will serve, in a neutral colour and hidden at zero. Word the banner without claiming that one review is enough.

#### LEARN-07 · Medium · Everyday nouns are introduced with sentences in which the same spelling is a verb ('el trabajo: work, job' with 'Trabajo en Milán.')

- **Where:** `content.db sentence_links (quality 0) for words trabajo, juego, uso, odio, estudio, pago, cuenta, e.g. sentence ids 1323, 1324, 1610, 1858`, `crates/tilde-app/src/session/mod.rs:416-427`
- **Problem:** Links accept a sentence as showing a noun when the English has the gloss word, without telling 'I work' from 'the work'. Such sentences rank as best examples. Because the token counts as the noun, they also pass the 'only words you have met' filter although the verb (trabajar, jugar) has not been met, so beginners see them first.
- **Effect:** The first example of some very common nouns teaches the wrong word class and uses an unmet verb.
- **Shown by:** In the simulated runs the intro card of 'trabajo' showed 'Trabajo en Milán. / I work in Milan.' or 'Trabajo en Alibaba.', that of 'juego' (game) 'Juego con mi hijo.' …
- **Second check:** The defect stands. Half of the suggested rule would do harm: 'no determiner, adjective or preposition precedes it' also fits real nouns ('Estoy buscando trabajo', 'Ellos merecen respeto', 'Tengo trabajo'), so joined with 'or' it would move good noun examples to the verb.
- **Fix:** In the pipeline, link a noun/verb homograph to the verb when no determiner, adjective or preposition precedes it or the English has a subject before the gloss word. Then rebuild.

#### LEARN-08 · Medium · Dictations use sentences with digits and foreign names, which nobody can write as heard

- **Where:** `crates/tilde-app/src/session/rounds.rs:135-157`, `crates/tilde-app/src/reading.rs:18-32`, `src/lib/grading.ts:31-35`, `src/lib/components/rounds/ListenType.svelte:36-55` +1
- **Problem:** words_in ignores digits, and a name 'takes nothing', so such sentences count as readable and are dictated. The voice says 'dieciocho', the player writes 'Yo tengo dieciocho años' and gets 'Casi — era: Yo tengo 18 años.' Names have to be spelled from the Castilian voice: Mary, Jeffrey, Laurie, Shishir, Shizuoka, Playstation, LGBTQ.
- **Effect:** A correct transcription is shown as a miss. The combo and the session's accuracy (and the perfect-session badge) are lost, though the practised word itself is still graded as right.
- **Shown by:** grade('Yo tengo dieciocho años', 'Yo tengo 18 años.') and grade('Mari está aquí', 'Mary está aquí.') both return 'wrong' (run with node on grading.ts).
- **Fix:** Skip sentences with a digit in dictation_round. Skip names the dictionary doesn't have, or accept any spelling for those tokens when grading.

#### LEARN-09 · Medium · '+ Añadir al mazo' on a mined sentence quizzes its words without ever having shown them or their meaning

- **Where:** `crates/tilde-app/src/lib.rs:1280-1288`, `crates/tilde-app/src/session/mod.rs:652-655`, `src/routes/sentences/+page.svelte:167-188`, `README.md:29-31` +1
- **Problem:** add_sentence_words() creates a card for each matched word with deck::introduce(). To the session generator the word is then 'met', so it gets no intro card and goes straight into choice, match and review rounds. The Frases page shows neither which words were added nor what they mean. README ('Each is shown on a card before it is ever asked') and ARCHITECTURE ('Nothing unseen is quizzed') both promise otherwise.
- **Effect:** The player guesses at unknown words, and the misses and lucky picks are graded as real reviews.
- **Shown by:** Fresh profile, 'Empiezo de cero', three sentences imported and added: 13 words due at once. The next normal session had intro cards only for ser, grande and de.
- **Second check:** The Frases page does list the most frequent words of a whole imported file (lemmas only, no meaning) in the import report. It says nothing about which words '+ Añadir al mazo' adds.
- **Fix:** Give such words a new_word card in the next session, for cards with state 1 that were never shown, or list the added words with their meanings when the sentence is added.

#### LEARN-10 · Medium · A word is always offered with the same three wrong answers, so its set of options can be learned instead of the word

- **Where:** `crates/tilde-app/src/content.rs:302-326`, `crates/tilde-app/src/session/options.rs:81-124`
- **Problem:** distractor_candidates() orders by part of speech and distance in rank with nothing random, and options_from() takes the first three that qualify. Only the order on screen is shuffled. The same word therefore comes with an identical option set in every reading, recall or listening round.
- **Effect:** Repeats test recognising a familiar set more than knowing the word, while FSRS counts each right pick in full.
- **Shown by:** 240 simulated days: all 181 words asked more than once in a reading round had the very same four options each time, as did all 15 recall and all 18 listening repeats.
- **Second check:** The finding stands, but the fix needs two safeguards. (1) Do not sample evenly from all 40 candidates: 59 of the 300 commonest words have fewer than 40 of their own class within range (prepositions 20, conjunctions 12, articles 5), so a noun would be offered for a preposition and stand out. Sample within the own class first.
- **Fix:** Take three at random from the 40 candidates already fetched, perhaps weighted towards near ranks and words the player has met.

#### LEARN-11 · Medium · Cloze takes the first listed tag of a form, so 'está', 'vamos', 'puede' and 'quiere' get commands such as 'habe' as options

- **Where:** `crates/tilde-app/src/session/rounds.rs:204-208, 224`, `crates/tilde-app/src/content.rs:579-587`
- **Problem:** The form for the wrong answers comes from the first tag that forms_of returns for the token. Rows are stored alphabetically, so 'imperativo|tú' comes before 'presente|él/ella/usted' and 'imperativo|nosotros' before 'presente|nosotros'. Every third-person present that looks like a command is treated as one, and irregular neighbours appear as commands: 'Japón ___ en Asia.' offers está / habe / ten / ve, and '¿___ a Lituania?' offers vamos / estemos / hayamos / tengamos. Likewise a pretérito in -amos gets present-tense options.
- **Effect:** ARCHITECTURE promises 'similar words in the same form'. On two of the first verbs a beginner learns, the question answers itself and shows 'habe', a form nobody uses.
- **Shown by:** In all generated sessions, 35 of 35 clozes answered by 'está' had exactly {está, habe, ten, ve}, and 39 of 39 answered by 'vamos' had {vamos, estemos, hayamos, tengamos}.
- **Fix:** When a form has several tags, choose the one the sentence uses (reading.rs already tells commands and 'we did' apart from the English), or prefer presente over imperativo unless the English is a command. Add a test with 'está' and 'vamos'.

#### LEARN-12 · Medium · Opening the imperativo also lets subjunctive sentences through while the subjuntivo is still closed

- **Where:** `crates/tilde-app/src/reading.rs:497-512, 591-607`, `docs/ARCHITECTURE.md:483-494`, `src/routes/grammar/+page.svelte:21`, `crates/tilde-app/src/tests/progression.rs:30-36`
- **Problem:** For usted, ustedes and nosotros the imperative and the present subjunctive are the same form (venga, vuelvan, seamos). `reading()` puts both tenses in `one_of`, so either one being open is enough. Only `imperativo|tú` and `pretérito|nosotros` are told apart by the English. With the imperativo open (advised at 600 words) and the subjuntivo closed (800), "Espero que venga"-type sentences count as readable. The reverse also happens: with only the subjuntivo open, commands such as "Digan la verdad." appear.
- **Effect:** Between about 600 and 800 words, or for good if the player opens only one of the two, sessions show a tense that is closed.
- **Shown by:** Scratch test over all sentences with every word met and six tenses plus imperativo open: 817 of the 4,587 sentences the imperativo opens have such a form after que/cuando/aunque/ojalá/quizá, e.g. "No quiero que me utilicen.", "Iré cuando él vuelva.", "Quizá sea cierto."
- **Fix:** For a form that is both, require the subjuntivo when it follows que, cuando, aunque, ojalá, quizá(s) or para que (or when the English is no command), and the imperativo when the token starts a clause and `is_command(en)` holds.

#### LEARN-13 · Medium · Missing the check after 'Ya me la sé' leaves the word 'conocida' and not due for 30 days

- **Where:** `crates/tilde-app/src/deck.rs:78-85, 113-137, 241-254`, `docs/STATUS.md:49-51`
- **Problem:** mark_known gives stability 120 and sets last_review_ts to now. An answer on the same day therefore uses FSRS's same-day formula, which cuts stability only to about a quarter: 'again' gives 31 days. That is still above the 'known' threshold of 21 with state 2. The same happens to any strong word that is missed later on the day it was last answered (stability 100 gives 26, 300 gives 73). One day later the same miss would give 3.4 days.
- **Effect:** The one check that STATUS.md promises ('a wrong one lowers it') has no visible effect.
- **Shown by:** Scratch test: intro card answered with quality 4, then its quiz answered wrong. Card afterwards: stability 31.1, due in 30 days, state 2, words_known still 1, WordDetail.known true.
- **Second check:** 'No visible effect' is a little strong. The strength shown in Explorar falls from 100% to 31%, and the review date from 180 days to 31. What does not change is that the word counts as known.
- **Fix:** When a card is missed on the same day it was marked as known (or whenever a same-day miss leaves stability at 21 or more), treat it as a real lapse: grade with at least one elapsed day, or reset it to a learning card due the same day. Add a test for the wrong answer; only the right one is tested.

#### LEARN-14 · Medium · The question contains its own answer for 114 words whose gloss carries a Spanish note, and for cognates

- **Where:** `crates/tilde-app/src/session/rounds.rs:52-57, 97-108`, `crates/tilde-app/src/session/options.rs:21-30`, `crates/tilde-app/src/session/mod.rs:704-711`, `crates/tilde-pipeline/curation/glosses.tsv` +1
- **Problem:** Glosses explain phrases in brackets with the Spanish itself, and the rounds use the whole gloss as prompt, option and match tile. So Tilde asks '¿Cómo se dice «agreement (de acuerdo: agreed, OK)»? a______' and expects 'acuerdo'. Picking the word, picking the meaning and match give it away the same way. The same happens where one meaning is spelled like the word ('gas', 'hotel', 'real; royal').
- **Effect:** Written rounds exist because picking proves little. For these common words the answer only has to be copied, and it is graded as remembered.
- **Shown by:** SQL/Python over content.db: 114 teachable words name themselves (or their -se form) in brackets, 48 of them among the 3,000 commonest.
- **Fix:** Where a gloss is a prompt, option or tile for its own word, drop bracket notes that contain a form of that word (gloss_parts already strips brackets for comparing). Leave Write and Recall out for words whose remaining gloss still contains the lemma.

#### LEARN-15 · Medium · New words keep coming whatever the backlog or accuracy, so reviews pile up even for a daily player and after a break, against the 'never a backlog' promise

- **Where:** `README.md:16-19`, `docs/ARCHITECTURE.md:577-579`, `crates/tilde-app/src/session/mod.rs:261-264, 270-276`
- **Problem:** The README says 'come back after three weeks and it quietly reschedules. There is never a backlog punishing you'; ARCHITECTURE says time away never builds a backlog. Nothing in the code reschedules overdue cards or eases off: planned_new_words() looks only at the deck size, not at how much is due or how many answers were wrong. There is also no limit on new words per day.
- **Effect:** The app's central promise is not kept. Struggling learners get the worst of it: two thirds of their deck is overdue and the pace never slows.
- **Shown by:** Simulations through the API with one session a day. Normal, 85% right: 14 due on day 30, 61 on day 90, 153 on day 180, 191 of 684 on day 227.
- **Second check:** Stands, with two additions. It is partly documented: STATUS gives 124 of 723 words waiting after eight months at one session a day, though not as a limit of the README promise. If the fix introduces fewer new words, the freed rounds should go to due cards, or sessions only get shorter. The number must also stay in planned_new_words, which Home shows as well.
- **Fix:** Introduce fewer or no new words while due cards exceed what a few sessions can serve, or while recent accuracy is low. Correct the README and ARCHITECTURE wording.

#### LEARN-16 · Medium · Listening and dictation rounds never show or ask a meaning, yet a right answer counts as a full review of the word

- **Where:** `crates/tilde-app/src/session/rounds.rs:115-134, 140-162`, `crates/tilde-app/src/lib.rs:488-505`, `src/lib/components/rounds/Listen.svelte:47-93`, `src/lib/components/rounds/ListenType.svelte:63-121` +1
- **Problem:** In ordinary sessions 'Escucha y elige' plays a word and offers four written Spanish words. Dictation asks for the sentence to be typed out. Spanish spelling follows sound, so both can be done without knowing what anything means. grade_of() still gives the word's card grade 3. Neither screen shows a translation afterwards, even after a miss, and listen_type has no English field at all. The project already refused this for conjugation, because a verb form 'says nothing about the verb'. The sidecar's listening round does ask for the meaning.
- **Effect:** Words climb towards 'known' on spelling alone, review intervals grow too long, and a player who writes a sentence down never learns what it said.
- **Shown by:** Read the round builders, grade_of and both components. In a 240-day simulated run, 300 of 917 games above the first rung (33%) were listening or dictation.
- **Second check:** The rounds and their grading are as described, but the impact line 'Words climb towards known on spelling alone' is overstated. These rounds are only given to words whose meaning the player has already got right on an earlier day (rung Hear, and Make for dictation), and they are mixed with review cards, choice, write and cloze rounds.
- **Fix:** Show the word's gloss and the sentence's English once answered. Use the heard-to-meaning options of the sidecar in ordinary sessions, or keep a separate schedule for listening as for genders and tenses.

#### LEARN-17 · Medium · While a grammar lesson is unfinished, Inicio never proposes the next verb tense, though the code says 'nothing waits for it'

- **Where:** `src/routes/+page.svelte:193-211`, `src/lib/lessons.ts:25-28`
- **Problem:** Home renders {#if lesson} … {:else if tense}. The lesson card stays until the lesson has been played to its end, and nothing dismisses it. A player who skips 'Ser o estar', readable from about 130 words, never again sees a proposal to open the perfecto, pretérito, imperfecto and so on. Unopened tenses keep all sentences and conjugation rounds in the present.
- **Effect:** Players who do not want that lesson can stay in present-tense-only Spanish without being told that more is available.
- **Shown by:** Profile with 1,836 words met, 14 sessions played and seven tenses closed (all past their advised word counts): Home's text shows 'Una lección nueva: Ser o estar' and no tense proposal.
- **Second check:** Stands as written, with one detail to add. Between 80 words and the point where the lesson becomes readable (about 130) Home does propose the perfecto, so the gap starts when the lesson does. Gramática still marks the next tense as 'El siguiente · ¡Es buen momento!'. The fix is fine.
- **Fix:** Show both proposals, or let the lesson card be dismissed.

#### LEARN-18 · Medium · Placement leaves every tense but the present closed, so a player placed at B2 gets only present-tense sentences and verb forms

- **Where:** `crates/tilde-app/src/session/placement.rs:70-104`, `crates/tilde-app/src/tenses.rs:27-46`, `src/routes/placement/+page.svelte:209-232`
- **Problem:** placement_result() marks words but does not open or mention tenses. All seven closed tenses have advised thresholds of at most 800 words, and a cut of 1800 is far past them. The player has to find Gramática and open each one, or pass seven separate checks. The placement result screen says nothing about it.
- **Effect:** Intermediate players see material far below the level they were just told they have, with no hint why.
- **Shown by:** tenses_list after a 1,794-word placement: only presente open. In 14 simulated days all 14 conjugation rounds were in the present and all example sentences were limited to it.
- **Second check:** Two details. Opening everything takes seven taps on one page ('Abrir de todos modos'); the checks are optional. 'With no hint why' is slightly strong: Gramática says that sentences and games use only open tenses, and Home would propose the perfecto once 'Ser o estar' has been played (see learning-design-10).
- **Fix:** After placement offer to open the tenses whose word count is already passed, with one short check or a single tap, and link to Gramática from the result.

#### LEARN-19 · Medium · An advanced player cannot skip ahead: new words start at rank 1800 and come three a session, and each 'Ya me la sé' uses up one of the three

- **Where:** `crates/tilde-app/src/session/placement.rs:30-35`, `crates/tilde-app/src/session/mod.rs:229-264`, `docs/STATUS.md:39-45`
- **Problem:** Placement is capped at rank 1800 because a word wrongly left 'costs a tap'. It costs more: the new-word budget is fixed when the session is made (2 quick, 3 normal, 6 deep), a known word is not replaced by another, and its quiz round still comes. There is no bulk 'I know these' and no second placement.
- **Effect:** For a B2 or C1 speaker the new-word part of the app teaches almost nothing for a year or more of daily play.
- **Shown by:** The word database has 3,187 teachable words at ranks 1800-5000 and 6,164 up to 8000. At 3 a session that is over 1,000 normal sessions to reach rank 5000.
- **Second check:** 'Cannot skip ahead' is too strong. Sessions cannot, but a player can add or mark any word one at a time in Explorar (word_add, word_mark_known), and add words from a story or an imported subtitle file.
- **Fix:** Draw a replacement when a word is marked as known, let placement go on past 1800 for players who miss nothing, or offer a quick 'which of these do you know?' list.

#### LEARN-20 · Low · Inicio says '0 palabras' for the first five to nine days, while Gramática and Historias count the same words as ones you have or know

STATUS accepts '0 palabras' after a first session, but it lasts far longer, and Home does not show the number of words met (wordsLearning is used nowhere in the UI).  
**Fix:** Show 'N aprendiendo · M conocidas' on Inicio, and use 'has visto' rather than 'conoces' where words met are counted.  
`src/routes/+page.svelte:109`, `src/lib/tenses.ts:84-92` +3

#### LEARN-21 · Low · The level names run out after 4,500 XP: a daily player is 'Bilingüe' and then 'Leyenda' within a month while the same header says MCER A1

Every level costs 500 XP and there are ten names, so everything from level 9 is 'Leyenda' for good. A normal session gives 150-220 XP and a deep one about 470, nearly a level.  
**Second check:** One figure is off: a deep session gives about 470 XP only with every answer right (measured 472-484). At 85% right it gave 230-390.  
**Fix:** Let the cost of levels grow, add names, or tie the names to words known.  
`crates/tilde-core/src/lib.rs:38-56`, `crates/tilde-app/src/session/score.rs:84-108` +1

#### LEARN-22 · Low · Only one grammar lesson and one story exist, so both sections are used up after a few minutes

Gramática and Historias are two of the eight navigation entries, but each holds a single item: ser/estar, and a story for 150 words.  
**Second check:** There is one lesson and one story, as the docs say. But Gramática does not hold a single item and is not used up in minutes: it is also where the eight tenses open one by one, from 0 to 800 words, which is most of a year at one normal session a day.  
**Also:** Grammar lessons and mini stories have one text each: no story for 500 or 1,200 words, and no lesson on a tense; There is only one story and one lesson, so Historias has nothing for anyone past the first level  
**Fix:** Write lessons for the tenses first, since players open those, and the planned stories for 500 and 1,200 words.  
`crates/tilde-app/lessons/ser-estar.txt`, `crates/tilde-app/stories/eres-tu-hijo.txt` +2 · *already noted in the docs*

#### LEARN-23 · Low · The badge 'Imparable' (25 right in a row) can only be earned in a deep session, and nothing says so

The combo starts at 0 in every session, and every kind but the deep one has fewer than 25 answers: quick 10, normal 19, Solo repaso 20, Palabras difíciles 20, El/la 12, sidecar 12, lesson 10.  
**Fix:** Carry the combo over between sessions, or say 'en una sesión profunda' in the description.  
`crates/tilde-app/src/session/score.rs:110-116`, `crates/tilde-core/src/lib.rs:69` +1

#### LEARN-24 · Low · Self-graded review cards pay more XP for a better claim: 'Fácil' 12, 'Bien' 10, 'Difícil' 7, 'Otra vez' 2 and a broken combo

The card asks 'Sé honesto: tu memoria decide cuándo volver a verla', but the reward pulls the other way.  
**Fix:** Give a review card the same XP for any grade, and leave its self-grade out of combo and accuracy.  
`crates/tilde-app/src/session/score.rs:84-95`, `src/lib/components/rounds/ReviewCard.svelte:34-39`

#### LEARN-25 · Low · A due word often comes up twice in one session, as a review card that shows the answer and again as a match or game

gen_mixed takes the due cards for review and also fills the games pool with the cards due soonest, which include the same ones. Nothing removes the overlap and the order is random.  
**Second check:** The overlap is real: about 1.7 older words per normal session are graded twice, and in about half the cases the flip card comes first and gives the answer away.  
**Fix:** Leave words chosen for review cards out of the games and match pools while there are others.  
`crates/tilde-app/src/session/mod.rs:646-655, 695-722`

#### LEARN-26 · Low · With about 100 words met, some 40 % of build rounds are solved by the capital letter and the full stop

Tiles keep the sentence's capital and final punctuation, and sentences at this stage have three or four words.  
**Fix:** Lowercase the first tile (unless it is a name) and take the end punctuation off the tiles, or ask for at least four or five tiles. graded_as ignores both already.  
`crates/tilde-app/src/session/rounds.rs:284-302`, `crates/tilde-app/src/session/mod.rs:298-314`

#### LEARN-27 · Low · 26 of the 1,092 set phrases said to be asked about can never come up, among them "en voz baja", "hora punta" and "hacer las maletas"

A phrase opens only once one of its sentences is readable. For 26 phrases the only sentence found has a token nobody can explain, so they stay closed even to a player who knows every word.  
**Fix:** In `shows`, let "one's" and "someone" match any possessive or pronoun.  
`crates/tilde-app/src/reading.rs:736-738`, `crates/tilde-app/src/phrases.rs:184-200` +1

#### LEARN-28 · Low · A right answer on a word marked as known brings its review 60 days closer

mark_known stores stability 120 with a due date 180 days away. The two disagree: at 90% retention, stability 120 means 120 days.  
**Second check:** 60 days is the same-day figure. The loss shrinks and is gone for answers given 20 or more days after marking.  
**Fix:** Use matching numbers (stability 180 for 180 days, or due in 120 days), or never move a due date earlier on a right answer.  
`crates/tilde-app/src/deck.rs:241-254`

#### LEARN-29 · Low · A missed set phrase that had lasted a week or more still counts as 'not missed since' and gets the harder gap question next

meaning_stuck treats stability >= 1.0 (SLIPPED) as 'hasn't missed it since', and ladder.rs says 'Below this a word was missed the last time'.  
**Second check:** The limit for words is too high in the finding. A forgotten word stays on Make (writing rounds) from a stability of about 103 to 130 days, depending on its difficulty, not 200.  
**Fix:** Record whether the last answer was a miss (last grade, or a lapse flag cleared by the next right answer on a later day) and use that instead of a stability threshold.  
`crates/tilde-app/src/session/phrases.rs:93-104`, `crates/tilde-app/src/session/ladder.rs:14-16, 32-35`

#### LEARN-30 · Low · Phrase gaps use sentences where the words mean something else ("Tienes sentido del humor" for "tener sentido = to make sense")

For a verb phrase `shows` drops the English verb and looks only for the rest of the gloss, so "to make sense" is satisfied by "sense of humour".  
**Fix:** Require a form of the English verb as well where the rest is one common word, or keep a list of longer phrases that cancel a match ("de una vez", "sentido de/del", "sentido común").  
`crates/tilde-app/src/phrases.rs:184-200`, `crates/tilde-app/src/reading.rs:446-478` +1

#### LEARN-31 · Low · Set-phrase questions can offer a second right answer that ALIKE does not know

Wrong answers are excluded by shared gloss parts, shared English words over 3 letters and the hand-made ALIKE groups.  
**Fix:** Add these pairs to ALIKE. They were found by reading the 1,134 glosses side by side, which is worth repeating after each rebuild.  
`crates/tilde-app/src/phrases.rs:28-98`, `crates/tilde-app/src/session/phrases.rs:124-145, 179-211`

#### LEARN-32 · Low · `shape_of`/`verb_of` misfile common phrases, so many gaps give their answer away by grammar

Wrong answers should be "built like" the phrase. But any two-word phrase whose first word has over 3 letters and whose second is a noun counts as a `Thing`, so "otra vez", "cada vez", "alguna vez", "rara vez", "algún día", "tengo hambre" and "entre rejas" get noun phrases as rivals.  
**Second check:** The misfiled phrases are right, but not one cause: 'base de datos' becomes Other because reading.rs strips a final 'se' from noun lemmas too ('base' -> 'ba'), and 'puesta de sol' because it is linked to 'puesto'.  
**Fix:** Treat phrases ending in vez or día after a determiner, and those starting with a preposition or a conjugated verb, as adverbial.  
`crates/tilde-app/src/phrases.rs:123-146`, `crates/tilde-app/src/session/phrases.rs:121-137` +1

#### LEARN-33 · Low · The meaning shown in some "¿El o la?" rounds tells the gender

The gloss is on screen from the start. For tercera, cuarta, quinta, sexta and santa it reads e.g. "fourth (feminine)", for porqué "reason, cause (el porqué: the why)", for revés "inside out (al revés)" and for vera "side (a la vera de: beside)".  
**Fix:** Strip a bracketed note from the gloss in article rounds, or leave these nouns out.  
`crates/tilde-app/src/session/articles.rs:157-175`, `src/lib/components/rounds/Article.svelte:54-57` +1

#### LEARN-34 · Low · The bare text of one set phrase is used as an example sentence for another

`find_uses` skips a phrase's own text row but not the text rows of other phrases.  
**Second check:** The mechanism, the two cases and the fix are right, but "rarely" understates it. Only two phrases are affected, but for them the fragment is a common pick: about 30-40% of cards and gaps for "querer decir" (one of the commonest phrases, id 26) for a player with 200-300 words, and about half of the cards and gaps for "descansar en paz" at every size where it is open.  
**Fix:** Skip rows that are any phrase's `text`.  
`crates/tilde-app/src/reading.rs:457-478`

#### LEARN-35 · Low · Grammar around the gap rules out cloze options: other genders, and only 'un' and 'una' for el/la/los/las

Wrong answers match part of speech and number, not gender. 'Debe de haber una ___' offers manera / nombre / chico / acuerdo.  
**Fix:** Prefer distractors of the noun's gender when a determiner or article precedes the gap.  
`crates/tilde-app/src/session/rounds.rs:211-229`, `crates/tilde-app/src/content.rs:272-294`

#### LEARN-36 · Low · A cloze can leave its answer visible elsewhere in the sentence

cloze_round blanks the first token spelled like the form and doesn't look for a second one. write_round refuses such sentences because 'one that has it twice would give it away'.  
**Fix:** Return None from cloze_round when words_in finds the target more than once, as write_round does.  
`crates/tilde-app/src/session/rounds.rs:188-198, 85-92`

#### LEARN-37 · Low · With a small deck a review card can show the very sentence that a later round of the session quizzes

Review cards are generated after the games and fall back to a sentence already used when a word has no other.  
**Fix:** When a card has to reuse a sentence that a quiz of this session uses, place the card after that quiz, or show the card without a sentence.  
`crates/tilde-app/src/session/mod.rs:385-394, 715-723`

#### LEARN-38 · Low · Writing 'u' or 'e' is asked as «or» / «and» with the hint '_', where 'o' and 'y' are marked wrong

has_a_double leaves out words that the first letter and the length can't tell apart.  
**Fix:** In has_a_double compare only length and meaning when the lemma has one letter, or don't ask one-letter words in Write unless there is a sentence.  
`crates/tilde-app/src/session/rounds.rs:104-105`, `crates/tilde-app/src/content.rs:325-342` +1

#### LEARN-39 · Low · In Spanish-first mode, stock wording between commas counts as a shared meaning, so the answer is the only option of its kind

gloss_parts cuts at ',' and ';', which suits English glosses but not Spanish definitions, which are sentences.  
**Fix:** Compare Spanish definitions by whole senses (split at ';' only), and ignore a short list of stock phrases.  
`crates/tilde-app/src/session/options.rs:87-109, 112`, `crates/tilde-app/src/session/rounds.rs:337-346` +1

#### LEARN-40 · Low · 'Hablar' stops at two sentences for a small deck although more could be said

The comment says 'each word once, as long as there are others', but the `said` filter applies in both passes, so a word is never used for a second sentence. Home promises 'Di 8 frases'.  
**Fix:** After the two passes, go round again without the `said` filter until there are n rounds or no unused sentence is left.  
`crates/tilde-app/src/session/mod.rs:589-606`, `src/routes/+page.svelte`

#### LEARN-41 · Low · Words without an example that shows their meaning are passed over for good, not 'until a few more words are met'

next() takes the first word of the 40-word window that could_meet, which needs a sentence with quality 0. A word that has none, whatever the player knows, is always overtaken.  
**Fix:** Once a word has been overtaken by more than a set number of ranks (say 100), teach it with a quality-1 example or none.  
`crates/tilde-app/src/session/teach.rs:11-20, 38-45`, `crates/tilde-app/src/reading.rs:755-766` +1

#### LEARN-42 · Low · Review places that aren't needed are dropped, so a session with nothing due is a third shorter

shape() reserves a third to two fifths of the rounds for due cards. When fewer are due, the places aren't given to games, although the deck could fill them.  
**Second check:** One detail: Quick with nothing due has 9-10 rounds, so it does about meet its round_count of 10.  
**Fix:** Add n_review - due.len() to the number of games, and state in round_count or shape what is counted.  
`crates/tilde-app/src/session/mod.rs:246-253, 645-650, 219-231`

#### LEARN-43 · Low · For beginners the wrong options are often words never taught, so the answer is the only familiar one

Recall, listening and cloze rounds take wrong answers from the whole dictionary by closeness in rank, not from words the player has met.  
**Fix:** Prefer words the player has met, or ones introduced in the same session, as wrong answers when there are enough.  
`crates/tilde-app/src/content.rs:270-326`, `crates/tilde-app/src/session/rounds.rs:210-235`

#### LEARN-44 · Low · Ordinary sessions have no rule for words that never stick: a few hopeless words take half of all review cards

A missed word is due again within hours and sorts among the first due, with no limit after many lapses. The remedy, 'Palabras difíciles', is a separate session the player has to choose.  
**Second check:** The figure depends on a hard model, one word in ten never or rarely remembered; I measured 40 to 44% of the review cards rather than half.  
**Fix:** After some number of lapses, show the word's card again in place of a question, space it out, or suggest the tricky-words session after a normal one.  
`crates/tilde-app/src/deck.rs:270-276`, `crates/tilde-app/src/session/tricky.rs:16-62`

#### LEARN-45 · Low · README says combos are 'earned once and never lost', but a miss resets the combo, and the words-known count and MCER level can go down

score_round() sets the combo to 0 after a wrong answer, and with it the XP bonus of up to 10 per answer.  
**Fix:** Take combos out of that sentence and say that the count of known words follows what is remembered now, or show the highest level reached.  
`README.md:20-21`, `crates/tilde-app/src/session/score.rs:73-81` +2

#### LEARN-46 · Low · Pure frequency order leaves everyday words for months: 'gracias' on day 39, 'hola' on day 62, 'lunes' past rank 1,700

New words follow film and YouTube frequency with small adjustments, so greetings, numbers, weekdays, colours and food come scattered and late.  
**Second check:** The facts stand. Teaching by frequency is a stated decision (README 'Words in order of use', STATUS 'New words are not strictly by frequency').  
**Fix:** Bring a small set of greetings, numbers, weekdays and basic needs forward in NextWords.  
`crates/tilde-app/src/session/teach.rs:21-56`, `docs/STATUS.md:63-68`

#### LEARN-47 · Low · The tricky-word card lists the synonyms of all senses in one line without saying which sense

Explorar shows the shared meaning beside each group of synonyms; tricky.rs drops it, so the card reads 'Sinónimos: amplio, viejo' for grande or 'dama, esposa' for señora.  
**Fix:** Send the groups with their meaning, as Explorar does, or list only the synonyms of the first meaning.  
`crates/tilde-app/src/session/tricky.rs:123-128`, `src/lib/components/rounds/TrickyWord.svelte:113-115`

#### Info: harmless today

- **LEARN-48** The simulated learner behind several scheduling decisions is not in the repository. *Fix:* Commit the simulator as an ignored test or an example binary, with the assumptions it was run with. `docs/STATUS.md:143-163`
- **LEARN-49** Build accepts one order although the dictionary itself has the other for 117 sentences with the same English. *Fix:* Send the other orders found in the database along with the round and accept them. `crates/tilde-app/src/session/rounds.rs:32-46`, `src/lib/components/rounds/Build.svelte` +1 · *already noted in the docs*

## Playing: rounds, keys and session flow

#### PLAY-01 · High · Typing rounds mark correct answers wrong when the player has an English keyboard: no way to enter ñ or accents is offered

- **Where:** `src/lib/grading.ts:24-36, 65-68`, `src/lib/components/rounds/Write.svelte:73-95`, `src/lib/components/rounds/Conjugation.svelte:68-87`, `src/lib/components/rounds/ListenType.svelte:78-100`
- **Problem:** Tilde is for English speakers, but Write, Conjugation and Dictation give no on-screen ñ/á/é/í/ó/ú/ü keys, no substitution (n~, a') and no hint about layouts. The graders are strict exactly where an English keyboard fails. 'ano' for 'año' and 'el nino come' for 'El niño come.' are misses. 'hablo' for 'habló' and 'hablara' for 'hablará' are misses too ('La tilde cambia la forma'). The docs record the grading decision (ñ is its own letter, an accent that makes another form is a miss) but never say how the player is meant to type it.
- **Effect:** On a desktop with a US/UK layout, common answers the player knows are graded as lapses. A tense check forgives only one miss of five, so the pretérito or futuro check can be impossible to pass. The only escape is 'No ha sido culpa mía' each time.
- **Shown by:** Playwright on /play: Write answer 'año', typed 'ano' -> submit correct=false. Dictation 'El niño come.', typed 'el nino come' -> correct=false. Conjugation 'habló' typed 'hablo' and 'hablará' typed 'hablara' -> correct=false. content.db, 94 of the 100 commonest verbs that are asked: the unaccented spelling is another form for 38 of 94 in pretérito yo and él, and 48 of 94 in futuro tú and él. 27 words in the top 1,500 contain ñ (año, señor, niño, mañana, pequeño...), and 2,105 of 50,408 sentences of 40 characters or fewer do. No accent helper exists anywhere in src (grep).
- **Fix:** Show a small row of insert buttons (ñ á é í ó ú ü) under the three inputs on devices with a keyboard, or accept sequences such as n~ and a'. Until then, treat n for ñ in Write and Dictation as a shown slip, like a missing accent.

#### PLAY-02 · Medium · An answer whose submit fails is dropped for good: the flow never resends it, although the backend allows it and the docs promise it

- **Where:** `src/lib/sessionFlow.ts:364-399`, `crates/tilde-app/src/lib.rs:325-330, 767-771, 829-832`, `docs/ARCHITECTURE.md:318-320, 1019`
- **Problem:** If round_submit fails once (phone loses Wi-Fi for a moment, 30 s timeout, busy or full disk), sessionFlow shows the error toast and moves on. The answer is never sent again, its progress dot still turns green or red as if it counted, and a miss cannot be taken back. round_submit is idempotent (Session.answered), and both the Rust comment and ARCHITECTURE say 'the round can be answered again', but no code path in the UI does that.
- **Effect:** Reviews are lost on every network hiccup of the web version. A lesson or check played perfectly is not credited, and the player gets no explanation.
- **Shown by:** Playwright: played all ten questions of lesson ser-estar right, with only the first round_submit aborted (internetdisconnected).
- **Fix:** Keep the failed RoundResult and resend it (with a short backoff, before the next submit and before finish). Only tell the player when it finally fails, and mark the dot as unsaved. Correct ARCHITECTURE lines 318-320 and 1019 if no retry is wanted.

#### PLAY-03 · Medium · Digit shortcuts in play answer questions on Ctrl/Alt/Cmd+digit and on key auto-repeat; switching browser tabs with Ctrl+1 submits an answer

- **Where:** `src/lib/keys.ts:20-24`, `src/lib/components/rounds/Choice.svelte:51-56`, `src/lib/components/rounds/Cloze.svelte:31`, `src/lib/components/rounds/Listen.svelte:45` +2
- **Problem:** optionFromKey looks only at e.key. keys.ts itself says a held key 'would answer every question left' and that 'Ctrl+0 is not 0', but only the placement quiz (choiceFromKey) and the tiles have the modifier guard, and only the placement quiz the repeat guard. In choice, cloze, listen, article and the sidecar, Ctrl+1..4 (switch tab on Windows and Linux Chrome), Alt+1..4 (Linux Firefox) or Cmd+1..4 picks that option before the browser changes tab. A digit held longer than the reveal answers the next questions unread.
- **Effect:** A wrong answer is graded while the player is leaving the tab, which lowers the word's strength. The sidecar is meant to run next to a film, where this is most likely.
- **Shown by:** Headed Chromium under Xvfb with a 'film' tab first and Tilde second, and a real xdotool Ctrl+1: the browser went to the film tab and Tilde sent round_submit {correct:false, given:'Son'} (screenshots before and after).
- **Fix:** Give optionFromKey the event and return null for repeat, ctrlKey, altKey and metaKey, as choiceFromKey does, and use it in the five places. Add those cases to tests/keys.test.ts.

#### PLAY-04 · Medium · After answers fail to save, the session plays on and its last screen says 'Tus respuestas ya estaban guardadas'

- **Where:** `src/lib/sessionFlow.ts:360-372`, `src/routes/play/PlaySession.svelte:246`, `src/routes/sidecar/+page.svelte:181`, `crates/tilde-server/src/main.rs:186`
- **Problem:** When round_submit fails (network down, 502, or the server restarted and answers 422 'esta sesión se ha cortado'), the round advances as if it had been graded. The answer is dropped with no retry, and the player can go through all remaining rounds. session_finish then fails too, and the end screen states that the answers were already saved. That is false for every answer after the cut.
- **Effect:** A player on a home server or a flaky connection can lose most of a session and be told it is safe.
- **Shown by:** I played 4 rounds, restarted tilde-server and played on. All 7 later submits returned 422. The DB stayed at reviews=4, cards=4 and the same events row.
- **Second check:** True as written, but add that an error toast with the reason appears from the first failed answer and stays up ('Tilde se ha reiniciado y esta sesión se ha cortado...' or 'No se puede conectar con Tilde.'). So the player is not wholly uninformed; the end screen then contradicts it.
- **Same root, also seen as:** The end screen says "Tus respuestas ya estaban guardadas" when none of them were; A session cut off by an update plays on to its end, then claims 'Tus respuestas ya estaban guardadas'; After the server restarts mid-session, the last screen says 'Tus respuestas ya estaban guardadas' although the later answers were refused; After an update cuts a session off, the page goes on asking all its remaining rounds; After an outage the end-of-session screen says "Tus respuestas ya estaban guardadas" when most of them were not
- **Fix:** Treat 'session cut' as the end of the session at once. For network errors keep unsent answers and retry them. Show the 'ya estaban guardadas' text only if every submit succeeded, otherwise say how many were not saved.

#### PLAY-05 · Medium · Modo secundario ends after 12 questions and can only be left, though it is meant to run beside a film without the mouse

- **Where:** `crates/tilde-app/src/session/mod.rs:224`, `src/routes/sidecar/+page.svelte:280-297`, `README.md:54-56`
- **Problem:** gen_sidecar makes at most 12 rounds. The final screen offers only 'volver' or Esc, both to Inicio. No key or button starts another round of questions, so going on means Inicio and then the sidecar card again. That is a minute or two of questions next to a two-hour film.
- **Effect:** The mode does not do what it is described for, and its badge is a chore.
- **Shown by:** Played it by keyboard in Chromium: '¡Hecho!' after 12 rounds. Enter, Space, 1 and R then did nothing and the page stayed. /play has '🔁 Otra', the sidecar does not.
- **Second check:** Stands as written. For precision: rounds wait for an answer, so 'a minute or two' is the length at a steady pace; somebody who answers now and then gets longer out of one batch. The fix is right.
- **Fix:** Load the next batch when one runs out until the player leaves, or make Enter on the final screen start another.

#### PLAY-06 · Medium · A response cut off mid-body, or a 200 that is not JSON, is treated as a successful null: endless 'Preparando la mesa…', placement quiz for an existing player, silent loss of answers

- **Where:** `src/lib/api.ts:60-62`, `src/lib/sessionFlow.ts:320, 372-387, 547-555`, `src/routes/+page.svelte:57`
- **Problem:** httpInvoke does `await res.json().catch(() => null)` and, if res.ok, returns that null as T. When the connection drops after the headers, or a reverse proxy answers 200 with its login page, every command 'succeeds' with null. start() then hits `if (!s) return;` and stays in phase 'loading' for ever with no error. placement_status null means 'never placed', so Home sends the player to the placement quiz. round_submit null is taken as a failed submit, but no toast was shown. Leaving through the ✕ reports "Cannot read properties of null (reading 'newBadges')".
- **Effect:** Contradicts the stated purpose of invoke() ('fails after a while instead of leaving a spinner up forever').
- **Shown by:** Proxy that sends half of the body and closes the socket, with the real built UI in Chromium. session_start truncated: still 'Preparando la mesa…' after 36 s, no toast. placement_status truncated on a 120-word profile: URL became /placement. profile_get truncated: Home blank.
- **Fix:** In httpInvoke read the text and JSON.parse it. If the read or the parse fails, throw 'No se puede conectar con Tilde.' whatever the status is. In start(), treat a missing session as a failure.

#### PLAY-07 · Medium · In Modo secundario, Enter on an empty dictation box counts as a wrong answer

- **Where:** `src/routes/sidecar/+page.svelte:114-131, 153-161`, `src/lib/components/rounds/ListenType.svelte:39`
- **Problem:** answerTyped() doesn't check that anything was typed. The same round in a normal session refuses blank answers (`typed.trim() === ""` returns), and the sidecar's own touch button is disabled while the box is empty, but its Enter key isn't guarded. Enter is also the key that leaves a held miss, so a second press of it lands on the dictation that has just appeared.
- **Effect:** In the mode made for playing by keyboard with half an eye on a film, a stray Enter lowers the word's memory and ends the dictation unheard.
- **Shown by:** Played /sidecar up to a listen_type round and pressed Enter at once: round_submit was sent with given "", correct false, wordCorrect false, durationMs 291, and the answer was shown.
- **Fix:** Return from answerTyped() when typed.trim() is empty, as ListenType.svelte does.

#### PLAY-08 · Medium · Clicking 🔊 in a dictation takes the focus out of the answer box, so further typing and Enter are lost

- **Where:** `src/lib/components/rounds/ListenType.svelte:26-28, 55-61, 69-75`
- **Problem:** Replaying in the middle of the answer is the normal way to do a dictation. After a click on 🔊 the button keeps the focus. Letters typed next go nowhere, Space replays the clip instead of writing a space, and Enter replays instead of submitting. On a phone the tap also closes the on-screen keyboard. ListenType has no window-level Enter handler either, unlike Write and Conjugation.
- **Effect:** Every mouse replay interrupts the answer: the player has to click back into the box each time, or finds words missing.
- **Shown by:** Playwright: typed 'man', clicked 🔊, typed 'ana hablo' -> input value still 'man', one extra tts request from the space; Enter -> 0 submits. activeElement was BUTTON[Reproducir audio de nuevo].
- **Fix:** In play(), when called from the button, put the focus back with input?.focus(), and preventDefault on the button's pointerdown so that the phone keyboard stays up.

#### PLAY-09 · Medium · Build round: pressing Enter on a focused tile a second time, or holding it, submits the unfinished sentence as a miss

- **Where:** `src/lib/components/rounds/Build.svelte:30-38, 57-76`
- **Problem:** Placing a tile removes its button from the tray, so the focus falls to &lt;body>. The window handler reads an Enter there as 'Comprobar' and has no e.repeat guard. A player who Tabs to a tile and presses Enter twice, or holds it past the repeat delay, has a one-word sentence graded. An Enter on a nav link (an &lt;a>, not a button) also submits what is in the row while navigating away.
- **Effect:** Anyone building the sentence with Tab and Enter loses rounds, and the focus is thrown back to the start of the page after every tile.
- **Shown by:** Playwright: focus tile 'Yo', Enter held 500 ms -> submit {correct:false, given:'Yo'}. Focus tile, Enter -> activeElement is BODY; second Enter -> submit {correct:false, given:'Yo'}.
- **Fix:** After a tile is placed or removed, move the focus to the next tile or to the row. In onKey ignore e.repeat and any target that is a control (reuse activates()).

#### PLAY-10 · Low · On a phone the error toast covers 'Seguir' and stays until it is dismissed

When an answer can't be saved, the toast sits at the bottom of the window, on top of the held panel or the '¡Lo tengo!' button, and has no timeout.  
**Fix:** Show errors at the top while in a session, or let them go after a few seconds, and offer to retry rather than reload.  
`src/routes/+layout.svelte:287-303`, `src/lib/components/Held.svelte:81-90`

#### PLAY-11 · Low · Conjugation still shakes the input itself, so in the desktop app (WebKit) a missed answer slips down in its box

Write and ListenType wrap the input and shake the wrapper, with the comment 'WebKit moves the text of an animated input down'. Conjugation has anim-shake on the input and still has the bug.  
**Fix:** Use the same wrapper div with class:anim-shake as Write.  
`src/lib/components/rounds/Conjugation.svelte:79-84`, `src/lib/components/rounds/Write.svelte:74-75` +1

#### PLAY-12 · Low · Conjugation marks 'yo hablo' wrong where 'hablo' is expected

Write forgives a leading article (gradeWord), but gradeForm does not forgive the subject pronoun of the very person that was asked.  
**Fix:** Strip a leading yo/tú/él/ella/usted/nosotros/... that matches round.person before grading.  
`src/lib/grading.ts:65-68`, `src/lib/components/rounds/Conjugation.svelte:29-40`

#### PLAY-13 · Low · After an update, the automatic reload can throw away the session the player has just started

newest.ts says to call loadNewest only where nothing is under way that a reload would end.  
**Fix:** Check the version in beforeNavigate or before starting the session, and skip the reload once a round has been answered.  
`src/routes/+layout.svelte:19-21`, `src/routes/play/+page.svelte:16-21` +1

#### PLAY-14 · Low · After 'Salir' the round stays on screen and playable until the server answers, and those answers are discarded

exitSession closes the dialog and awaits flow.exit() (the pending submit, then session_finish, up to 30 s each) before it navigates.  
**Fix:** Navigate at once and let the finish run in the background, as leave() already does, or show a 'Guardando…' state.  
`src/routes/play/PlaySession.svelte:210-214`, `src/lib/sessionFlow.ts:544-556`

#### PLAY-15 · Low · Choice: the options that were neither chosen nor right don't fade after answering, because anim-pop overrides opacity-40

Choice buttons carry anim-pop, whose fill mode `both` keeps opacity: 1 applied after it ends.  
**Fix:** Use `backwards` instead of `both` for .anim-pop, or drop anim-pop once chosen !== null.  
`src/lib/components/rounds/Choice.svelte:69-76`, `src/app.css:148-155`

#### PLAY-16 · Low · On a phone the 'what happened?' reasons after 'No ha sido culpa mía' appear below the screen

Held scrolls into view once, on mount. Pressing the undo replaces one button with a question and up to three buttons, which is taller, and nothing scrolls to them.  
**Fix:** Scroll the panel into view again when view.undo becomes 'done'.  
`src/lib/components/Held.svelte:34-41, 102-119`

#### PLAY-17 · Low · At 940x620 the praise pill covers 'Comprobar' and 'Ya me la sé' of the next round

The pill appears over the round that follows, at a fixed place near the bottom, where small windows have their buttons.  
**Second check:** It does not happen after every right answer, only when the next round is a new-word card or a write round.  
**Fix:** In a `short:` window show the pill in the top bar.  
`src/routes/play/PlaySession.svelte:556-570`

#### PLAY-18 · Low · Confetti moves per frame, not per second: on a 144 Hz screen it is gone in about half the time

tick() adds fixed amounts to position, speed and rotation on every animation frame, so the speed depends on the refresh rate.  
**Fix:** Scale velocity, gravity and rotation by the time since the last frame, capped at about 50 ms.  
`src/lib/confetti.ts:46-73, 36-40`

#### PLAY-19 · Low · Nothing tells browsers not to translate the page: Chrome offers English on the quiz, which would give the answers away

The page is lang='es' and its players have English browsers, so Chrome shows its 'Spanish / English' translation bar on every screen.  
**Fix:** Add translate="no" to &lt;html> and &lt;meta name="google" content="notranslate"> to app.html.  
`src/app.html:1-20`

#### PLAY-20 · Low · Half-typed answer is submitted as a miss when Enter is pressed on ✕ or a nav link in Write and Conjugation

The window handler calls requestSubmit for any Enter that isn't in a text field, without checking whether the press belongs to a focused button or link.  
**Fix:** Guard with activates(e) instead of !typingInto(e).  
`src/lib/components/rounds/Write.svelte:50-53`, `src/lib/components/rounds/Conjugation.svelte:42-48`

#### PLAY-21 · Low · No 'No lo sé' in Write, Conjugation, Dictation or Build: a player who doesn't know the answer must type or place something wrong

An empty answer is ignored and 'Comprobar' is disabled, and there is no way to give up or skip. The same goes for dictations when nothing can be heard (on a bus, no headphones).  
**Fix:** Add a quiet 'No lo sé' button that submits a miss with no `given` and shows the answer.  
`src/lib/components/rounds/Write.svelte:36-38, 102-106`, `src/lib/components/rounds/Conjugation.svelte:29-31` +2

#### PLAY-22 · Low · '¡Bien! Con su tilde: come' is shown when the player added an accent that the word doesn't have

The 'accents' verdict covers missing and superfluous accents and a missing diaeresis alike, but the text always says 'with its accent'.  
**Fix:** Use neutral wording ('Se escribe así: …'), or say 'sin tilde' when the answer has none.  
`src/lib/components/rounds/Conjugation.svelte:88-89`, `src/lib/components/rounds/Write.svelte:96-97` +1

#### PLAY-23 · Low · Cloze never shows the finished sentence, and Cloze, Build and Conjugation never say the answer

After a Cloze answer, right or wrong, the card still reads 'Estoy en ___.'; the learner has to combine the green option and the gap in their head. The same goes for the sentence in Write.  
**Fix:** Fill the gap with the highlighted answer once it is answered, and play the sentence or form on reveal, as Write does.  
`src/lib/components/rounds/Cloze.svelte:40-45`, `src/lib/components/rounds/Write.svelte:60-65` +2

#### PLAY-24 · Low · A miss that crosses a level sets off confetti and a fanfare over the wrong answer, with no word about the level

Misses earn 1 to 4 XP, so one can cross a level. onFeedback plays levelUp and confetti whatever the answer was, while the text '¡NIVEL N!' comes only in the praise pill, which a miss does not get.  
**Second check:** The sound is sfx.levelUp, a rising five-note jingle, not sfx.fanfare. Worth adding: STATUS.md justifies 'An undo keeps the XP' with 'a level reached with them has been shown already'.  
**Fix:** Hold the celebration until the player continues, together with the level pill, or show the pill for a level-up on a miss too.  
`src/routes/play/PlaySession.svelte:116-123`, `src/lib/sessionFlow.ts:385-398`

#### PLAY-25 · Low · Confusions made by typing are never recognised as mixed-up words

What was answered is looked up only among distractor_candidates(word, 40), on the premise that it 'was one of the options'. Since words are also written, `given` can be anything typed.  
**Second check:** The title's 'never' is too strong: a typed word is recognised when it is among the 40 candidates (same part of speech, nearest in rank, no shared meaning), such as amigo for hombre or casado for cansado.  
**Fix:** Look a typed answer up as a lemma or form in the whole dictionary first, and use the distractor list only for answers that are meanings.  
`crates/tilde-app/src/session/tricky.rs:75-105`

#### PLAY-26 · Low · In Modo secundario the clicked option keeps the focus into the next question, so a second Enter answers it

The option buttons are not rebuilt for each round. After a miss made with the mouse, Enter goes on, and one more Enter clicks the focused option and answers the new question unread.  
**Fix:** Blur the option, or wrap the options in {#key view.idx}, when a new round appears.  
`src/routes/sidecar/+page.svelte:259-278, 153-161`

#### Info: harmless today

- **PLAY-27** Write confirms 'el mano' in green without showing the right article. gradeWord strips any article, so 'el mano' for 'mano' is plainly right: the box turns green with 'el mano' in it and nothing mentions 'la mano'. *Fix:* Keep it right, but when an article was typed and is wrong, show the word with its own article and hold the round, as for an accent slip. `src/lib/grading.ts:38-46`, `src/lib/components/rounds/Write.svelte:39-47` · *already noted in the docs*
- **PLAY-28** A round type the page doesn't know is a blank screen. The {#if}/{:else if} chain has no {:else}. *Fix:* Add an {:else} that offers 'Recargar' or skips the round, and a compile-time exhaustiveness check on round.type. `src/routes/play/PlaySession.svelte:343-371`
- **PLAY-29** A tile taken back in Build goes to the end of the tray instead of to its place. *Fix:* Render the tray from round.tiles filtered by what isn't in the row, which keeps the dealt order. `src/lib/components/rounds/Build.svelte:40-45`
- **PLAY-30** Listen doesn't tell the player that Space replays the audio. Space replays before answering, but nothing on screen says so, unlike the dictation ('Ctrl+Espacio para oírlo otra vez'). *Fix:* Add the same key-hint line under 🔊: 'Espacio para oírlo otra vez'. `src/lib/components/rounds/Listen.svelte:37-43, 55-61`
- **PLAY-31** Time spent in the exit dialog counts as answering time. setPaused holds back the next round, but roundStart isn't moved on, so durationMs includes the pause. *Fix:* On resume, shift roundStart by the length of the pause. `src/lib/sessionFlow.ts:348-354, 487-495`
- **PLAY-32** A session page brought back from the browser's back/forward cache is dead: clicks do nothing. *Fix:* In the layout, reload on `pageshow` when event.persisted is true, or don't end the session when the navigation has willUnload. `src/routes/play/PlaySession.svelte:145-154`, `src/routes/sidecar/+page.svelte:49-55` +1
- **PLAY-33** 'Solo repaso' tells a player with no words that 'Tus palabras están frescas'. *Fix:* Add an entry for review_only to EMPTY for when the player has no words. `src/routes/play/PlaySession.svelte:280-284`
- **PLAY-34** Session summary shows a red dot at 0 % and '🔥 0 mejor combo' after a speaking session. *Fix:* Draw the arc only above 0, and leave the combo tile out when the session had no answers. `src/routes/play/PlaySession.svelte:414-433, 441-444`

## Home, Explorar, Gramática, Historias, Frases, Estadísticas and Ajustes

#### SCR-01 · Medium · Home, Gramática, Historias and Ajustes stay on an endless loading state when a call fails

- **Where:** `src/routes/+page.svelte:39-56, 245-249`, `src/routes/grammar/+page.svelte:37-39, 210-214`, `src/routes/stories/StoryList.svelte:24-26, 41`, `src/routes/settings/+page.svelte:454-456`
- **Problem:** Home loads five calls with one Promise.all; if any single one fails (stories_list, lessons_list, badges_list, tenses_list or profile_get) nothing of Home is drawn and only a floating "~" stays, for good. Gramática keeps its 🧩 if either of its two calls fails, Historias is a totally blank page both while loading and after a failure, and Ajustes keeps saying "Cargando ajustes…". Only Estadísticas has a failed state. The global toast offers a reload, but once closed nothing on the page says what happened.
- **Effect:** A fault in an optional extra (a story or lesson proposal) takes away the player's only screen for starting sessions, and the other screens look as if they were still loading.
- **Shown by:** Each API command was answered with a 500 through page.route: "/" with stories_list failing -> main text is "~"; same for the other four; /grammar -> "🧩" …
- **Same root, also seen as:** When a screen's first request fails, several screens load forever or state something false; Home, and every other command, waits at start for the sentence index, and Home stays blank if any of its five calls fails; Historias and a story show an empty page while loading, and after a failure; Historias and a story show a completely blank page while loading; Most screens have no failed state: a load error leaves an endless loader, or claims that there is nothing
- **Fix:** Load the proposals on Home separately from profile and badges (Promise.allSettled or their own catch), and give each screen the failed state that stats/+page.svelte already has, with a retry button.

#### SCR-02 · Medium · Unknown addresses and unreachable screens show SvelteKit's bare English "404 Not Found" / "500 Internal Error" with no way out

- **Where:** `src/routes/ (no +error.svelte anywhere)`, `src/routes/+layout.svelte:69-74`, `svelte.config.js:12`
- **Problem:** There is no +error.svelte, so SvelteKit's default error component is used. When the server can't be reached (VPN off on a phone, nightly restart) and the player taps a nav link whose chunk isn't loaded yet, the page area becomes two lines of unstyled 17px text, "500" / "Internal Error": no Spanish, no explanation, no retry button and no error toast. A mistyped or old address gives "404" / "Not Found" in the same way.
- **Effect:** The commonest failure of the installed phone app (server not reachable) is reported in developer English on a blank page, against the project's rule that errors are sentences in Spanish for the player.
- **Shown by:** Playwright: opened Home, killed tilde-server, clicked Gramática, Frases, Explorar. Each time main text = "500 | Internal Error" and the list of role=alert elements was empty (screenshot taken). /nope and /grammar/nope render "404 | Not Found".
- **Fix:** Add src/routes/+error.svelte with a Spanish message per case (not found / can't reach Tilde), a "Reintentar" button that reloads and a link to Inicio.

#### SCR-03 · Medium · Slow answers still navigate, reload or add history entries after the player has moved to another page

- **Where:** `src/routes/play/PlaySession.svelte:210-214`, `src/routes/stories/StoryReader.svelte:65-84, 167-173`, `src/routes/+page.svelte:53-55`, `src/routes/placement/+page.svelte:30-36` +2
- **Problem:** Several handlers await a command and then act on the whole app without checking that their page is still showing: 'Salir' waits for the finish (backup included) and then goes to Inicio; a story that fails to load goes to /stories; Home goes to /placement on a new profile; a finished restore or reset sets location.href='/' 1.4-1.6 s later; on a phone a word card that arrives late calls pushState on whatever page is open. Explorar's confetti and sound and the story's scrollTo have the same gap.
- **Effect:** On a slow server or phone connection a running session is ended or the player lands on a page they did not choose.
- **Shown by:** Playwright with delayed answers. Salir, then Explorar: thrown to / when session_finish returned. Story opened, then Jugar: pulled out of the running session to /stories.
- **Same root, also seen as:** A story that fails to load after the player has gone elsewhere pulls them back to the list; A word's card that arrives after leaving Explorar on a phone adds a dead history entry to the next screen
- **Fix:** Set a `left` flag in onDestroy/beforeNavigate (as placement's submit already does) and return after each await when it is set. Disable leaving, or show an overlay, while a restore or reset runs.

#### SCR-04 · Medium · Inicio keeps yesterday's numbers when the app is left open or brought back to the front on a later day

- **Where:** `src/routes/+page.svelte:33-57`, `src/routes/+layout.svelte:18-22`, `src/lib/newest.ts:10-12`
- **Problem:** Home loads the profile once, when the component mounts. Nothing reloads it on visibilitychange, focus or pageshow, or when the day changes at 04:00. A desktop window left open overnight, or the installed phone app resumed the next morning, still shows the counts from the evening before: '0 repasos' although reviews became due at 04:00, and no welcome-back banner. newest.ts itself says a page 'can stay open for days, on a phone above all', but only handles a new app version, and only on navigation.
- **Effect:** The one number that says whether to practise today is wrong at the moment it matters.
- **Shown by:** Playwright against a live server with a movable clock. Evening: 'Solo repaso ... 0 repasos'. Clock moved 3 days on, visibilitychange and focus dispatched, 1.5 s wait: still '0 repasos'.
- **Fix:** Call load() again when the document becomes visible or regains focus, at least if the data is older than a few minutes. Loading the profile alone is enough.

#### SCR-05 · Medium · After the last story question is answered, "Terminar" appears outside the screen and nothing points to it

- **Where:** `src/routes/stories/StoryQuestions.svelte:104-112, 26-36`
- **Problem:** "Terminar" is only added to the page once all three questions are solved, below the last card, and nothing scrolls to it or moves the focus there. A reader at the end of the page who answers the last question sees only "¡Eso es!". The button that marks the story as read and gives the XP is below the window edge or behind the phone's nav bar. Leaving at that point saves nothing.
- **Effect:** Many readers will think the story ended with the last question and leave. Then no XP and no reading time are saved, the story stays unread, and Home keeps proposing it.
- **Shown by:** Playwright, scrolled to the end of the page before the last answer. Button top vs. visible height: 1160x780 → 808 vs 780; 940x620 → 648 vs 620; 1920x970 → 998 vs 970; iPhone 13 → 640 vs 604.
- **Fix:** When allSolved turns true, bring the button into view (scrollIntoView nearest, honouring reduced motion) and focus it, or keep a "Terminar" button always on the page, disabled until the questions are done.

#### SCR-06 · Medium · A new search in Explorar leaves the list scrolled down, with the best match out of sight

- **Where:** `src/routes/explore/+page.svelte:64-74, 208-211`
- **Problem:** The results are in a box that scrolls by itself, and nothing puts it back to the top when the results change. After scrolling through the opening list of 50 words (or an earlier search) and typing a word, the player sees the middle of the new results. The exact match, which the backend takes care to put first, is above the visible part.
- **Effect:** Everyday use on a computer: the word typed seems not to be found.
- **Shown by:** Scrolled the list to 2000 px and typed "ca": scrollTop stayed at 2000. The first results were "la ca, la casa, cada", but the box showed casar, capaz, cantar, cantidad (screenshot).
- **Fix:** In doSearch, when fresh results for a new query are shown, set the box's scrollTop to 0 (and window.scrollTo(0, 0) on a phone).

#### SCR-07 · Medium · The blur behind every card has no visible effect and halves the scrolling frame rate of long lists

- **Where:** `src/app.css:117-123`
- **Problem:** .card has backdrop-filter: blur(6px). What is behind the cards is the body's smooth gradient, so the blur changes next to nothing, but each card needs its own offscreen pass. Explorar has 50 cards on opening and Frases 100 and more, without limit.
- **Effect:** Lists scroll at 30 fps instead of 60 wherever the GPU is weak or unused, for instance WebKitGTK with compositing disabled, or a cheap phone.
- **Shown by:** Frases with 100 sentences, 390x780, Chromium with software rendering, 60 steps of scrolling, three runs each way: median frame 33 ms (p90 50 to 67) with the blur, 17 ms (p90 17) without.
- **Fix:** Drop backdrop-filter from .card, and keep it for the nav and the dialogs' backdrop, which do have content behind them.

#### SCR-08 · Medium · Adding a word in a story and tapping another before the answer marks the wrong word, and closing the panel shows a JavaScript error

- **Where:** `src/routes/stories/StoryReader.svelte:276-287`, `src/routes/stories/WordPanel.svelte:37-51`
- **Problem:** WordPanel awaits word_add / word_mark_known / word_reset and then calls onChange(to), which StoryReader resolves as onWordChange(pickedWord.wordId, …), i.e. the word on the panel at that later moment. With another word picked meanwhile, that one is shown as added. With the panel closed, pickedWord is undefined and it throws.
- **Effect:** The player believes a word is in the deck when it isn't and cannot add it there until the page reloads, or gets a raw TypeError after an action that worked.
- **Shown by:** Playwright with word_add delayed by 1.5 s: added 'vivir', then tapped 'pequeño'. 'pequeño' changed from 'nueva' to 'aprendiendo' and lost its Add button, 'vivir' still said 'nueva', and the database had a card for 'vivir' only.
- **Fix:** Pass the captured id: onChange(wordId, to) in WordPanel, and onChange={onWordChange} in StoryReader.

#### SCR-09 · Low · 'Tu mezcla de juegos' computes its percentages over the six commonest kinds only and hides the rest

stats_get cuts the mix to six kinds, and the page divides by the sum of what it received.  
**Second check:** The defect is real, but the quoted figures come from the synthetic 'veteran' seed, whose round_log is a uniform random draw over eight kinds, so they do not show what a real player sees.  
**Fix:** Send all kinds, or send the true total and add an 'Otros' row.  
`crates/tilde-app/src/lib.rs:1390`, `src/routes/stats/+page.svelte:153-167`

#### SCR-10 · Low · Any failure to load a lesson is shown as "No encuentro esta lección"

The error handler of api.lesson() throws the error away and sets `missing`.  
**Fix:** Show that screen only for the command's own "No existe la lección" error. Report anything else with reportError and offer a retry.  
`src/routes/grammar/lesson/+page.svelte:22-27`

#### SCR-11 · Low · A second error in Ajustes disappears after a fraction of its six seconds

showError starts a six-second timer without cancelling the one before it, so the first error's timer clears the second message. The 'Guardado' and 'Copiado' flashes are written the same way.  
**Second check:** The copied flash is at lines 86-87, not 68-69 (those are the saved one). How long the second message lasts depends on the gap: six seconds minus the time since the first error.  
**Fix:** Keep the timer id and clear it before starting a new one.  
`src/routes/settings/+page.svelte:49-52, 68-69`

#### SCR-12 · Low · If the answer to "Terminar" is lost, the second try counts the story twice

story_finish has nothing to tell a repeat of the same reading from a new one.  
**Fix:** Send an id made once per reading and ignore a repeat of it, in memory as sessions do or in a column.  
`crates/tilde-app/src/lib.rs:922-951`, `src/routes/stories/StoryReader.svelte:167-178` +1

#### SCR-13 · Low · One failed call in Ajustes silently drops every section that loads after it

settings, ttsInfo, contentCredits, backupFolder and disputedList are awaited one after another in a single async function.  
**Second check:** Not silent: the failed call raises the global 'Algo ha fallado' toast. What is true is that every section loading after it (credits, backup folder and restore list, 'Preguntas dudosas') is simply missing, and nothing on the page says so.  
**Fix:** Request the five independently, each with its own catch.  
`src/routes/settings/+page.svelte:39-47`

#### SCR-14 · Low · One tap in Explorar wipes or overwrites a word's schedule, with no confirmation and no undo

"↺ Reiniciar" deletes the word's card (stability, difficulty, reps, lapses) and the review dates of its article at the first tap.  
**Fix:** Offer "Deshacer" for a few seconds after either (keep the previous card), or ask first when the card has reps; hide "Reiniciar" when there is no card.  
`src/routes/explore/+page.svelte:143-162, 364-375`, `crates/tilde-app/src/deck.rs:227-248`

#### SCR-15 · Low · Screens claim "nothing here" while their data is still loading, or when it failed

Frases starts with an empty list and shows "Tu colección (0) · Aún no hay frases. ¡Importa tus primeros subtítulos arriba!" until sentences_list answers, and forever if it fails.  
**Also:** Failed or slow loads show false or empty pages: 'Aún no hay frases', 'Nada por aquí', a blank Historias; Explorar and Frases say 'nothing here' while they are still loading  
**Fix:** Keep sentences/results null until the first answer, show a loading line, and show the empty text only for an answer that is empty.  
`src/routes/sentences/+page.svelte:161-167`, `src/routes/explore/+page.svelte:20, 164-169, 212-219`

#### SCR-16 · Low · An exception while a screen is being drawn leaves its spinner up and says nothing

The layout listens for unhandledrejection only. An error thrown while Svelte draws (a duplicate each key, a missing field) is a window "error" event, and there is no &lt;svelte:boundary>, so the player sees the loading picture for ever.  
**Fix:** Add a "error" listener that calls reportError, and wrap {@render children()} in a &lt;svelte:boundary> with a Spanish failed snippet.  
`src/routes/+layout.svelte:23-28, 246-255`

#### SCR-17 · Low · Two quick changes in Ajustes can store the older one

Each click changes `settings` and sends the whole object in a request of its own. The requests aren't ordered and every answer overwrites the form.  
**Fix:** Chain the saves (one in flight, the latest state sent after it), or number them as doSearch in Explorar does and ignore stale answers.  
`src/routes/settings/+page.svelte:62-75, 191-194, 219-222 …`

#### SCR-18 · Low · Explorar finds nothing for a word typed with punctuation, an article, two spaces, a curly apostrophe or decomposed accents

The query is looked for as one raw string with `instr`, while the tier check and `search_phrases` cut it into words.  
**Second check:** Only the word search is affected: `phrase_search` cuts the query into words, so "por favor!" still finds the phrase "por favor" and the screen is not empty for it.  
**Also:** Explorar finds nothing for a noun typed with its article or with punctuation; Searching for decomposed (NFD) text finds nothing  
**Fix:** Normalise the query first: NFC, curly to straight apostrophes, punctuation and repeated spaces out, and a leading article dropped when another word follows.  
`crates/tilde-app/src/content.rs:125-209`, `crates/tilde-core/src/lib.rs:23-36`

#### SCR-19 · Low · Explorar does not find words by an English meaning that has an accent: 'fiancé' lists only 'desafío' (defiance)

The query is folded with search_key (é to e), but the SQL prefilter compares it with the unfolded gloss: instr(LOWER(gloss_en), 'fiance') > 0.  
**Fix:** Store a folded gloss key beside lemma_key, or fold the gloss in Rust before filtering, and add ï, ç, ê, â to search_key.  
`crates/tilde-app/src/content.rs:135-137, 195`

#### SCR-20 · Low · Explorar never shows that a word is Latin American or vulgar, although the database flags it

The app teaches the Spanish of Spain and keeps words flagged latam or vulgar out of lessons. Explorar lists them like any other word, with no label and with a 'Marcar como conocida' button.  
**Fix:** Add region and register to WordHit and WordCard and show a chip ('América', 'vulgar') in the list, on the card and in the story word panel.  
`src/routes/explore/+page.svelte:230-256, 264-300`, `src/lib/contract.ts (WordHit has no region or register)` +1

#### SCR-21 · Low · Explorar finds nothing for forms of several words such as 'he comido' or 'me doy cuenta'

The box invites 'palabra o forma', but a query of more than one word is only compared with the dictionary spelling of set phrases and their English.  
**Second check:** The symptom is right, but the description of the lookup is not. A query of several words is also run whole through the word search (lemmas, forms, English glosses), so 'de acuerdo' finds acuerdo and 'tener hambre' finds hambre through text in their glosses.  
**Fix:** When nothing matches, look up the single tokens (participle to verb) and match phrases with their verb in any form, as ReadingIndex already does.  
`crates/tilde-app/src/content.rs:435-457`, `src/routes/explore/+page.svelte:197`

#### SCR-22 · Low · A late placement_status answer pulls a new player out of the screen or session they have already opened

Home draws itself and only then asks for placement_status; when the answer is null it calls goto("/placement") without checking that the player is still on Home. /placement does the same the other way round (goto("/") for a finished placement).  
**Fix:** Ask for placement_status together with the other calls, before anything is drawn, and ignore the answer once the page has been left (a flag set in onDestroy, as `left` in placement/+page.svelte).  
`src/routes/+page.svelte:52-55`, `src/routes/placement/+page.svelte:30-36`

#### SCR-23 · Low · Restoring or resetting progress gives no sign that it is under way and leaves the app usable meanwhile

After "Restaurar" the dialog closes and nothing is shown until the server has finished: no busy text, nothing disabled. The player can press it again, or leave and start a session.  
**Fix:** Show the overlay ("Restaurando…") as soon as the action is confirmed and take it down on an error; the same for the reset.  
`src/routes/settings/+page.svelte:146-158, 160-170`

#### SCR-24 · Low · '✓ en el mazo' appears for a mined sentence although nothing was added

'+ Añadir al mazo' gives cards to the words of the sentence. The sentence itself is never shown in a session.  
**Fix:** Return the words added and say so ('2 palabras nuevas en tu mazo' or 'ya tenías todas sus palabras'), and word the button for words.  
`src/routes/sentences/+page.svelte:181-192`, `crates/tilde-app/src/lib.rs:1255-1308`

#### SCR-25 · Low · The story parser accepts wrong files in silence, and the story tests don't catch it either

These mistakes are accepted without a word. (1) A `>` line whose form isn't in its sentence is ignored; only the `-- words` list is checked.  
**Second check:** Case (3), a form listed under two words, is caught by the story tests whenever the form does not belong to the last word given, so the 'hay' under haber and ir example would fail the tests.  
**Fix:** Return an error for a second `+` or none, a `>` form that isn't in its sentence, an empty note, a form listed twice, and an unknown or repeated key.  
`crates/tilde-app/src/stories.rs:197-201, 204-211, 217-223 …`, `crates/tilde-app/src/tests/stories.rs:139-165` +1

#### SCR-26 · Low · While a story is read aloud, scrolling anywhere else is undone at the next sentence

follow() scrolls the spoken sentence to the middle of the screen each time a sentence starts and it is out of view.  
**Second check:** Only the timing varies: the jump comes when the next sentence starts, which took about 3.6 s in my run, not always within 700 ms.  
**Fix:** Follow only while the previous sentence was still in view, or stop following after the player's own scroll until the reading is started again.  
`src/routes/stories/StoryReader.svelte:92-100`

#### SCR-27 · Low · A story that is left before "Terminar" loses the answers, the place and all the reading time

Everything about a reading lives in component state, and it is only saved by story_finish.  
**Second check:** The lost reading time is partly documented: ARCHITECTURE.md says `events` has one row 'per story read to its end'.  
**Fix:** Keep answers and place in sessionStorage by story id, and either save the time when the page is left or ask before leaving a story with answers.  
`src/routes/stories/StoryReader.svelte:21-36, 167-178`, `src/routes/stories/StoryQuestions.svelte:20`

#### SCR-28 · Low · "Deshacer" for a word marked or added in a story is gone once its panel is closed

Which words may be undone is kept in WordPanel's own state, and the panel is destroyed when it is closed (✕, Escape, a second tap on the word, or picking an answer).  
**Fix:** Keep the `changed` list in StoryReader, so that it lasts as long as the reading does.  
`src/routes/stories/WordPanel.svelte:30-51, 110-140`, `src/routes/stories/StoryReader.svelte:276-287`

#### SCR-29 · Low · Keys on a story word swallow shortcuts, and a held Enter opens and closes the panel in turn

onWordKey looks only at e.key. With the focus on a word, Alt+← (the browser's Back), Ctrl/Cmd+← and Shift+← are cancelled and move to the previous word.  
**Second check:** The swallowed Alt+← (Back; Cmd+← on a Mac) is the real defect. The flicker with a held Enter is not peculiar to story words: every native button in the app, the EN button in the same text included, does the same in Chromium.  
**Fix:** Return early for e.repeat and for any modifier, as activates() does.  
`src/routes/stories/StoryReader.svelte:143-155`

#### SCR-30 · Low · On a phone held sideways the word panel covers the word it explains

The panel may take 55vh and sits above the nav bar, while a word keeps a 96 px scroll margin at the top for the sticky bar.  
**Fix:** Limit the panel's height on low windows (for example 55vh minus the bars) and reduce the top margin there, or lay the panel out beside the text.  
`src/routes/stories/StoryReader.svelte:189-192`, `src/routes/stories/WordPanel.svelte:57`

#### SCR-31 · Low · Story file errors often name no line, though the docs promise it

ARCHITECTURE.md says "The parser names the line of anything it doesn't understand."  
**Fix:** Keep the line number in Draft, in the questions and in the header map, and put it (and the question's text) in these messages.  
`docs/ARCHITECTURE.md:648-652`, `crates/tilde-app/src/stories.rs:240-262, 291`

#### SCR-32 · Low · Someone who only reads stories counts as never having practised

profile_get returns daysSinceLastSession = -1 whenever there are no sessions, even if the last practice event is a story.  
**Second check:** The defect, impact and fix are right, but the cited lines are wrong. The guard is crates/tilde-app/src/lib.rs:204, and the query it overrides is lib.rs:170-172.  
**Fix:** Return -1 only when there is no PRACTICE event at all; the query already gives -1 then.  
`crates/tilde-app/src/lib.rs:178-180, 213`

#### SCR-33 · Low · "está" typed exactly lists esta before estar, not only "ESTÁ" as documented

A headword that differs only by its accent is in tier 1, ahead of a word whose form is spelled exactly as typed (tier 2).  
**Second check:** The scope is wider than está. About 747 form/headword pairs behave this way, including very common forms: "tenido" opens on "teñido, dyed", "hacía" on "hacia, toward", "termino" on "término".  
**Fix:** Put a form that is spelled as typed before a headword that isn't, or correct the note in STATUS.  
`crates/tilde-app/src/content.rs:171-178`, `crates/tilde-app/src/tests.rs:2474-2490` +1 · *already noted in the docs*

#### SCR-34 · Low · Ajustes shows a value that isn't saved when the server can't be reached, under two error toasts at once

When settings_set fails, the catch block reads the settings again ("never show a value that isn't saved").  
**Fix:** Keep a copy of the settings from before the change and put it back in the catch, with no second request.  
`src/routes/settings/+page.svelte:70-74, 458-462`

#### SCR-35 · Low · After a failed import, Frases still announces the previous file as imported

`report` isn't cleared when another import starts, so if that one fails the green card "¡Importado: &lt;previous file>!" with its numbers stays on screen beside the error toast.  
**Fix:** report = null at the start of onFile.  
`src/routes/sentences/+page.svelte:48-66, 116-119`

#### SCR-36 · Low · An import that ends after the player has left Frases sets off confetti and a fanfare on another screen, and its report is lost

onFile goes on after the component is gone and calls confettiCenter and sfx.fanfare wherever the player is by then, a session included.  
**Fix:** Set a flag in onDestroy and skip the effects once left, as placement/+page.svelte does with `left`; keep the last report in a module so that it is there on return.  
`src/routes/sentences/+page.svelte:48-66`, `src/routes/explore/+page.svelte:143-154`

#### SCR-37 · Low · After a failed search Explorar shows the results of the previous word under the new one

doSearch has try/finally but no catch: when either call fails, `results` and `phrases` keep the old contents while the box has the new query.  
**Fix:** Clear the list or mark it as failed when the latest search fails, and let words and phrases fail apart.  
`src/routes/explore/+page.svelte:64-74`

#### SCR-38 · Low · The search and the open word in Explorar are lost on Back, on a refresh and on every change of screen

Query, results and open card live in component state only, and the address stays /explore. Looking something up, going to another screen and coming back starts from the empty search.  
**Fix:** Keep ?q= and ?word= in the address with replaceState and read them on load.  
`src/routes/explore/+page.svelte:15-18, 86-93`

#### SCR-39 · Low · On a phone, refreshing with a word's card open drops the card and leaves a Back press that does nothing

The card's history entry exists only through pushState with the same address.  
**Fix:** Put the word in the address (?word=) and use a normal navigation for it, so a reload restores the card.  
`src/routes/explore/+page.svelte:83-103`

#### SCR-40 · Low · A word found in Explorar can't be put in the deck to learn

The card of a word marked "nueva" offers only "Marcar como conocida" and "Reiniciar".  
**Fix:** Show "+ Añadir al mazo" for a word without a card, calling api.addWord, in place of "Reiniciar".  
`src/routes/explore/+page.svelte:364-375`, `src/lib/api.ts:191-194` +1

#### SCR-41 · Low · The import box looks like a drop zone, but a file dropped on it is opened by the browser instead

The card with a dashed border, a 📥 and "Importa un archivo" is how drop zones look. There is no dragover or drop handler, so the browser does what it does by default with the file.  
**Fix:** Handle dragover and drop on the section with the same code as onFile, or use a solid border.  
`src/routes/sentences/+page.svelte:95-114`

#### SCR-42 · Low · Explorar has no pretérito perfecto, the second tense the app opens and asks for

Gramática opens the pretérito perfecto second, and rounds ask for it whole ('han llamado').  
**Second check:** The table is missing as described, but 'cannot look the forms up' is too strong. A missed round shows the right answer, and Explorar has both parts: the participio tab of the verb and the present of haber.  
**Fix:** Build the perfecto rows from haber plus the participle, as the rounds do, and list them after presente.  
`crates/tilde-app/src/content.rs:554-575`, `src/routes/explore/+page.svelte:28-31`

#### SCR-43 · Low · Searching Explorar in English finds a word under one spelling only: 'neighbor' misses vecino and barrio, 'colorful' finds nothing

The search compares letters with the English gloss, and the glosses mix British and American spelling.  
**Second check:** The fix needs care: english_forms.tsv is only read by the pipeline, so its pairs must be built into the database or the app, and some pairs are also different words (cheque/check, tyre/tire, programme/program) and should not be folded blindly.  
**Fix:** Fold both spellings to one key, using the pairs already in english_forms.tsv.  
`crates/tilde-app/src/content.rs:104-200`, `crates/tilde-pipeline/curation/english_forms.tsv:400-471`

#### Info: harmless today

- **SCR-44** "100% hacia el siguiente nivel" can be shown on a level that isn't finished. *Fix:* Use Math.floor, as knownPercent in stories.ts does. `src/routes/+page.svelte:98-104`
- **SCR-45** Reading the same story again pays full XP every time, with no lower limit on time. *Fix:* Give less, or nothing, for a repeat on the same day or for a reading far shorter than the text allows, and shuffle the options. `crates/tilde-app/src/lib.rs:922-951`, `crates/tilde-app/src/stories.rs:135-138` +1
- **SCR-46** The dotted underline of new words in a story is explained nowhere. At 80% known words or more, words without a card get a dotted orange underline. The instruction above the text speaks only of tapping words and EN. *Fix:* When marks are shown, add a sentence such as "Las palabras con puntos son nuevas para ti." `src/routes/stories/StoryReader.svelte:38-41, 191`
- **SCR-47** In a story, 🔊 on a word says the dictionary form, never the word in the text. *Fix:* Offer the tapped form too when it differs from the lemma, for example a small 🔊 beside "«vuelve» viene de". `src/routes/stories/StoryReader.svelte:114-117`, `src/routes/stories/WordPanel.svelte:78-86`
- **SCR-48** Each call of lessons_list reads all 73,213 Tatoeba sentences of the word database. *Fix:* Work the map out once and keep it with the reading index (a OnceLock), or have the pipeline add an index. `crates/tilde-app/src/content.rs:378-388`, `crates/tilde-app/src/session/grammar.rs:30-33` +1
- **SCR-49** The nav says that the player is on Inicio during the placement quiz and on the 404 page. *Fix:* Let activeIdx be -1 and highlight nothing; hide the sliding bar then. `src/routes/+layout.svelte:69-74`
- **SCR-50** Cards that lead to another screen are buttons, not links. Home's sessions and proposals, the lessons and the stories navigate with onclick and goto(). *Fix:* Use &lt;a href> with the same classes and keep the onclick for the sound. `src/routes/+page.svelte:58-79, 141-189`, `src/routes/grammar/+page.svelte:41-60` +1
- **SCR-51** A Frases or Ajustes page from before a restore acts on another row that now has the same id. *Fix:* Send the sentence's text (or its created_at) with the id and refuse when it doesn't match. `crates/tilde-app/src/lib.rs:1244-1273, 576-581`, `src/routes/sentences/+page.svelte:73-84`
- **SCR-52** A word card can say 'conocida · fuerza 24%'. Strength is stability divided by 100 days, while a word is 'known' from 21 days. Every newly known word therefore reads 'conocida' with a strength of about 21 %. *Fix:* Scale the strength so that 'known' sits well up the range, or show the days it is expected to last. `src/routes/explore/+page.svelte:42-50`, `crates/tilde-app/src/lib.rs:1038`

## Speech and sound

#### AUD-01 · Medium · setup-tts.sh installs a Piper on macOS that cannot start, although the README lists macOS as supported

- **Where:** `scripts/setup-tts.sh:22-23, 54-73`, `README.md:92-94`, `crates/tilde-app/src/tts.rs:73-80`
- **Problem:** Both pinned macOS archives of Piper 2023.11.14-2 lack the three dylibs the binary links against, and the binary has no LC_RPATH. The 'aarch64' archive also contains the x86_64 binary. dyld must abort on every start. The script never tries the engine, prints 'Done', and Tilde's settings show 'Motor: piper' until two clips have failed.
- **Effect:** Mac users download about 80 MB and get espeak-ng if they happen to have it, otherwise no sound, listening or speaking rounds. Nothing tells them why.
- **Shown by:** Downloaded both archives; their sha256 match the pins. `find -name '*.dylib*'` finds only a .dSYM folder.
- **Second check:** Not run on a Mac, but the missing libraries leave no way for it to start. STATUS.md:271 does say that Windows and macOS were never tried, while the README and the script offer macOS without that caveat.
- **Fix:** Stop offering Piper on macOS (point to `brew install espeak-ng`), or pin an archive that also carries the libraries. End the script with a real synthesis test and fail loudly if it does not work.

#### AUD-02 · Medium · Every clip of a session is inlined as uncompressed WAV in session_start: 1.8 MB before the first card of a deep session

- **Where:** `crates/tilde-app/src/session/mod.rs:353-359`, `src/lib/api.ts:87-89`, `src/routes/play/PlaySession.svelte:233-239`
- **Problem:** Once words are cached (the normal case for reviews), session_start returns all audio as base64 of 16-bit PCM in one JSON body, and 'Preparando la mesa…' waits for all of it. The same word's clip is included once per round that uses it. tilde-server does not compress responses, and as a POST answer nothing is cached.
- **Effect:** About 3 s of blank waiting at 5 Mbit/s over mobile data or a VPN, a setup SERVER.md recommends, and that data is spent again every session.
- **Shown by:** Veteran profile with a warm cache: deep = 1,787,339 bytes, of which 1,776,608 are audio and only 1,159,928 unique; gzip would make it 701,459. review_only = 1.0 MB, standard = 0.9 MB.
- **Fix:** Send only the first one or two rounds' audio inline and let the page fetch the rest one round ahead with tts_speak. Failing that, enable gzip on /api and send each distinct clip once.

#### AUD-03 · Medium · The printed pronunciation is wrong for some common words and contradicts the voice

- **Where:** `content.db words.ipa: vídeo(273) vacaciones(1553) rol(3066) finanzas(3862) hormiga(3910) chófer(4461) vatio(4857) …`, `src/lib/components/rounds/NewWord.svelte:54-55`
- **Problem:** words.ipa is meant to be how a word is said in Spain, but some rows give another variant (vídeo /biˈdeo/, chófer /t͡ʃoˈfeɾ/ and pijama /piˈʝama/ are the American forms), a singular or cut-off form (vacaciones /bakaˈθjon/, finanzas /fiˈnanθa/, heces /ˈeθ/, tinieblas /tiˈnjebla/, cactus /ˈkaɡto/, vatio /ˈw̝at/), another word (doquier /doˈkjeɾa/) or plain noise (hormiga /hoˈɾmi.ɡa/).
- **Effect:** The card teaches a wrong stress or a wrong form and disagrees with the clip played at the same moment.
- **Shown by:** Found by the same comparison of all lemmas with the engine's phonemes. The voice says the Castilian form in these cases: bˈiðeo, tʃˈofeɾ, pixˈama, bakaθjˈones, finˈanθas, oɾmˈiɣa.
- **Second check:** The main cause is a pipeline bug, not bad source rows. lexicon.rs:1062-1072 takes the IPA from the entry the meaning came from, which may be the singular (vacación) or another spelling (video, chofer, watt, cacto, doquiera). This also gives carnet /kaɾˈne/ and elixir /eˈliɡsiɾ/. So the first fix is to prefer the headword's own entry.
- **Fix:** Correct these rows in curation, and have the pipeline reject an ipa that lacks the lemma's final -s or whose stress contradicts the written accent.

#### AUD-04 · Medium · About 170 loanwords are spoken by Spanish spelling rules, contradicting the pronunciation printed on the same card

- **Where:** `crates/tilde-app/src/tts.rs:158-194`, `crates/tilde-app/src/session/rounds.rs:140-157`, `src/lib/components/rounds/NewWord.svelte:54-55`, `src/routes/explore/+page.svelte:37` +1
- **Problem:** Lemmas go to the engine as plain text, and both Piper and espeak-ng read foreign words with Spanish letter rules and final stress. The card prints email /ˈimeil/ but the voice says 'emáil'. Others: online 'onlíne', ballet 'ballét', suite 'suíte', tour 'tóur', jeans 'jeáns', cookie 'coóquie', heavy 'eábi', full 'fuill', tsunami 'te-sunámi', psíquico 'pe-síquico', tablet 'tablét', ticket 'tikét', look 'loók'. In listening rounds this sound is the only cue.
- **Effect:** The learner hears and repeats a wrong pronunciation, and in 'Escucha y elige' has to recognise a sound no Spaniard makes.
- **Shown by:** I ran all 13,633 lemmas through the libespeak-ng that Piper ships (the same phonemes Piper uses) and compared them with words.ipa, after normalising allophones, glides and coda voicing.
- **Second check:** The numbers in brackets are ranks, not ids. The earliest clear cases are gay (2216) and online (3221); nothing in the first 2,000 words is affected. One native word is hit too: desagüe is spoken 'desagúe' (dˌesaɣˈue), as is any form in -güe.
- **Fix:** Keep a curated respelling table for the voice only (email→'ímeil', online→'onláin', ballet→'balé', psíquico→'síquico', tsunami→'sunami'), applied in Tts::speak before synthesis. Add a pipeline check that lists lemmas whose espeak phonemes differ from words.ipa.

#### AUD-05 · Medium · While the browser asks for the microphone, the speaking round is stuck: button disabled and 'Ahora no puedo hablar' hidden

- **Where:** `src/lib/components/rounds/Speak.svelte:267, 284-298`, `src/lib/recorder.ts:92-107`
- **Problem:** In state 'asking' the record button is disabled and everything else in the round is hidden (skip and 'Oírla antes' only show in 'idle'). getUserMedia has no time limit. If the prompt is ignored (in Firefox a click elsewhere only collapses the prompt and leaves the promise pending), or the device never opens, the round says 'Esperando al micrófono…' for good. The way out is not shown: open ✕ and choose 'Seguir jugando', which cancels.
- **Effect:** Someone who meets the permission prompt and does not want to speak finds the one relevant button gone, and may end the session to get out.
- **Shown by:** Playwright with a getUserMedia that never settles: after 8 s the round has only 'En inglés' and a disabled 'Grabar'.
- **Fix:** Keep 'Ahora no puedo hablar' (and a cancel on the main button) available in 'asking'. recorder.cancel() already handles a late answer correctly.

#### AUD-06 · Medium · The speech engine is an archived 2023 Piper build that crashes on the current version of Tilde's own voice

- **Where:** `scripts/setup-tts.sh:14-17`, `docs/ARCHITECTURE.md:666`, `README.md:183`
- **Problem:** setup-tts.sh installs rhasspy/piper 2023.11.14-2. That project has ended; development moved to OHF-Voice/piper1-gpl, which ships as a Python package under GPL-3.0-or-later (1.9.3, December 2026). The voice es_ES-davefx-medium was retrained upstream on 2026-11-09 and now 'Requires Piper 1.5 or higher', so the pinned engine can't use it. The bundle also freezes ONNX Runtime 1.14.1 and a November 2023 espeak-ng, which read text from imported subtitles. No document mentions any of this.
- **Effect:** Tilde's voice can get no fixes and can't move to the cleaner-licensed model without changing engines. Nobody planning work would know, because STATUS.md does not list it.
- **Shown by:** The old README starts 'Development has moved: https://github.com/OHF-Voice/piper1-gpl'. Downloaded the current voice from piper-voices main and ran it with the pinned engine: 'terminate called after throwing ...
- **Fix:** Record it in STATUS.md as an open item and choose a way out: piper1-gpl, another ONNX runner for the voice, or staying frozen on purpose. Keep copies of the engine and voice on a release of Tilde's own, as is done for the word data.

#### AUD-07 · Low · Without a speech engine the 🔊 buttons stay on screen and do nothing, and Ajustes says 'Motor: none · Voz: es'

profile.ttsAvailable and story.audioAvailable exist, but only Home ('Hablar') and the story reader use them.  
**Also:** With no speech engine the 🔊 buttons stay and do nothing, and Ajustes says "Motor: none · Voz: es"; Explorar shows speaker buttons that do nothing without a speech engine, although WordDetail.audioAvailable says so; Without a speech engine nothing tells the player: Ajustes shows 'Motor: none · Voz: es', and the 🔊 buttons do nothing; Without a speech engine, speaker buttons do nothing and the app never says that a voice can be installed; Example buttons of a lesson show 🔊 even when there is no voice, and then do nothing; When speech can't be made, the 🔊 buttons do nothing and say nothing  
**Fix:** Hide 🔊 when no engine is available, as StoryReader does, and in Ajustes say 'Sin voz' with one line on how to install one.  
`src/routes/explore/+page.svelte:219-229, 277-285`, `src/routes/sentences/+page.svelte:171-178` +7

#### AUD-08 · Low · Speech synthesis has no limit, no sharing and no cancelling: abandoned sessions keep running Piper and the first clip is made twice

Each session start spawns a thread that synthesises all its texts, also after the session is left or the page reloaded.  
**Also:** Every session leaves a background thread that synthesises all its clips, even after the session was left; Each session start launches its own speech thread; abandoned sessions keep synthesising in parallel; No sharing or limit of running syntheses: the first clip of a session is made twice, and every tap starts another process; The first clip of a session is synthesised twice at the same time  
**Fix:** One synthesis worker with a queue in Tts: on-demand texts first, a map of texts in progress that later callers wait on, and a cancel flag per session.  
`crates/tilde-app/src/lib.rs:237-245`, `crates/tilde-app/src/tts.rs:158-228`

#### AUD-09 · Low · 🔊 in Explorar, Frases and grammar lessons bypasses the clip player: late speech plays over other pages and out of order

api.speak() awaits tts_speak and then calls startClip() directly. It has no generation counter and nobody ever stops it, unlike clipPlayer.ts.  
**Fix:** Drop api.speak and call playRoundAudio(null, text) from these pages, and call stopAudio() in the layout's beforeNavigate.  
`src/lib/api.ts:202-205`, `src/routes/explore/+page.svelte:226, 281` +2

#### AUD-10 · Low · setup-tts.sh takes any executable at piper/piper for an installed engine: half-copied, old or without its config

The engine is skipped if piper/piper is executable. `mv` from the temp folder is a copy when /tmp is another file system, as on Debian 13, so a full disk or an interruption leaves a partial folder that the next run accepts.  
**Second check:** The header promises this only for 'a failed or tampered download'. What breaks it is the move into place after a good download.  
**Also:** A full disk or an interruption while setup-tts.sh moves Piper into place leaves a half-installed engine that no later run repairs; An installed Piper is never replaced or repaired: a new pin, a half-copied folder and a wrong voice config all count as "already present"; setup-tts.sh never replaces an installed Piper or a changed voice config, so moving the pins has no effect on existing installs  
**Fix:** Unpack inside $BASE and rename the folder in one step, write a marker file with the archive's sha256 last and compare it on each run, and check the config's checksum too.  
`scripts/setup-tts.sh:6-8, 54-63, 65-71`, `deploy/tilde-update:103`

#### AUD-11 · Low · Two failed or slow clips switch the whole process to the robotic voice until it is restarted

piper_failures only goes back to 0 on a Piper success, and once it reaches 2 Piper is never tried again, so the state is permanent.  
**Second check:** Skipping Piper 'for the rest of the run' is a documented decision (ARCHITECTURE.md:672). What goes beyond it is that causes outside Piper count as strikes, and that clips Piper already made are ignored afterwards.  
**Fix:** Make the strike expire (try Piper again after a few minutes), count only failures of Piper itself, and serve an existing Piper wav whatever the strike state.  
`crates/tilde-app/src/tts.rs:18-20, 114-118, 179-182 …`

#### AUD-12 · Low · The speech cache grows without limit on the disk that holds the progress

Clips are uncompressed 22 kHz wavs and are never deleted: only .tmp leftovers are swept. Clips of the engine no longer in use stay as well.  
**Second check:** The 8 GB is a theoretical ceiling, because only sentences the player can read, or taps on, are ever spoken.  
**Fix:** Cap the folder (say 500 MB, least recently used first) in the start-up sweep and mention it in SERVER.md.  
`crates/tilde-app/src/tts.rs:206-227`, `crates/tilde-app/src/backup.rs:514-518` +1

#### AUD-13 · Low · After speaking, your own recording is held back until Tilde's voice has arrived, for up to 30 s

read() awaits voiceReady before decoding the recording. If tts_speak is slow, the player sees 'Un momento…' with a disabled button and no skip until it answers or the 30 s call limit passes (the server allows Piper 10 s and then espeak-ng 10 s).  
**Fix:** Wait for the voice a second or two at most (Promise.race), then show and play the own recording alone and add Tilde's row when it arrives.  
`src/lib/components/rounds/Speak.svelte:63-81`, `src/lib/api.ts:45`

#### AUD-14 · Low · Dictation's only replay key, Ctrl+Space, is taken by macOS for switching keyboard layouts

On a Mac with two input sources, Ctrl+Space is by default 'Select the previous input source', and some Linux input methods (fcitx) use it as well.  
**Fix:** Accept a second shortcut (for example Ctrl+Enter, or Tab on an empty box) and show that one on macOS.  
`src/lib/components/rounds/ListenType.svelte:55-61`, `src/routes/sidecar/+page.svelte:146-152`

#### AUD-15 · Low · A truncated or empty clip counts as good and is cached for ever

The only check on a clip is is_silent_wav: starts with 'RIFF' and is under 2,249 bytes.  
**Second check:** A power cut is not needed for the 0-byte case: a completely full disk already produces it.  
**Fix:** Before renaming, check that the RIFF and data sizes match the file length, that it isn't all zeros, and sync_all() it.  
`crates/tilde-app/src/tts.rs:206-227, 230-243`, `docs/ARCHITECTURE.md:673-675`

#### AUD-16 · Low · Cache hits reset Piper's failure count, so a hung Piper costs 10 seconds for every new word

speak() sets piper_failures to 0 whenever cached_or_make returns audio, even when it was read from the cache and Piper never ran.  
**Second check:** speak() does reset the strike count on a cache hit, but the safeguard still works in sessions.  
**Fix:** Reset the count only when synth() itself ran and succeeded. Add a test that mixes cached and new texts.  
`crates/tilde-app/src/tts.rs:163-178, 206-227`, `docs/ARCHITECTURE.md:672`

#### AUD-17 · Low · A broken espeak-ng still counts as an available voice, so listening rounds without sound are dealt

available() asks only whether an espeak-ng file exists. Failures of espeak-ng are never counted, so with a broken one (missing data files, wrong architecture) the session still has 'Escucha y elige' and dictations.  
**Second check:** The 20 s wait applies only to about the first two clips. After two strikes Piper is skipped, and each new clip then waits 10 s for espeak-ng alone.  
**Fix:** Count espeak-ng failures as well and make available() false when both engines are out.  
`crates/tilde-app/src/tts.rs:139-141, 184-193`, `crates/tilde-app/src/session/rounds.rs:115-118, 141-143` +1

#### AUD-18 · Low · Speech failures leave no trace of their cause

The engines' stderr goes to /dev/null and run() returns only true or false. A missing library, a full disk, a timeout and a wrong architecture all end in 'piper failed 2 times in a row'.  
**Fix:** Capture the last line of stderr and the exit status or 'timed out', log it with each strike and for espeak-ng, and log at start-up which engine was found and what was missing.  
`crates/tilde-app/src/tts.rs:179-182, 247-255, 73-80`

#### AUD-19 · Low · 'Denied' message sends players of the installed app to an address bar that it does not have

Every NotAllowedError says 'Puedes cambiarlo junto a la dirección de la página'.  
**Fix:** Use a second wording when matchMedia('(display-mode: standalone)') matches ('en los ajustes del teléfono'), and when permissions.query still says 'prompt' say 'Toca otra vez y acepta'.  
`src/lib/components/rounds/Speak.svelte:41-44`, `src/lib/recorder.ts:64-68`

#### AUD-20 · Low · tts_speak accepts text of any length: 20 kB makes one Piper process use 8.5 GB of memory and leaves a 53 MB file in the cache

Nothing limits the text of tts_speak except the server's 256 MB body limit, which exists for restores.  
**Second check:** Nothing in the app sends such text, so it takes a hand-made request. With a password set, only the owner can send one.  
**Fix:** Refuse or cut text above about 500 characters in tts_speak, give /api/tts_speak a small body limit, and consider MemoryMax in tilde.service.  
`crates/tilde-app/src/lib.rs:1104-1106`, `crates/tilde-app/src/tts.rs:158-194` +1

#### AUD-21 · Low · A failed Piper download is not retried until master has a new commit

setup-tts.sh runs only when there is a new version to install. If the voice can't be downloaded at the first install, the following nights end at 'Tilde is on the newest version' before reaching it.  
**Fix:** Run setup-tts.sh before the 'nothing new' return when $ROOT/tts is incomplete, and restart Tilde if it installed something.  
`deploy/tilde-update:77-81, 103-104`

#### AUD-22 · Low · Modo secundario asks the server again for a clip that the round already carries

For a choice round with a Spanish prompt it calls playRoundAudio(null, r.prompt), although choice_round has put the same word's audio in r.audioBase64.  
**Fix:** Pass r.audioBase64 instead of null.  
`src/routes/sidecar/+page.svelte:85`

#### AUD-23 · Low · Speech for an answered round still plays during the next round when that one has no audio of its own

clipPlayer only invalidates speech on its way when something else plays or stop() is called. Moving to the next round does neither.  
**Fix:** When view.idx changes (or the phase becomes done), cancel speech that has not started yet, for example with a player.cancelPending() that bumps the generation without cutting a clip already playing.  
`src/routes/play/PlaySession.svelte:165-168`, `src/lib/clipPlayer.ts:64-75` +3

#### AUD-24 · Low · Nothing keeps the phone's screen on while a story is read aloud

Reading a story is hands-free and follows the text on screen, but no Screen Wake Lock is requested, and audio alone does not stop a phone from locking.  
**Fix:** Take navigator.wakeLock.request('screen') while `heard !== null` where it exists, and release it in hush().  
`src/routes/stories/StoryReader.svelte:102-107`, `src/lib/readAloud.ts:62-71`

#### AUD-25 · Low · Piper says the one-letter words 'y' and 'a' as 60-90 ms blips that start at full signal

The newline fix for one-letter words covers only espeak-ng. Piper turns a bare 'y' or 'a' into 60-90 ms of sound with no lead-in, then 200 ms of digital silence.  
**Second check:** The very short clips for 'y' (rank 7) and 'a' (rank 4) are real, and 'y' starts mid-wave.  
**Fix:** For very short texts, give Piper closing punctuation (and test which), and put 100-150 ms of silence before every clip.  
`crates/tilde-app/src/tts.rs:163-174`, `content.db words: a (rank 4), y (rank 7)`

#### AUD-26 · Low · If audio_cache disappears while Tilde runs, all speech stops until a restart

The folder is created only in discover(). If it is deleted later, for instance to free space, every synthesis fails to write its file.  
**Second check:** It takes deleting the folder itself: emptying it is harmless. Creating the folder again by hand brings speech back without a restart, but only through espeak-ng, since Piper stays struck off until Tilde restarts.  
**Fix:** Call create_dir_all before writing the temporary file, and don't count a file error as a failure of the engine.  
`crates/tilde-app/src/tts.rs:59-61, 212-225`

#### AUD-27 · Low · The cache key leaves out model version, engine version and speed, so a new voice never replaces old clips

The key is sha1(engine + voice name + text). Changing VOICES_REV, --length-scale, the espeak-ng speed, or how text is prepared for the voice leaves every clip made before untouched.  
**Fix:** Add a constant such as VOICE_REV to the hash (with separators between the parts) and raise it whenever the sound changes.  
`crates/tilde-app/src/tts.rs:196-202, 172`, `scripts/setup-tts.sh:14`

#### AUD-28 · Low · Some amounts, units, times and abbreviations in example sentences are read out wrongly

The text goes to the engine as written. '$300 dólares' is read 'dólar trescientos dólares', '350g' 'trescientos cincuenta ge', '10 cm' 'diez ce eme', 'a las 6:00' 'a las seis cero cero', '10ºC' 'décimo ce', 'EE.UU.'  
**Second check:** Three points are wrong. (1) 'UE' is not read 'we' in any of the three sentences that contain it (39374, 58683, 72600): the phonemes are 'ˌuˈe', the letters u-e, which is acceptable.  
**Fix:** Rewrite these few sentences in the pipeline ('300 dólares', '10 centímetros', 'EE. UU.', '20.000') or add them to bad_sentences.txt.  
`content.db sentences: '$' before a number (11, e.g. 'Tom apostó $300 dólares en la carrera.'), number + g/cm/km (8) …`, `crates/tilde-app/src/tts.rs:158-194`

#### AUD-29 · Low · Every clip starts a new Piper that loads the 60 MB model again, which is most of the waiting time

One process per text means the model is loaded for each word. Piper can stay running and take one line per clip on stdin (--json-input with an output file per line).  
**Second check:** Loading is most of the time only for single words and short phrases, which are nearly all of what a session queues.  
**Fix:** Keep one Piper process alive per Tilde while a queue is being worked through, and close it after a minute without work.  
`crates/tilde-app/src/tts.rs:163-174`

#### AUD-30 · Low · When speech fails, every 🔊 does nothing and says nothing, and a listening round cannot be answered

tts_speak returns null when no engine could make the clip (Piper killed after 10 s with no espeak-ng, broken voice file, full disk). clipPlayer, api.speak and readAloud all treat null as 'nothing to do'.  
**Second check:** A listening round can be answered, but only by guessing, and the guess is graded; a miss can be taken back with 'No ha sido culpa mía'.  
**Fix:** Have play() report null (one callback or toast such as 'La voz no funciona ahora mismo'), and in Listen/ListenType show the text or let the round be skipped when there is no audio.  
`src/lib/clipPlayer.ts:72-74`, `src/lib/api.ts:202-205` +2

#### AUD-31 · Low · Error when the browser cannot play a clip is raw English, repeats every round, and the GStreamer package it needs is not documented

startClip rethrows anything but AbortError and NotAllowedError, so it reaches the global toast as the browser's own text: 'Failed to load because no supported source was found.'  
**Second check:** The raw English toast on every round that speaks is real. On Debian and Ubuntu, though, WebKitGTK already depends on gstreamer1.0-plugins-good, so the package can only be missing on distributions that make it optional; the README note should be for those.  
**Fix:** Turn this case into one Spanish message shown once per run ('Este equipo no puede reproducir la voz …'), and add gstreamer1.0-plugins-good to the README's Linux prerequisites.  
`src/lib/speaker.ts:29-37`, `src/routes/+layout.svelte:23-28` +1

#### AUD-32 · Low · Holding Space on a listening round restarts the clip on every key repeat, with one tts_speak request each

The replay shortcuts do not check e.repeat (keys.ts activates() and the sidecar's Enter do). With audio in the round, a held key stutters the first milliseconds of the clip.  
**Fix:** Ignore e.repeat in the three handlers, and remember the last few text-to-wav promises in clipPlayer, as readAloud's `made` map does.  
`src/lib/components/rounds/Listen.svelte:37-44`, `src/lib/components/rounds/ListenType.svelte:55-61` +2

#### AUD-33 · Low · Reading a story aloud stays 'on' after the system pauses the clip

startClip only learns the end of a clip from 'ended' or a rejected play().  
**Fix:** Listen for 'pause' (when not ended and not paused by stop()) and 'error' on the element, and call over(false).  
`src/lib/speaker.ts:20-47`, `src/lib/readAloud.ts:62-72` +1

#### AUD-34 · Low · A session that cannot record at all is told 'La grabación no ha salido bien. Prueba otra vez.' for ever

Two ways in. (a) session_start for kind 'speaking' ignores canRecord, so /play?kind=speaking opened by address or bookmark over plain HTTP deals eight speaking rounds, and openMic fails with a TypeError.  
**Fix:** Return no rounds for Speaking when can_record is not true, let canRecord require a type that MediaRecorder.isTypeSupported accepts, and add a 'this browser can't record' problem for TypeError and NotSupportedError.  
`src/lib/mic.ts:11-15`, `src/lib/recorder.ts:64-79` +1

#### AUD-35 · Low · A knock at the end of a recording, such as the tap that stops it, leaves the voice far quieter than Tilde's and the silence uncut

trimmed() counts any 20 ms frame above 6 % of the loudest one as speech, and asLoudAs() limits the gain by the single highest sample.  
**Fix:** Drop the last 100-150 ms before measuring, or ignore bursts shorter than about 40 ms that stand apart from speech, and take the ceiling from a high percentile of the samples with soft clipping above it.  
`src/lib/voice.ts:49-59, 71-76`

#### AUD-36 · Low · Fixed 1.2 s reveal is shorter than some of the set phrases it is meant to let play

SPOKEN_ANSWER_REVEAL_MS is described as 'Time to hear the word or phrase', but it is a constant that starts at the answer and not at the sound.  
**Fix:** Let the clip player say when a clip is over, and advance at the later of 1.2 s and its end, with a cap of about 3 s.  
`src/lib/sessionFlow.ts:68-78`, `src/lib/components/rounds/Choice.svelte:48`

#### AUD-37 · Low · setup-tts.sh picks the engine by the kernel, so a 32-bit system on a 64-bit kernel gets a Piper that cannot start

The script chooses the download from `uname -m`, which describes the kernel.  
**Fix:** Check the userland, for example with `getconf LONG_BIT`, and use the armv7l package when it says 32.  
`scripts/setup-tts.sh:17-29, 71`

#### Info: harmless today

- **AUD-38** Sessions kept in memory hold every round's audio for up to six hours after they are abandoned. *Fix:* Remove audio_base64 from the copy kept in Session. `crates/tilde-app/src/lib.rs:248-272`, `crates/tilde-app/src/session/mod.rs:131-137`
- **AUD-39** The 10-second timeout doesn't cover handing the text over: a hung engine with more than 64 kB of text blocks for good. *Fix:* Limit the text length, or write stdin from a second thread and start the clock before writing. `crates/tilde-app/src/tts.rs:256-261`, `docs/ARCHITECTURE.md:671`
- **AUD-40** Combo pitch in sfx.correct and the exported sfxEnabled() are not used by the app. *Fix:* Pass the running combo from the flow, or rename the parameter to what Match uses it for. Drop sfxEnabled or mark it as for tests. `src/lib/sfx.ts:26-28, 102-109`
- **AUD-41** Clips differ by up to 12 dB in loudness, because Piper scales each one to its own peak. *Fix:* Scale clips to a common RMS with a peak limit before caching them. voice.ts already does something similar for the player's recordings. `crates/tilde-app/src/tts.rs:163-174`
- **AUD-42** The player's recording stays loaded in the shared audio element after the round. *Fix:* In Speak's onDestroy (or in player.stop) set src to '' or to a silent clip on the same element. It stays unlocked on an iPhone. `src/lib/speaker.ts:20-47`, `src/lib/components/rounds/Speak.svelte:173-176` +1
- **AUD-43** The sound-effects AudioContext is never suspended after the first click. *Fix:* Call ctx.suspend() a few seconds after the last scheduled tone. audioCtx() already resumes on the next one. `src/lib/sfx.ts:6-21`
- **AUD-44** Windows gets no way to install the voice, though Piper's Windows build works with Tilde, and the advice printed instead does not help. *Fix:* Add a Windows branch or a short PowerShell script that unpacks the pinned Windows archive, add %ProgramFiles%\eSpeak NG to which_espeak(), and correct the message. `scripts/setup-tts.sh:23-27`, `crates/tilde-app/src/tts.rs:63-73, 275-284` · *already noted in the docs*

## Accessibility

#### A11Y-01 · Medium · The word on a new-word card, a review card and a "¿Qué significa…?" question is spoken once and cannot be heard again

- **Where:** `src/lib/components/rounds/NewWord.svelte:25, 65-81`, `src/lib/components/rounds/NewPhrase.svelte:22`, `src/lib/components/rounds/TrickyWord.svelte:30, 96-120`, `src/lib/components/rounds/ReviewCard.svelte:53-55, 72` +2
- **Problem:** These rounds play the word on mount and offer no button for it. The only 🔊 on a new-word card is for the example sentence. The review card even writes "🔊 Escucha", but touching it turns the card. TrickyWord has a button for the word only in its two-word variant. STATUS.md says that Space and Ctrl+Space replay the clip on new-word and review cards; there Space answers the card or turns it.
- **Effect:** Whoever missed it, because of poor hearing, a noisy room, a screen reader talking at the same moment or a phone that blocks autoplay, cannot hear a new word again when it is taught.
- **Shown by:** Read each component: one playRoundAudio call for the word, in onMount, and no other caller; the key handlers of NewWord and ReviewCard treat Space as "¡Lo tengo!" and as turning.
- **Second check:** The defect is real and touches every player on every new word, so I rate it medium. The fix needs changing: it is five components (NewWord, NewPhrase, TrickyWord with one word, ReviewCard, Choice with a Spanish prompt), not four. On ReviewCard the whole card is a &lt;button>, so the 🔊 cannot go inside it and has to sit beside or below the card.
- **Fix:** Add a 🔊 button beside the word in these four rounds (as in TrickyWord's two-word card) and correct STATUS.md.

#### A11Y-02 · Medium · English glosses, options, examples and translations have no lang="en" in a page marked Spanish

- **Where:** `src/lib/components/rounds/Choice.svelte:81`, `src/lib/components/rounds/Match.svelte:117-133`, `src/lib/components/rounds/Cloze.svelte:44`, `src/lib/components/rounds/Build.svelte:83` +11
- **Problem:** `<html lang="es">` covers everything. The texts behind the EN button are tagged lang="en", but the English that is always on screen is not: answer options, meanings on cards, example translations, Match's right column, the hints under Cloze and Build, Explorar's glosses, placement options.
- **Effect:** A screen reader reads "to take, to carry; to wear" with a Spanish voice and Spanish spelling rules, which an English speaker can hardly understand.
- **Shown by:** misc4.js read every [lang] inside the round for 11 round types: none in 10 of them (new_word, choice, cloze, build, match, review_card, article, write, new_phrase, tricky_word).
- **Second check:** One more place: the aria-label={round.en} at ReviewCard.svelte:67. The fix must follow the data, as it says: in 'Español primero' many of these same slots hold Spanish definitions.
- **Same root, also seen as:** English text in Explorar, the placement quiz and the credits isn't marked as English; English text in the rounds isn't marked lang="en", so it is read out with a Spanish voice; English texts in the buttons of Gramática are not marked as English
- **Fix:** Wrap these in a small component or helper that sets lang from the data (`promptLang`, `definitionLang`, and whether glossText fell back to English).

#### A11Y-03 · Medium · Every page has the title "Tilde · Aprende español", so tabs and history look alike and SvelteKit's route announcer stays silent

- **Where:** `src/app.html:11`, `src/routes/+layout.svelte:19-22`
- **Problem:** No route has a `<svelte:head><title>`. After each navigation SvelteKit resets focus to &lt;body> and writes document.title into its live region. As the text never changes, the region does not change after the first navigation and nothing is spoken.
- **Effect:** Screen reader users are not told that the page changed or where they are. In the browser version bookmarks, tabs and history entries cannot be told apart.
- **Shown by:** route.js navigated by keyboard through Explorar, Gramática, Historias, Frases, Estadísticas and Ajustes and watched #svelte-announcer.
- **Second check:** 'Or where they are' is a little strong: the active nav link has aria-current=page, so a user who looks for it can find out. On the fix: every route needs a title, since a route without one keeps the previous route's.
- **Fix:** Add a title per route, e.g. `<svelte:head><title>Explorar · Tilde</title></svelte:head>`, with the story's or lesson's name where there is one. The announcer then works by itself.

#### A11Y-04 · Medium · The statistics charts give no numbers, neither on screen nor to a screen reader

- **Where:** `src/routes/stats/+page.svelte:70-92, 95-106, 109-130`
- **Problem:** Minutes per week, XP per week and accumulated words are SVGs with role="img" and a label that repeats the heading ("Minutos de juego por semana"). They have no value axis, no value on bars or points, no title or tooltip, and no table. Only the week or date labels are written.
- **Effect:** A blind player learns nothing from three of the page's four cards, and a sighted one cannot tell how many minutes or words a bar stands for. Fails WCAG 1.1.1 (A).
- **Shown by:** Read the page and its accessibility tree: each chart is one image node with that generic name. A search of the page finds no value printed for these three series, unlike "Precisión total" and the game mix, which do print percentages.
- **Second check:** True as written. For context, the current totals (minutes, XP, words known) are printed on Inicio, so what is missing is the weekly values and the trend, not every number.
- **Fix:** Print the value over each bar and over the latest point, and put the series into the aria-label or a visually hidden table ("esta semana 34 min, la anterior 20…").

#### A11Y-05 · Medium · With the keyboard, the panel of a looked-up word is 59 Tab presses away from the word

- **Where:** `src/routes/stories/StoryReader.svelte:143-155, 276-287`, `src/routes/stories/WordPanel.svelte:54-60`
- **Problem:** Enter on a word opens the panel, but the focus stays on the word. The panel is last in the document, after every sentence's EN button (46 of them) and all the question buttons. Nothing links the two: no aria-expanded or aria-controls, and no focus move. The aria-live region is inserted together with its content, which screen readers often don't announce. Closing the panel with ✕ drops the focus to BODY instead of returning it to the word.
- **Effect:** Hearing a word, adding it to one's words and "Ya me la sé" are practically out of reach for keyboard and screen-reader users, although the arrow-key handling shows that keyboard use was intended.
- **Shown by:** Playwright: focused "solo", ArrowRight to "en", Enter opened the panel. It took 59 Tab presses until document.activeElement was inside section[aria-label="Qué significa"].
- **Second check:** True as written, with two details. The 59 is for a word in the first sentence; later words need fewer. Of the two fixes, only moving the focus is safe. Rendering the panel right after the sentence would break it: the article is a `.card`, whose backdrop-filter (app.css:122) makes it the containing block of the fixed panel, so the panel would no longer sit at the foot of the screen.
- **Same root, also seen as:** In a story, a looked-up word's meaning opens at the end of the page: up to 59 Tabs from the word, and closing it loses the place in the text
- **Fix:** Move the focus to the panel when it is opened by a key, or render the panel right after the sentence. Give the focus back to the word on close, and set aria-expanded/aria-controls on the word.

#### A11Y-06 · Medium · White text on coral has 2.2 to 2.7:1 contrast in error messages and on the delete and exit buttons

- **Where:** `src/routes/+layout.svelte:287-302`, `src/routes/settings/+page.svelte:448, 459, 494 …`, `src/routes/play/PlaySession.svelte:400`
- **Problem:** `bg-coral-500` (#fb7185) with `text-white` is used for the app's error toast, the errors in Ajustes, "Reiniciar progreso", "Sí, confirmo", "Borrar todo" and the exit dialog's "Salir". The toast's message is white/90 at 16 px regular.
- **Effect:** The texts that say something failed, or that a button deletes everything, are the hardest in the app to read. Fails WCAG 1.4.3 (AA).
- **Shown by:** axe color-contrast and pixel measurement: button text 2.69:1, error message 2.45:1, "Recargar" on the toast 2.23:1. Needed: 4.5:1 for these sizes.
- **Fix:** Use `text-night-900` on coral, as the lime buttons already do, or a darker red such as rose-700 with white.

#### A11Y-07 · Medium · Listening rounds cannot be turned off or skipped, so a deaf player has to guess and is graded for it

- **Where:** `src/lib/components/rounds/Listen.svelte:52-86`, `src/lib/components/rounds/ListenType.svelte:66-116`, `src/routes/settings/+page.svelte:230-282`, `crates/tilde-app/src/session/ladder.rs:61-63` +2
- **Problem:** "Escucha y elige" and "Escucha y escribe" show nothing but a sound button. Ajustes has no switch for them: "Sonidos" is only the effects, although "Hablar en las sesiones" exists for speaking. The rounds have nothing like Speak's "Ahora no puedo hablar". The only way to avoid them is a Tilde without any speech engine. Each one has to be guessed, then taken back by hand with "No ha sido culpa mía" / "No se oía bien".
- **Effect:** Deaf and hard-of-hearing players, and anyone who cannot play sound just then, meet unanswerable questions in nearly every session, and these lower the strength of words they know.
- **Shown by:** 36 generated veteran sessions: audio-only rounds are 9 % of a quick session's rounds, 6 % of a normal one's and 5 % of a deep one's, and appear in 10, 11 and 12 of 12 sessions.
- **Second check:** Two refinements. (1) "The only way to avoid them is a Tilde without any speech engine" is not quite right: "Solo repaso" (gen_reviews) deals only review cards, so it has no audio-only round. Every kind of session that teaches new words does have them.
- **Fix:** Add a setting "Preguntas de escuchar" next to the speaking one, passed to session_start as canRecord is, and an "Ahora no puedo oír" button that uses the existing flow.skip().

#### A11Y-08 · Medium · After a miss a screen reader is told "Sin prisa. Sigue cuando quieras" but never that the answer was wrong or what the right one is

- **Where:** `src/lib/components/Held.svelte:33-39, 52-56, 75-87`, `src/lib/components/rounds/Write.svelte:96-100`, `src/lib/components/rounds/ListenType.svelte:101-105`, `src/lib/components/rounds/Conjugation.svelte:88-97` +5
- **Problem:** When a round is missed, focus is moved by script to the Held panel, which only holds "Sin prisa…", "Seguir" and "No ha sido culpa mía". The line with the right answer ("Era: …", "Casi — era: …", "Has oído: …", "Ojo con: …") is a plain paragraph above that panel, outside any live region. In Choice and Cloze there is no such line at all. A wrong pair in Match is only 450 ms of red and a buzz. A right answer is only announced by the pill, a role=status element created together with its text at the moment the next round replaces the old one, which screen readers do not reliably speak.
- **Effect:** A blind player cannot tell right from wrong or learn the correct answer without searching the page after every question. The sfx, if switched on, are the only hint.
- **Shown by:** Playwright log of focus and live-region changes, plus Chromium's accessibility tree, for a miss in 10 round types (choice, cloze, listen, article, write, conjugation, build, match, listen_type, review card).
- **Second check:** The core is right, but 'never ... what the right one is' and 'the sfx are the only hint' are too strong. (1) Choice that asks for the Spanish word, Write and Article say the right word aloud when the answer is given, right or wrong, whatever the sfx setting (Choice.svelte pick(), Write.svelte:46, Article.svelte:34; I saw the clip start after a miss).
- **Same root, also seen as:** After an answer, right and wrong are told apart only by colour; a screen reader hears neither the result nor the right answer; In Choice, Cloze, the sidecar and the placement quiz, right and wrong are shown by red against green alone
- **Fix:** Keep one permanent polite live region in PlaySession (and the sidecar) and write the outcome into it: "Correcto" or "No. Era: X". Or give Held a first line with the outcome and the right answer, so that it is part of what gets focus.

#### A11Y-09 · Medium · The review card is named "Revelar significado", so its Spanish word is hidden from screen readers; once turned only the English is left

- **Where:** `src/lib/components/rounds/ReviewCard.svelte:63-91`
- **Problem:** The whole card is one button with `aria-label={flipped ? round.en : "Revelar significado"}`. The label replaces the content, so the word to recall is not exposed before the turn. Afterwards the button is disabled and called only by its gloss: the Spanish word, article, gender note and example sentence are all lost. Turning also disables the focused button, so focus drops to &lt;body> and neither the meaning nor the grade buttons are announced.
- **Effect:** "Solo repaso" consists only of these cards. A blind player depends on one automatic playback, which cannot be repeated, to know which word is asked, and never gets its spelling or example.
- **Shown by:** Accessibility tree of a review card: before, button "Revelar significado"; after pressing Space, button "well; properly; willingly" [disabled], active element BODY. axe reports label-content-name-mismatch (WCAG 2.5.3) on this button in both states.
- **Second check:** Precision only: in Chromium the text nodes (the word, the example) are still in the raw accessibility tree under the button. It is the button's name, which is what gets announced, that leaves them out.
- **Fix:** Drop the aria-label. Show the card as normal content (word in a heading, meaning and example in a region that is focused on turning) with a separate "Ver significado" button.

#### A11Y-10 · Medium · A new round, the end of the session and a new placement question appear without any announcement, with focus on &lt;body>

- **Where:** `src/routes/play/PlaySession.svelte:163-168, 336-383, 406-427`, `src/lib/sessionFlow.ts:401-417`, `src/routes/placement/+page.svelte:90-97, 169-174`
- **Problem:** `{#key view.idx}` throws away the answered round, and 600 to 1200 ms after a right answer another question is there. Nothing focuses its heading (only the typing rounds focus their input) and nothing says it in a live region. "Preparando la mesa…", "¡Sesión completada!" and the placement's next word come up silently in the same way. StorySummary shows the authors know the pattern: it focuses its heading on mount.
- **Effect:** A screen reader user answers, hears nothing, and has to explore the page to find out that the question changed. This happens on every round.
- **Shown by:** kb.js, a session of 6 rounds: document.activeElement was BODY at the start of every round and on the summary screen, and the only live-region text was the praise pill and a badge toast.
- **Second check:** Small precision: several rounds (listen, listen_type, new cards, review card, Spanish-to-English choice) play their audio when they appear, so there is sometimes an indirect cue. The question itself is still never announced.
- **Fix:** Give each round's h1 tabindex=-1 and focus it (or `.round-box`, labelled by the h1) when `view.idx` changes and the round has no input of its own. Do the same for the summary's h1 and the placement question.

#### A11Y-11 · Medium · Which setting, verb tense or Match tile is selected is shown by colour only and not exposed to assistive technology

- **Where:** `src/routes/settings/+page.svelte:188-207, 216-225`, `src/routes/explore/+page.svelte:341-351`, `src/lib/components/rounds/Match.svelte:88-103`
- **Problem:** "English primero / Español primero", "Rápida / Normal / Profunda", the tense buttons over Explorar's conjugation table and the picked Spanish tile in Match are plain buttons whose only sign of being on is a purple background. They have no aria-pressed, aria-checked or tab role. The two switches in the same settings page do have a state, and so do the EN buttons.
- **Effect:** A screen reader user cannot find out the current definition language or session length, which tense the table shows, or whether a tile was picked.
- **Shown by:** Accessibility tree of Ajustes: the five option buttons have no pressed or checked property, while both switches report checked=true.
- **Second check:** The contrast between a selected and an unselected settings button measures about 2.0:1 (rgb 124,58,237 against 57,51,92), not 1.85:1; still below 3:1. The label also goes from 60% to full white, which is again only colour. The fix is fine.
- **Fix:** Use radio groups (or aria-pressed) in Ajustes, aria-pressed on the Match tiles, and aria-pressed or tabs for the tenses. Add a visible mark such as ✓.

#### A11Y-12 · Low · Faded small text is under 4.5:1 across the app, down to 2.5:1

White at 30 to 50 % on the violet background, and coral on tinted coral, fall short for text that carries information: the way out of the sidecar, names of locked badges …  
**Second check:** The proposed white/60 floor does not cover everything listed. NIVEL is already white at 90 % on the violet-fuchsia gradient, so it needs a darker background or larger text.  
**Also:** Low-contrast text in the rounds, including the instruction 'Toca para revelar' and the IPA; Two small texts on the grammar pages fall short of the contrast minimum; The review card's grade buttons and the second line of the gradient buttons fail contrast  
**Fix:** Make white/60 the floor for text on cards (all /55 and /60 text measured passes), use white/60 in the sidecar, and drop the 50 % opacity on locked badges.  
`src/routes/+page.svelte:90, 153, 229-233`, `src/routes/sidecar/+page.svelte:201-203, 252, 262-276` +11

#### A11Y-13 · Low · Enter and Space are taken from the focused button: ✕ and the nav cannot be used from an unturned review card, nor with Space in Listen and the sidecar

These window key handlers call preventDefault without looking at what has the focus.  
**Second check:** The behaviour is as described, but the harm is one wasted key press that reveals the card: focus stays on ✕ or the link, and the same key works the second time.  
**Also:** On an unflipped review card, Enter or Space on any focused control flips the card instead of using the control; Modo secundario's key handler takes Enter and Space away from the button that has the focus; Listen: Space can't activate any focused control, it always replays the audio  
**Fix:** Start ReviewCard's handler with `if (!activates(e)) return;` and let Listen and the sidecar ignore Space when `e.target.closest("button, a")`.  
`src/lib/components/rounds/ReviewCard.svelte:36-42`, `src/lib/components/rounds/Listen.svelte:37-44` +1

#### A11Y-14 · Low · What a badge is for, and what the chips on Inicio count, is only in title tooltips

The badge strip shows names only ("Imparable", "Veta Rica"). How to earn one, and that it is locked, is in the `title` of a &lt;div> that cannot take focus.  
**Fix:** Show the description under the name (or on tap, with a real button), and add visually hidden "bloqueada" / "conseguida".  
`src/routes/+page.svelte:107-109, 226-235`

#### A11Y-15 · Low · The story page scrolls smoothly even when reduced motion is asked for

Three scrollIntoView calls pass behavior: "smooth" outright. The reduced-motion rule in app.css doesn't reach a behaviour given in JavaScript.  
**Fix:** Use prefersReducedMotion.current ? "auto" : "smooth" in all three, as Explorar does.  
`src/routes/stories/StoryReader.svelte:99, 133, 140`

#### A11Y-16 · Low · Focus falls to &lt;body> after many ordinary actions because the pressed button is disabled or removed

Examples: "Grabar", which is disabled while the browser opens the microphone, so it loses the focus although the comment above it says it is one button "so that it keeps the focus from start …  
**Fix:** Use aria-disabled plus an ignored click instead of `disabled` for the button in use, and focus the element that replaces a removed one (the opened word in Explorar's list, the reasons group in Held).  
`src/lib/components/rounds/Speak.svelte:259-271`, `src/lib/components/Held.svelte:93-104` +4

#### A11Y-17 · Low · A story's text is 214 separate "buttons" for a screen reader, with 46 buttons all named "En inglés" between them

Each word is a span with role=button inside the paragraph, so continuous reading breaks up into "vive, botón, solo, botón…". The EN buttons do not say which sentence they belong to.  
**Second check:** The counts and names are right. "Close to impossible" is not proven, as no screen reader was run: the words are read in order with "botón" after each.  
**Fix:** Offer the plain sentence to assistive technology (visually hidden text, with the words' spans hidden until a "palabra por palabra" mode is on), and name the buttons with their sentence or "frase 3".  
`src/routes/stories/StoryReader.svelte:185-195, 240-250`, `src/lib/components/EnglishButton.svelte:24` +1

#### A11Y-18 · Low · Progress through a session has no text or value: 40 unlabelled dots and an aria-label on elements that may not have one

"Progreso de la sesión" is an aria-label on a &lt;div> without a role, which ARIA forbids (many screen readers ignore it), and even if read it does not say how far along the session is.  
**Fix:** Use role="progressbar" with aria-valuenow, aria-valuemax and aria-valuetext "Pregunta 3 de 12" (or role="img" with that label), and role="group" or a list for Build's box and the results.  
`src/routes/play/PlaySession.svelte:314-321`, `src/routes/placement/+page.svelte:156-167` +3

#### A11Y-19 · Low · Lists of identical buttons don't say what each one acts on, and Modo secundario has no landmark or heading

Every backup has "Descargar" and "Restaurar", every unfair question "Copiar" and "Quitar", and every mined sentence "Escuchar frase" and "+ Añadir al mazo", with no name that tells them apart (Explorar does it well: "Escuchar «una vez»"). /sidecar is drawn outside &lt;main> and has no heading.  
**Fix:** Give them labels such as `Restaurar la copia del ${when(b)}`, wrap the sidecar in &lt;main> with an sr-only h1, and move the focus to the next row after a removal.  
`src/routes/settings/+page.svelte:365-378, 415-420`, `src/routes/sentences/+page.svelte:172-192` +2

#### A11Y-20 · Low · With Windows high contrast (forced colours) switches, selected options, progress and right or wrong all disappear

State is drawn with background and border colours only, which forced colours replace, and there is no `forced-colors` rule or system colour anywhere.  
**Second check:** The part about inputs is misleading. They have no outline, but in Chromium their border turns to the system highlight colour on focus, so the focus stays visible and `outline-hidden` is only an extra.  
**Fix:** Add an `@media (forced-colors: active)` block: borders on switch, thumb and buttons, `Highlight` for selected and right …  
`src/routes/settings/+page.svelte:236-249, 267-280, 188-225`, `src/lib/components/rounds/Choice.svelte:68-84` +6

#### A11Y-21 · Low · In the story reader the sticky bar and the word panel cover the control that has the focus

Words have a scroll margin for the bar on top (`scroll-mt-24`) and for the panel below, but the EN buttons do not, and the page sets only scroll-padding-bottom for the phone's nav.  
**Fix:** Set `scroll-padding-top` (about 5rem) while a story is open and add the panel's height to `scroll-padding-bottom`, or give the EN buttons the same scroll margins as the words.  
`src/routes/stories/StoryReader.svelte:200-219, 245-248`, `src/app.css:63-90`

#### A11Y-22 · Low · Results of searching, importing, saving and marking are not announced

Explorar changes its list (or says "Nada por aquí") as one types, Frases shows the import report, a sentence becomes "✓ en el mazo", a tense becomes "Abierto", a word "conocida", and restore or reset covers the page with "Progreso restaurado ✓": all without a live region.  
**Second check:** The gap is real and fails WCAG 4.1.3, but "no confirmation that anything happened" is too strong.  
**Fix:** Put one permanent polite live region in the layout, with a helper `say(text)`, and use it for these messages ("12 palabras", "Importado: 34 frases nuevas", "Guardado").  
`src/routes/explore/+page.svelte:208-258`, `src/routes/sentences/+page.svelte:116-156, 183-184` +3

#### A11Y-23 · Low · Single-key shortcuts (1–4, 1–0 and q–p, Space) are active on the whole page and cannot be turned off

Digits and letters answer a question or move a tile wherever the focus is, at once and without confirmation. There is no setting to switch them off or change them.  
**Second check:** True for digits and letters: they work page-wide with no way to switch them off or remap them, which fails WCAG 2.1.4. Three points need correcting.  
**Fix:** Add a setting "Teclas rápidas" that switches the window shortcuts off (Tab, Enter and Space on buttons keep working).  
`src/lib/keys.ts:20-24, 48-65`, `src/lib/components/rounds/Build.svelte:57-79` +3

#### A11Y-24 · Low · Right answers move on after 0.6 to 1.2 s, and the placement quiz gives a wrong answer 0.75 s, with no way to have more time

In a session only a miss waits. In the placement quiz a miss does not wait either: the correct option is green for 750 ms and then gone.  
**Fix:** Add a setting "Esperar siempre a «Seguir»" that holds every answered round, let placement misses wait or stay longer, and keep errors in Ajustes until they are closed.  
`src/lib/sessionFlow.ts:51-80, 395-399`, `src/routes/placement/+page.svelte:14-15, 86-97` +2

#### A11Y-25 · Low · The visible text of several buttons is not in their accessible name

"🔊 otra vez" is named "Reproducir audio de nuevo", "Tú" is "Oírte a ti", and the two-word card shows "el actor" but is named "Escuchar actor".  
**Fix:** Remove the aria-label where the visible text is enough, or begin the label with it ("otra vez: reproducir el audio", "Tú: oírte", "el actor: escuchar").  
`src/routes/sidecar/+page.svelte:243-253`, `src/lib/components/rounds/Speak.svelte:212-220` +1

#### A11Y-26 · Low · In a window under about 385 px wide and 500 px tall the bottom nav's labels and icons overlap

Below 500 px of height the tabs put icon and label side by side, which assumes a phone on its side.  
**Second check:** The defect is real, but the limit is about 425 px wide, not 385, with the fallback font installed here (Nunito is not bundled, so it varies by device).  
**Fix:** Make the row layout depend on width too: `[@media(height<500px)_and_(width>=30rem)]:flex-row`, and only show the label or the icon in between.  
`src/routes/+layout.svelte:69-70, 110-116`, `src/app.css:96-101`

#### A11Y-27 · Low · No skip link: every page starts with 9 stops in the nav, 10 before a round

After each navigation focus goes back to the start of the page, so a keyboard user passes the logo and eight links again before reaching the content.  
**Fix:** Add a link "Saltar al contenido", visible on focus, as the first element, pointing to `<main id="contenido" tabindex="-1">`.  
`src/routes/+layout.svelte:128-171, 263-275`

#### A11Y-28 · Low · Dialogs do not connect their warning text, so a screen reader reads the title and "Mejor no" but not what will be deleted

On opening, focus goes to the first button. The dialog has an aria-label but no aria-describedby, so the paragraph ("Esto borra todas tus palabras aprendidas, XP e insignias…", or which backup replaces the progress) is not part of what is announced.  
**Fix:** Give the content wrapper an id and set aria-describedby on the dialog, and use role="alertdialog" when `danger` is set.  
`src/lib/components/Modal.svelte:43-51, 58-71`

#### A11Y-29 · Low · Gaps and letter hints are bare underscores with no text for a screen reader

"No, no entiendo a la ___ Kunze." and the hint "t_____" are given as they are.  
**Fix:** Render the gap as `<span aria-hidden="true">___</span><span class="sr-only">hueco</span>`, and the hint with hidden text such as "empieza por t, 6 letras".  
`src/lib/components/rounds/Cloze.svelte:41`, `src/lib/components/rounds/Write.svelte:62, 68-70` +3

#### A11Y-30 · Low · The answer box and the search box are outlined at 1.55:1, below the 3:1 for controls

Text fields are a `border-white/15` line and a `bg-white/5` fill on the dark page. Nothing else marks their edges while they are not focused.  
**Second check:** The resting border is too faint, but the figures and the reach are off. The border is painted over the field's own 5 % fill, so it measures 1.76:1 against the page and 1.57:1 against the inside, not 1.55:1 and 1.31:1.  
**Fix:** Raise the resting border to about white/40. The focus colour (grape-400) is fine.  
`src/lib/components/rounds/Write.svelte:86-91`, `src/lib/components/rounds/ListenType.svelte:90-96` +3

#### Info: harmless today

- **A11Y-31** The conjugation table has no header cells or caption. Person and form are both plain &lt;td>, and nothing links the table to the tense chosen above it. *Fix:* Use `<th scope="row">` for the person and a visually hidden caption with the verb and tense. `src/routes/explore/+page.svelte:352-361`
- **A11Y-32** Emoji are read out in headings, counters and buttons, hidden in some places and not in others. *Fix:* Wrap decorative emoji in aria-hidden spans as the nav does, and give the combo a hidden text ("2 seguidas"). `src/routes/play/PlaySession.svelte:328-331, 473-481`, `src/routes/explore/+page.svelte:186` +3

## Phones, layout and appearance

#### LOOK-01 · Medium · Between 768 and about 900 px wide the layouts ignore the 240 px side nav: chips leave their cards, figures collide, progress dots vanish

- **Where:** `src/routes/+page.svelte:137, 115-116`, `src/routes/stats/+page.svelte:68`, `src/routes/play/PlaySession.svelte:371, 448, 480-492`, `src/app.css:57`
- **Problem:** `sm:`, `md:` and `max-sm:` ask the window's width, but from 768 px the nav takes 240 px of it and the padding 80 px, so the page has 448 px while the layouts believe they have 768. Two-column grids and the summary's 'ring beside the figures' then get columns that are far too narrow.
- **Effect:** Tablets held upright (768, 810, 820, 834 px) and half-screen browser windows get broken home, statistics, summary and session screens.
- **Shown by:** Measured in Chromium. 768 px: home cards leave 1-2 words per line (description on 5 lines), the 'N repasos' chip sticks out of 5 of 8 cards (1005 due) or 1 (12 due) and over the neighbouring card; stats charts are 163 px wide, so their axis labels are 5.1 px.
- **Same root, also seen as:** The progress dots vanish in a deep session on a window 768 to about 850 px wide; On an upright tablet Inicio and Estadísticas squeeze two columns into 528 px: words run over the arrows and chart labels are 5 px high
- **Fix:** Raise the two-column breakpoints to what is left beside the nav (or use container queries on `main`), and drop the gaps between dots before the dots themselves.

#### LOOK-02 · Medium · On a phone, 'Más' opens behind a story's word panel, and the story's top bar stays lit and tappable above the dimming layer

- **Where:** `src/routes/stories/WordPanel.svelte:54`, `src/routes/+layout.svelte:174, 229-237`, `src/routes/stories/StoryReader.svelte:202`
- **Problem:** The word panel and the bottom nav are both z-40 and the panel comes later in the page, so it covers the menu that opens from the nav. The dimming layer and the sticky '← Historias / Escuchar' bar are both z-30, with the bar later, so the bar is not dimmed and still takes taps, although the comment says a tap anywhere else only closes the menu.
- **Effect:** While a word is open, three of the four entries of the menu can't be reached; the menu looks broken.
- **Shown by:** Story open at 390x844, a word tapped, then 'Más': only 'Historias' is visible, 'Frases', 'Estadísticas' and 'Ajustes' are under the panel; at 580x390 the whole menu is.
- **Fix:** Close the word panel when 'Más' opens (or put the nav above it, e.g. z-[45]), and give the dimming layer a z-index above the sticky bar.

#### LOOK-03 · Medium · Explorar: the conjugation table is wider than a small phone, runs out of its card and widens the whole page and the bottom bar

- **Where:** `src/routes/explore/+page.svelte:352-361`
- **Problem:** The person column is as wide as 'ellos/ellas/ustedes' (175 px with its padding) and the forms in bold 18 px can't break, so the table's minimum width exceeds the card. At 320 px common verbs push the page itself wider than the screen: the browser zooms the page out, the fixed bottom bar is laid out at the wider size and the page scrolls sideways. At 360-390 px the forms run past the card's padding or over its edge.
- **Effect:** The verb tables, a main use of Explorar, are cut or make the screen scroll sideways on small phones.
- **Shown by:** At 320 px, conocer/condicional: scrollWidth 337, bar right edge 337. comprometer: 360-384 in most tenses.
- **Fix:** Below about 420 px use shorter persons ('ellos/-as/uds.') or let that cell wrap at the slashes, use text-base and less padding, and set overflow-wrap:anywhere on the form cell.

#### LOOK-04 · Medium · On a phone most dictations don't fit the one-line answer box: after a miss the player can't see what they wrote

- **Where:** `src/lib/components/rounds/ListenType.svelte:81-103`, `src/routes/sidecar/+page.svelte:210-226`, `crates/tilde-app/src/session/rounds.rs:135`
- **Problem:** Dictations run to 40 characters, typed into a single-line &lt;input> in bold 20 px (24 px in the sidecar). The start of the sentence scrolls out while typing. After 'Comprobar' the box is disabled, so it can't be scrolled, and it shows only one end of the answer. 'Casi — era: …' gives the right sentence, but there is nothing whole to compare it with.
- **Effect:** The one round where comparing your answer with the right one is the point hides half of it on phones, the documented way to play away from the desk.
- **Shown by:** 24 real dictations from 16 deep sessions (veteran profile), scrollWidth > clientWidth: 22 of 24 at 320 px, 15 at 360, 11 at 390, 10 at 412.
- **Fix:** Use a textarea that grows (Enter submits), or on an answered round show the typed text as wrapped text in place of the disabled input.

#### LOOK-05 · Medium · On a phone held sideways, turning a review card over leaves all four grade buttons below the screen's edge

- **Where:** `src/lib/components/rounds/ReviewCard.svelte:48-51, 92-115`, `src/lib/components/Held.svelte:44-48`
- **Problem:** After 'Toca para revelar' the grades appear under the card, but nothing scrolls to them, although Held does so for 'Seguir'. In landscape the screen shows the answer and no sign of what to do next. The same happens to a lesser degree in portrait at 320x568 (the 'Bien' and 'Fácil' row is cut) and to the reasons under '¿Qué ha pasado?' after 'No ha sido culpa mía' (second chip off screen at 320, cut at 360).
- **Effect:** Review cards are the most frequent round (12-13 of 44 in a deep session), and sideways each one needs a scroll the screen doesn't hint at.
- **Shown by:** A review card with a typical short example: grade buttons at y 390-450 in windows of 667x375, 844x390 and 915x412, so all are off screen or show 22 px; scrollY stays 0.
- **Second check:** 'No sign of what to do next' is too strong. The line 'Sé honesto: tu memoria decide cuándo volver a verla' is visible at the lower edge at 844x390 and 915x412 (y 354-378), and at 915x412 the top 22 px of the buttons shows. What is missing is any sight of the buttons themselves.
- **Fix:** After flipping, scroll the grades into view (block: 'nearest', as Held does), and pack the round for height < 500 px: no heading, smaller word and paddings. Do the same after an undo.

#### LOOK-06 · Medium · Dialogs have no background of their own: without backdrop blur the page's text shows through the dialog's text

- **Where:** `src/lib/components/Modal.svelte:67`, `src/app.css:117-123`, `src-tauri/src/main.rs:2-11`
- **Problem:** The dialog panel is only `.card`, i.e. rgba(255,255,255,0.055) over a 60 % black veil; its legibility depends on `backdrop-filter`. Where the engine does not draw backdrop filters the page behind stays sharp and its lines run through the dialog's lines. Tilde itself sets WEBKIT_DISABLE_DMABUF_RENDERER=1 on every NVIDIA machine, and in WebKitGTK that switch turned the filter off.
- **Effect:** On Linux desktops with an NVIDIA card (and any engine without backdrop-filter) the exit, restore and the two 'erase everything' confirmations are hard or impossible to read.
- **Shown by:** WebKitGTK 2.52.6 MiniBrowser under Xvfb: with WEBKIT_DISABLE_DMABUF_RENDERER=1 (the only variable main.rs sets), and also with compositing disabled …
- **Fix:** Give the panel an opaque colour (for example `bg-night-700`, as the word panel and the 'Más' menu have) and keep the blur as decoration only.

#### LOOK-07 · Medium · With a large default font the side nav overflows: 'Ajustes' is below the window and can't be scrolled to

- **Where:** `src/routes/+layout.svelte:130, 166`, `src/app.css:57, 22-23`
- **Problem:** The nav is `fixed` from top to bottom with no scrolling, its width is 240 px while everything in it is sized in rem, and the `short:` packing asks for pixels of height. When the browser's font is larger the links no longer fit, and nothing brings the last ones into view.
- **Effect:** Who needs large text loses the only link to the settings (nothing else on the pages leads there) unless they shrink the text or widen the window.
- **Shown by:** Default font set to 24 px (Chrome's 'very large') through CDP Page.setFontSizes at 1160x780: 'Ajustes' lies at y 810-894 of a 780 px window, 'Estadísticas' at 714-798 …
- **Fix:** Add `overflow-y-auto` to the nav, give `--nav-w` in rem, and express `short:` in rem as well.

#### LOOK-08 · Low · The app's typeface, Nunito, isn't shipped, so each machine shows another one

--font-sans starts with "Nunito", but there is no @font-face and no font file in static/.  
**Fix:** Bundle a subset of Nunito as woff2 (SIL OFL), or take it out of the list.  
`src/app.css:4`

#### LOOK-09 · Low · The phone's Back gesture (or a pull-to-refresh, or a tap on a tablet's side nav) ends a running session at once, without the question the ✕ asks

The bottom bar is hidden in a session because a stray thumb 'would end the session without asking'. Three other stray gestures still do exactly that.  
**Fix:** In beforeNavigate, while phase is 'playing' and an answer was given, cancel() a popstate/link navigation and open the exit dialog (Back again, or 'Salir', leaves).  
`src/routes/play/PlaySession.svelte:145-149`, `src/routes/+layout.svelte:66-68` +2

#### LOOK-10 · Low · Page-level toasts are centred on the window instead of on the page beside the nav

The error toast, the errors in Ajustes, "¡Guardado!" and "¡Copiado!" use left-1/2 of the window. The badge toasts allow for --nav-w. On a computer these are 120px left of the content's middle.  
**Fix:** left-[calc((100%+var(--nav-w))/2)], as --nav-w is 0 on a phone.  
`src/routes/+layout.svelte:289`, `src/routes/settings/+page.svelte:459, 465`

#### LOOK-11 · Low · The right answer in Modo secundario is yellow-green because lime-400 is not in the app's palette

The theme redefines only lime-500 (#34d399). text-lime-400 falls back to Tailwind's own lime.  
**Fix:** Use text-lime-500, or define --color-lime-400.  
`src/routes/sidecar/+page.svelte:267`, `src/app.css:12`

#### LOOK-12 · Low · The date labels under the statistics charts are cut at the bottom

The labels have their baseline at y=140 in a viewBox 140 high, so the parts of letters below the line are clipped.  
**Second check:** Only the 'Palabras que conoces' chart (line 123) is cut. The weekly charts (lines 83 and 103) use the same baseline, but their labels ('-7 sem' to '-1 sem', 'ahora') have no letters below the line.  
**Fix:** Use viewBox '0 0 320 146', or put the labels at y=136.  
`src/routes/stats/+page.svelte:83, 103, 123`

#### LOOK-13 · Low · Explorar breaks common words in two without a hyphen, in the default 1160x780 window too

In the result list the two chips never shrink and the word has `[overflow-wrap:anywhere]`, so in a ~356 px card a word of 12 or more letters is cut anywhere.  
**Fix:** Let the chips wrap under the word when it is long, and use `.fit-word`/`fitWord()` for the word in the list, the card heading and the article round; use `overflow-wrap: break-word` only as a last resort.  
`src/routes/explore/+page.svelte:239-244, 206, 270`, `src/lib/components/rounds/Article.svelte:50` +2

#### LOOK-14 · Low · Centred texts are pushed off centre by the 'EN' button beside them

The text is centred in what the button leaves free, not in the card, while the heading above and the microphone below are centred on the card.  
**Fix:** Place the button absolutely in the corner and give the text equal padding on both sides.  
`src/lib/components/rounds/Speak.svelte:192-200`, `src/lib/components/rounds/TrickyWord.svelte:80-88` +1

#### LOOK-15 · Low · With a stalled connection an answered round freezes for 30 seconds with no sign of anything happening

After an answer the flow awaits round_submit before it moves on or offers 'Seguir'.  
**Fix:** Show a small 'guardando…' after about 1-2 s, and move on (or allow 'Seguir') while the submit is still under way or being retried in the background.  
`src/lib/sessionFlow.ts:345-395`, `src/lib/api.ts:45`

#### LOOK-16 · Low · After the placement quiz, Back is caught in a loop: /placement sends the player to '/' again with a new history entry

Home sends a new player to /placement with goto() (a push), and a finished /placement sends them to '/' with another push. Going back lands on /placement, which pushes '/' again.  
**Fix:** Use goto(..., { replaceState: true }) for all three automatic or final redirects between '/' and '/placement'.  
`src/routes/+page.svelte:53-55`, `src/routes/placement/+page.svelte:31-36, 226-229`

#### LOOK-17 · Low · On an upright tablet a word's card in Explorar opens below the list with no way back, and Back leaves Explorar

Between 768 and 1023 px Explorar has one column but isn't 'phone': the card appears under a 60vh scrolling list, the page jumps down to it, 'Volver' is hidden (side:hidden) and no history entry is made.  
**Fix:** Use the phone behaviour (card in place of the list, own history entry) whenever the page is in one column, not only below 768 px.  
`src/routes/explore/+page.svelte:89-94, 125-141, 264-266`

#### LOOK-18 · Low · The placement quiz and a story's questions keep the bottom bar, and one tap on it (or Back) throws all answers away without asking

The reason given for hiding the bar in a session holds here just as well, but inSession is true only for /play.  
**Fix:** Hide the bar while placement's phase is 'quiz' too, and keep placement and story answers in sessionStorage or ask before leaving once there are some.  
`src/routes/+layout.svelte:68, 176-183`, `src/routes/placement/+page.svelte:35-60` +1

#### LOOK-19 · Low · Inconsistent looks: two sizes of page heading, and a green from outside the theme

Gramática and Historias have their h1 at text-3xl, while Explorar, Frases, Estadísticas and Ajustes have text-4xl.  
**Fix:** Use text-4xl for both, and text-lime-500 in the sidecar.  
`src/routes/grammar/+page.svelte:83`, `src/routes/stories/StoryList.svelte:45` +1

#### LOOK-20 · Low · The new-word card doesn't always fit the smallest window, though its comment says it does

The comment promises that in the smallest window the card still ends above the bottom edge. That holds for a word with a short example only.  
**Fix:** Tighten the `short:` spacing a little more (IPA and part of speech on one line, for example), or correct the comment.  
`src/lib/components/rounds/NewWord.svelte:45-47`

#### LOOK-21 · Low · Result cards in Explorar are cut at the left and top when hovered

card-hover lifts and enlarges a card inside a list with overflow-y:auto and no padding on that side, so its rounded corners, border and glow are clipped.  
**Second check:** Every hovered card is cut at the left. Only a card at the top edge of the list is also cut at the top.  
**Fix:** Give the list a few pixels of padding with a matching negative margin, or drop the scale there.  
`src/routes/explore/+page.svelte:209`, `src/app.css:132-138`

#### LOOK-22 · Low · The page behind a dialog or the 'Más' menu still scrolls under the finger

Neither locks the page or contains the scroll. A swipe on the dimmed background, or on the dialog itself, moves the page behind; at the top of the page it can also start a pull-to-refresh under the dialog.  
**Second check:** The pull-to-refresh part is an inference, not observed. On the fix: html:has([role=dialog]) doesn't cover the 'Más' menu, which has no dialog role, so it needs a selector of its own.  
**Fix:** overflow: hidden on html while a dialog or the menu is open (html:has([role=dialog])), or touch-action: none on the backdrops and overscroll-behavior: contain on the panel.  
`src/lib/components/Modal.svelte:57-76`, `src/routes/+layout.svelte:229-239`

#### LOOK-23 · Low · The greeting on Inicio breaks after its dot, with the level's name alone on the next line

The title shares its row with the level tile and three chips, so with ordinary data it reads '¡Hola! Nivel 1 · / Aprendiz', and 'nivel' is left alone under the bar.  
**Fix:** Keep 'Nivel 28 · Leyenda' together (`whitespace-nowrap` on it), or drop the number that the tile already shows.  
`src/routes/+page.svelte:86-111`

#### LOOK-24 · Low · After a session, Back from Inicio starts a new session

Leaving a session or its summary goes to Inicio with goto(), which adds a history entry instead of replacing /play.  
**Fix:** Use goto(home.href, { replaceState: true }) when leaving /play, or history.back() when the entry before it is home.  
`src/routes/play/PlaySession.svelte:209-214, 553-557`

#### LOOK-25 · Low · Finger-sized targets and 'put the keyboard away' depend on the window's size, not on touch, so tablets miss them; the way out of Modo secundario is 20 px high there

Bigger targets are written as phone:… (window < 768 px or < 500 px high) and blur() runs only if onPhone().  
**Second check:** The sizes and the kept focus are right. That the on-screen keyboard therefore stays over the screen was not shown, only inferred from the focus.  
**Fix:** Tie target sizes and blur() to (pointer: coarse), as .key-hint is, with a Tailwind variant such as touch:.  
`src/routes/sidecar/+page.svelte:125, 201`, `src/routes/play/PlaySession.svelte:308` +4

#### LOOK-26 · Low · Small tap targets left on phones: 'Cerrar otra vez', '← Gramática', EN buttons, lesson examples, switches

Everything else on a phone is 44 px or more, but these are not: 'Cerrar otra vez' 114x24, which closes a verb tense at one tap, '← Gramática' 109x21, the EN buttons 46x30, the lesson's example sentences 28 high with 4 px between them, the switches 64x36, and '← Historias' and 'Escuchar' 40 high.  
**Second check:** 'Everything else on a phone is 44 px or more' is not true. The ten tense chips on a verb's card in Explorar are 40 px high (explore/+page.svelte:344, phone:py-2), and by the same classes so are the synonym chips (:311).  
**Fix:** Add phone:py-2.5 (or an ::after hit area, as the small EN button has) to these.  
`src/routes/grammar/+page.svelte:198-203`, `src/routes/grammar/lesson/+page.svelte:36-38, 69-78` +2

#### LOOK-27 · Low · A quick double tap goes through both confirmations and wipes all progress

'Sí, confirmo' of the first dialog and 'Borrar todo' of the 'Última confirmación' have the same x and overlap by 22 of their 52 px in height, and the second dialog takes taps the moment the first closes.  
**Fix:** Swap the two buttons in the second dialog, or keep its red button disabled for a second.  
`src/routes/settings/+page.svelte:484-520`, `src/lib/components/Modal.svelte:54-76`

#### LOOK-28 · Low · Back with the 'Más' menu open leaves the page instead of closing the menu

Escape closes the menu for a keyboard, but a phone has only Back, and that navigates. The same goes for the word panel in a story and for the dialogs in Ajustes.  
**Fix:** pushState an entry when the menu, word panel or a dialog opens, as explore/+page.svelte does, or use a CloseWatcher where there is one.  
`src/routes/+layout.svelte:80-91`

#### LOOK-29 · Low · In Modo secundario on a phone held sideways, a miss pushes the right answer off the screen

'Sin prisa…', 'seguir' and 'no ha sido culpa mía' are put between the question and the options, so the options move down by over 100 px.  
**Second check:** Listening rounds have the same defect. In 'listen' the options are meanings, and after a miss the page writes out only the Spanish word ('lo'), not what it means, so the right option is again only the green one below the edge.  
**Fix:** Put the held panel after the options, or repeat the right answer in it as the listening and dictation rounds do.  
`src/routes/sidecar/+page.svelte:240-274`

#### LOOK-30 · Low · The exit dialog promises that nothing is lost, which isn't so in a lesson or a tense check

'Tu progreso hasta ahora queda guardado. Aquí no se pierde nada' is shown for every kind of session.  
**Second check:** 'After nine questions' fits only the lesson (ten questions). A tense check has five (CHECK_ROUNDS = 5), so at most four are thrown away.  
**Fix:** For ?tense= and ?lesson= say that the questions start again next time.  
`src/routes/play/PlaySession.svelte:386-405`

#### LOOK-31 · Low · What the on-screen keyboard covers is still unchecked, and in 'Escribir' the question and the box together need more height than small phones leave

There is no interactive-widget in the viewport meta tag and no use of visualViewport, so by default the keyboard lies over the page.  
**Second check:** The maximum with Spanish definitions is at least 496 px, not 463. Two parts of the fix are wrong.  
**Fix:** Try it on a real phone. Pack Write tighter on phones: smaller question, hint in the placeholder, and no 'Comprobar' while the box has the focus.  
`src/lib/components/rounds/Write.svelte:62-111`, `src/app.html:11` +1 · *already noted in the docs*

#### LOOK-32 · Low · Every icon is an emoji character: on a Linux system without an emoji font they are all empty boxes

Navigation icons, the play buttons (their only content), badges and round titles are emoji text with no fallback, and neither README nor SERVER.md names an emoji font as something the desktop needs.  
**Fix:** Use inline SVG for the functional icons (speaker, stop, microphone, nav), or list an emoji font in the README's requirements and as a package dependency.  
`src/routes/+layout.svelte:48-57`, `src/lib/components/rounds/Listen.svelte:55-61` +4

#### LOOK-33 · Low · '¡Guardado! ✓' breaks into two lines on phones

The pill has `left-1/2` and no width, so it may only take half of the window. The error toast above it has `w-max` for that reason; this one was left out.  
**Fix:** Add `w-max max-w-[calc(100%-2rem)]`.  
`src/routes/settings/+page.svelte:465`

#### LOOK-34 · Low · The panel after a miss is narrower than the round above it in build, cloze and match rounds

Held is always `max-w-xl` (576 px), while these three rounds are `max-w-2xl` (672 px).  
**Fix:** Pass the width to Held, or give all rounds the same maximum width.  
`src/lib/components/Held.svelte:57`, `src/lib/components/rounds/Build.svelte:81` +2

#### LOOK-35 · Low · The options of one question are printed in different sizes

`textSize()` looks at each option alone, so in one grid a gloss of 6 letters is 24 px and its neighbour of 35 is 18 px (16 px over 60). The short one looks emphasised.  
**Fix:** Take the size of the longest option for all options of the round.  
`src/lib/defs.ts:67-71`, `src/lib/components/rounds/Choice.svelte:69` +2

#### LOOK-36 · Low · The same answer button is styled differently in each kind of round

Four copies of one button have drifted apart: minimum height 96 px (choice), 80 (listen), 64 (cloze), none (placement); entry animation, hover lift, glow and 'reveal' pop only in choice (article has all but the entry); corner radius 24 px against 16 in placement; the options left over at 40 % or 50 %.  
**Fix:** Move the option button (with its three states) into one component used by all of them.  
`src/lib/components/rounds/Choice.svelte:69-76`, `src/lib/components/rounds/Listen.svelte:66-73` +4

#### LOOK-37 · Low · In Explorar the open word isn't marked in the list, and the list scrolls away from its long card

Beside each other the list is 60vh high and the card as tall as its content, and only the page scrolls.  
**Fix:** Make the list sticky, highlight the open row, and put the two actions at the top of the card.  
`src/routes/explore/+page.svelte:206-209, 233-236, 364-375`

#### LOOK-38 · Low · In Modo secundario the reasons stick to the answers in the smallest window, and the word jumps after each miss

The space between the centred part and the answers comes only from centring; `gap` is set for phones alone. When the held panel makes the centre part tall, nothing is left.  
**Second check:** The reasons touch the answers only when both rows of answers run to three lines (definitions of about 95 characters or more).  
**Fix:** Give the outer column a gap at all sizes, and reserve the panel's height or place it under the answers.  
`src/routes/sidecar/+page.svelte:170-171, 206, 254-260`

#### LOOK-39 · Low · The import report breaks numbers and words in its tiles on phones

The report box has `overflow-wrap: anywhere` for file names, and its three narrow tiles inherit it.  
**Fix:** Set the wrapping rule only on the title, let the figures not wrap, and use a shorter label ('reconocidas') or smaller type.  
`src/routes/sentences/+page.svelte:117, 132-145`

#### LOOK-40 · Low · The columns of a match round drift apart as soon as one text wraps

Left and right are two independent stacks. One two-line meaning shifts everything under it, so the tiles stand in a staggered pattern; with Spanish definitions the right column is more than twice as long and leaves half a screen empty on the left.  
**Fix:** Put both columns in one grid, row by row, so that the two tiles of a row share a height.  
`src/lib/components/rounds/Match.svelte:86-123`

#### LOOK-41 · Low · Unlayered .card and .pressable override the Tailwind utilities put on the same element: three card styles never show and ten colour transitions never run

app.css defines .card (background, border) and .pressable (transition) outside any @layer, and unlayered CSS beats everything in Tailwind's utilities layer.  
**Second check:** The CSS line numbers are off: .card is at src/app.css:117-123 and .pressable at 140-145 (145-150 is the start of the animations section).  
**Fix:** Move the custom classes (.card, .card-hover, .pressable, ...) into @layer components, and check the 13 places afterwards.  
`src/app.css:120-127, 145-150`, `src/routes/+page.svelte:116` +7

#### Info: harmless today

- **LOOK-42** Words in a story lack touch-action: manipulation, the rule that keeps two quick taps from zooming. *Fix:* Add [role="button"] to the selector. `src/app.css:294-303`, `src/routes/stories/StoryReader.svelte:185-194`
- **LOOK-43** The manifest has no screenshots, so Android shows only its small plain install prompt. *Fix:* Optional: add two or three screenshots (the server must then give them without the password, as it does the icons) and a couple of shortcuts. `static/manifest.webmanifest`
- **LOOK-44** ⏱ and ⏹ are written without the emoji selector, so they come out as flat text glyphs among colour emoji. *Fix:* Append U+FE0F in the five places. `src/routes/+page.svelte:108`, `src/routes/stats/+page.svelte:71` +3
- **LOOK-45** There is no print style: pages print as pale grey text with the nav on every sheet. *Fix:* Add an `@media print` block: hide both navs, buttons and toasts, set --nav-w to 0, and use dark text. `src/app.css:102-115`, `src/routes/+layout.svelte:130`

## Wording of the interface

#### COPY-01 · Medium · The first screen a new player sees has no English help, and the way out for absolute beginners is written only in Spanish

- **Where:** `src/routes/placement/+page.svelte:134-154, 174, 207 …`, `docs/ARCHITECTURE.md:871-873`
- **Problem:** A fresh profile opens on the placement quiz. Its explanation («Unas preguntitas rápidas para calibrar tu punto de partida. Si no sabes una, pulsa «No lo sé»: es mejor que adivinar.»), the question «¿Nunca has estudiado español?», the button «Empiezo de cero» and the result text have no EN button. ARCHITECTURE.md says that text which explains something 'has its English one tap away'. The person for whom «Empiezo de cero» exists cannot read the sentence that tells them to press it; the prominent button is «¡Vamos!», which starts the quiz.
- **Effect:** Every true beginner starts with a page they can't read and may take a quiz meant for others. Guessed answers can mark unseen words as known.
- **Shown by:** Opened an empty profile in Chromium at 360x720: only Spanish text and no EN button. `EnglishButton` is not imported in placement/+page.svelte (grep).
- **Second check:** Stands as written. For scale: someone who guesses every question gets some unseen words marked as known about one time in six (15.6%), usually 40 to 350 words, because the cut needs two right answers before the second miss.
- **Same root, also seen as:** A complete beginner goes through placement, Inicio and whole sessions with no English help for the interface
- **Fix:** Add EnglishButton to the intro and result cards, and put English permanently under the two buttons, e.g. «Empiezo de cero» / 'I'm starting from zero'.

#### COPY-02 · Medium · Settings, Frases, Explorar, review grading and the undo buttons explain things only in Spanish, against the documented 'English one tap away' rule

- **Where:** `src/routes/settings/+page.svelte:180-455, 471-515`, `src/routes/sentences/+page.svelte:88-100`, `src/routes/explore/+page.svelte:365-375`, `src/lib/components/rounds/ReviewCard.svelte:95-97` +4
- **Problem:** EnglishButton is missing on the texts with the biggest consequences: the restore and reset sections with their three confirmation dialogs; the choice between English and Spanish definitions; what importing subtitles does; «Sé honesto: tu memoria decide cuándo volver a verla» above the four grades that set the schedule; «¡Lo tengo!» versus «Ya me la sé» (the second files the word as known); «No ha sido culpa mía» and its reasons; the exit dialog; and the empty state of a normal or review session.
- **Effect:** A beginner has to guess what a grade, 'known already', a restore or a full reset does. A wrong guess changes the schedule or replaces their progress.
- **Shown by:** grep for EnglishButton: only Held (grammar 'why' only), Article, Speak, TrickyWord (mixed-up variant only), PlaySession (some empty states and summaries), grammar, lesson and stories use it.
- **Second check:** Stands as written. Two mitigating facts: a backup is made before a reset or a restore, and the grade buttons carry emoji faces. The 'volumen' sentence is also off for the main documented install (systemd in LXC), where no Docker volume exists. It only fits the Docker variant.
- **Fix:** Add the EN toggle to each settings section, the dialogs, the review-grade hint, the first new-word card, the undo panel and the Frases/Explorar intros. Replace the 'volumen' sentence with a link to the server docs or plain words.

#### COPY-03 · Low · The reset dialog does not say that it also deletes the mined sentences, the doubtful questions and the settings

It speaks of 'todas tus palabras aprendidas, XP e insignias', but progress_reset empties every table, including mined, disputed and settings.  
**Second check:** The defect is the wording only. Emptying the mined sentences is intended: the test 'reset_clears_everything_at_once_including_mined_sentences' (crates/tilde-app/src/tests.rs:643) asserts that every table ends empty.  
**Fix:** List what goes, or keep settings and mined sentences.  
`src/routes/settings/+page.svelte:485-488`, `crates/tilde-app/src/lib.rs:1513-1517`

#### COPY-04 · Low · Errors in Ajustes are shown with the English prefix 'Error: ', and then again in the global toast

`showError` does `String(e)`. A lost connection or a timeout is an `Error` object, so the pill reads «Error: No se puede conectar con Tilde.» The layout uses `describe(e)`, which avoids this.  
**Second check:** After a failed save the two messages sit in the same place and the toast (z-index 9800) covers the pill (z-50), so a sighted player sees only the toast while a screen reader gets both.  
**Fix:** Use `describe(e)` from errors.svelte.ts in `showError`, and catch the getSettings call in the failure branch.  
`src/routes/settings/+page.svelte:49-52, 62-75`, `src/lib/api.ts:58, 70`

#### COPY-05 · Low · Error texts for the player end in raw English from SQLite, the OS or the code

ARCHITECTURE.md says a command's error 'is a sentence in Spanish for the player'.  
**Second check:** This is partly deliberate: the comment at db.rs:363-364 says that for the other failures the player gets SQLite's words.  
**Fix:** Keep the Spanish sentence for the player and log the detail, or show it on a separate line («Detalle técnico: …»).  
`crates/tilde-app/src/db.rs:390, 148`, `crates/tilde-app/src/backup.rs:111-114, 174, 228 …` +4

#### COPY-06 · Low · STATUS.md says the word badges count any word answered once; the code counts only known ones

STATUS: '"Known" takes time… Badges count words answered at least once instead.' `learned_count` requires the word to be known (state 2, 21 days) and also reviewed, as ARCHITECTURE.md says.  
**Fix:** Correct the sentence in STATUS.md: 'known words answered at least once'.  
`docs/STATUS.md:170-173`, `crates/tilde-app/src/deck.rs:326-342` +1

#### COPY-07 · Low · English help about the imperative is ungrammatical: 'The commands comes first', 'The commands is open now'

The English name of the imperativo is 'Commands' (plural), and it is put into sentences written for a singular: 'You have enough words already.  
**Second check:** The name is at tenses.ts:49, not :53. The English shows only after a tap on EN, and on the subjuntivo's card only from 800 words met.  
**Fix:** Name it 'Imperative' (with '(commands)' in its title only), or give each tense a separate English name for use in sentences.  
`src/lib/tenses.ts:53, 97-101, 107-123`, `src/lib/stories.ts:35-43`

#### COPY-08 · Low · Spanish texts use English typography: '87%', spaced dashes, straight quotes and ungrouped figures

Spanish puts a space before % («87 %»). Historias does so, but Inicio, the summary, Estadísticas, Explorar and Ajustes don't.  
**Second check:** The summary's percentage is at src/lib/format.ts:34, not :41. The dash in the window title «Tilde — español» is a title separator, not a sentence, so it is the weakest instance.  
**Fix:** One helper for percentages (Intl.NumberFormat('es-ES', {style:'percent'}) gives the space), «…» around examples, and reworded sentences in place of the dashes.  
`src/routes/+page.svelte:104`, `src/lib/format.ts:41` +12

#### COPY-09 · Low · «Casi — era: …» tells the player they were close whatever they typed

Conjugation and dictation say «Casi» (almost) for every miss, even for one unrelated letter.  
**Second check:** True for conjugation and dictation, which say «Casi — era:» for any miss, even 'x'. The writing round and the sidecar's own dictation say plain «Era:»/«era:».  
**Fix:** Use «Era:» for all of them, and keep «Casi» for when the grader finds a near miss.  
`src/lib/components/rounds/Conjugation.svelte:92`, `src/lib/components/rounds/ListenType.svelte:102`

#### COPY-10 · Low · Heading «Vamos a ver qué ya sabes» is not grammatical Spanish

In an indirect question the interrogative word must stand next to the verb: «qué sabes ya» or «lo que ya sabes». «Qué ya sabes» follows the English word order of 'what you already know'.  
**Second check:** The defect is real for Castilian Spanish: a native would say «qué sabes ya» or «lo que ya sabes».  
**Also:** The normal session is described as «el dulce punto», a word-for-word 'sweet spot' that means nothing in Spanish; Unnatural Spanish on the first screens: 'el dulce punto' and 'Vamos a ver qué ya sabes'; Two lines of the first screens are English in Spanish words: 'Vamos a ver qué ya sabes', 'el dulce punto'  
**Fix:** «Vamos a ver qué sabes ya» or «Vamos a ver lo que ya sabes».  
`src/routes/placement/+page.svelte:134`

#### COPY-11 · Low · Frases says 'lo leemos todo en local', but in the browser version the file's text goes to the server

The sentence is true in the desktop app. In the web shell the whole text is sent with POST /api/srt_import. The backup section already words itself by inBrowser; this one does not.  
**Fix:** When inBrowser, say that the file is read on the player's own Tilde server.  
`src/routes/sentences/+page.svelte:99`, `src/lib/api.ts`

#### COPY-12 · Low · Explorar lists the imperative under «él/ella/usted» and «ellos/ellas/ustedes», though he, she and they have none

The conjugation round corrects this (its comment: 'a command is given to "usted": to nobody else of "él/ella/usted"'), but the table in Explorar prints the person from the database, so «hable» is given as a command for él and ella.  
**Second check:** Do the mapping in `word_detail` or in the page, not in the pipeline as the fix also allows.  
**Fix:** Apply the same mapping to «usted» and «ustedes» in `word_detail`, or in the pipeline.  
`src/routes/explore/+page.svelte:352-359`, `crates/tilde-app/src/session/conjugation.rs:73-78`

#### COPY-13 · Low · Badge names use English Title Case, wrong gender and odd words

Spanish capitalises only the first word of a name: «Primer Paso», «Una Hora», «Cinco Horas», «Quince Horas», «Treinta Horas», «Maestro de Verbos», «Veta Rica», «De Vuelta» and «Oído Fino» follow English rules.  
**Second check:** Nine of the twenty labels have wrong capitals, not twenty: Primer Paso, Una Hora, Cinco Horas, Quince Horas, Treinta Horas, Maestro de Verbos, Veta Rica, De Vuelta, Oído Fino.  
**Fix:** «Primer paso», «Una hora», «Maestro de verbos», «Doscientas», «Quinientas», «Habitual», «Diez seguidas», etc.  
`crates/tilde-core/src/lib.rs:60-81`

#### COPY-14 · Low · Praise is random and ignores the answer: «¡Perfecto!» after an intro card, «Difícil», a missing accent or a match with a wrong pair

`flashText` takes any of six cheers for every result sent as correct.  
**Second check:** The defect is as described. That a held answer (accent slip, one wrong pair) still gets some praise is deliberate: tests/sessionFlow.test.ts has 'a right answer that was held still gets its praise' and 'one wrong pair is enough to wait, and the round is still right'.  
**Fix:** No cheer for intro cards and self-graded cards; «¡Bien!» or «¡Casi perfecto!» for an accent slip or one wrong pair.  
`src/routes/play/PlaySession.svelte:77, 109-114`, `src/lib/sessionFlow.ts:387-389, 417-431` +1

#### COPY-15 · Low · The button 'Ver 279 frases más' loads 100

The label gives all that is left, but one click fetches one page of 100.  
**Second check:** Of the two fixes, take the relabelling ('Ver 100 más (quedan 279)', with the smaller number on the last page).  
**Fix:** Write 'Ver 100 más (quedan 279)', or load the rest.  
`src/routes/sentences/+page.svelte:196-205`

#### COPY-16 · Low · «más idiomas pronto…» promises something the README rules out

Ajustes says that more languages are coming soon. README says 'Tilde teaches Castilian Spanish only' and lists why another language would need its own pipeline run and reworked parts.  
**Second check:** The README doesn't rule other languages out: it calls one 'doable, but more than a configuration change'.  
**Fix:** Remove the line, or the whole «Idioma objetivo» section, and leave the voice information.  
`src/routes/settings/+page.svelte:286-288`, `README.md:187-206`

#### COPY-17 · Low · The tense names don't match those used in Spain: «Pretérito» alone and «subjuntivo imperfecto»

In grammars and courses in Spain hablé is the «pretérito indefinido» or «pretérito perfecto simple».  
**Second check:** The label facts are right: «Pretérito» alone stands beside «Pretérito perfecto», and Explorar shows the raw «subjuntivo imperfecto».  
**Fix:** Show «Pretérito indefinido» (EN: 'Preterite (simple past)') and «Imperfecto de subjuntivo». The internal keys can stay as they are.  
`src/lib/tenses.ts:32-36`, `crates/tilde-app/src/tenses.rs:26-27` +2

#### COPY-18 · Low · Failure messages and the 'progress damaged' dialogs are Spanish only, although the same event sent to the phone is bilingual 'because it has to be understood'

ntfy.rs sends every problem in Spanish and English on the stated grounds that 'something is wrong, and that has to be understood'.  
**Fix:** Give these messages the ntfy treatment: Spanish, then the same in English.  
`crates/tilde-app/src/lib.rs:1551-1563`, `src-tauri/src/lib.rs:311-333` +4

#### COPY-19 · Low · Several other lines are literal translations from English or sound unnatural in Spain

«un café de aprendizaje» (a coffee of learning); «99% hacia el siguiente nivel»; «Un repaso de 4 minutos y a tope»; «Tu nivel de salida» (in education usually the level on leaving a course …  
**Second check:** Real calques or errors: - «un café de aprendizaje» - «99% hacia el siguiente nivel» - «Tu nivel de salida» (ambiguous) - «Idioma de definiciones» …  
**Fix:** For example: «lo que dura un café»; «llevas el 99 % del nivel»; «un repaso de 4 minutos y listo»; «Tu nivel de partida» …  
`src/routes/+page.svelte:25, 104, 122`, `src/routes/placement/+page.svelte:215` +7

#### COPY-20 · Low · «Mina frases» / «Frases minadas» translates 'sentence mining' literally; to a Spaniard it suggests explosives or undermining

'Sentence mining' is jargon among English-speaking learners and has no everyday Spanish equivalent.  
**Second check:** «Mina frases» is an unexplained literal translation of 'sentence mining' and reads oddly.  
**Fix:** «Saca frases de subtítulos y textos reales»; section name «Tus frases»; badges «Importa tu primera frase» and «Importa 50 frases».  
`src/routes/sentences/+page.svelte:91, 160`, `crates/tilde-core/src/lib.rs:76-77`

#### COPY-21 · Low · Set phrases have four names, one of them wrong, and collide with the «Frases» screen

The same items are «Frase hecha» (rounds), «Frases hechas» (statistics), «El, la y frases» (Inicio) and «Expresiones» (Explorar).  
**Second check:** There are three names, not four: «Frase hecha / Frases hechas» (rounds, empty state, statistics), «El, la y frases» (Inicio) and «Expresiones» (Explorar).  
**Fix:** Use «expresión / expresiones» everywhere: «Expresión nueva», «El, la y expresiones», label «Expresiones». Keep «frase» for sentences.  
`src/lib/components/rounds/NewPhrase.svelte:43`, `src/routes/play/PlaySession.svelte:62, 341` +4

#### COPY-22 · Low · The learner's words are called «mazo», «tarjeta», «colección» or «mis palabras» depending on the screen, and «colección» also means sentences

Frases says «+ Añadir al mazo» and «✓ en el mazo»; Explorar «🌱 sin tarjeta todavía»; Historias «+ Añadir a mis palabras»; the session summary «Nuevas en tu colección» (words), while «Tu colección (n)» in Frases is the list of imported sentences.  
**Fix:** Use «tus palabras» throughout: «+ Añadir sus palabras», «✓ añadidas a tus palabras», «todavía no está entre tus palabras», «Palabras nuevas».  
`src/routes/sentences/+page.svelte:161, 184-191`, `src/routes/explore/+page.svelte:301` +2

#### COPY-23 · Low · «No se ha podido cerrar la sesión» reads as 'could not log you out'

«Cerrar la sesión» is the fixed Spanish term for logging out. Here it means that a practice session could not be finished.  
**Second check:** The impact is overstated. Both places go on with «Tus respuestas ya estaban guardadas», the app has no login or logout of its own (the password is the browser's HTTP Basic prompt), and it uses «sesión» for practice throughout, so the wrong reading is possible but not the natural one.  
**Fix:** «No se ha podido terminar la sesión».  
`src/routes/play/PlaySession.svelte:245`, `src/routes/sidecar/+page.svelte:181`

#### COPY-24 · Low · Backend messages use the pretérito («no se pudo guardar») for something that has just happened, against Peninsular usage and the app's own grammar page

In Spain a failure of this moment takes the perfecto: «No se ha podido guardar». The front end and the updater do that («No se ha podido preparar la sesión», «No se ha podido mirar…»).  
**Second check:** The mix of tenses is real, but the split is not clean by layer: backup.rs:244 says «no se ha podido» and ntfy.rs says «Hemos recuperado», while the Svelte notice at settings/+page.svelte:352 says «no se pudo guardar (date)», which is correct because it carries a past date. ntfy.rs:106 is missing from the list, and the Svelte count is 6, not 5.  
**Fix:** Change the Rust messages about the present moment to «No se ha podido…», and «reconocimos» to «hemos reconocido».  
`crates/tilde-app/src/db.rs:387-390`, `crates/tilde-app/src/backup.rs:111, 174, 194 …` +5

#### COPY-25 · Low · Three of the ten level names are unflattering words for a person in Spain

Levels 3, 5 and 6 greet the player as «Charlatán» (windbag, swindler), «Cuentista» (in Spain, somebody who makes things up or exaggerates) and «Bufón» (buffoon).  
**Second check:** The three names are unflattering and unexplained, but some details are off. «Callejero» means 'stray' only of an animal; of a person it is somebody who likes being out in the streets.  
**Fix:** For example Turista, Aprendiz, Viajero, Vecino, Hablador, Narrador, Lector, Experto, Maestro, Leyenda, with the English in a title or an EN toggle.  
`crates/tilde-core/src/lib.rs:38-49`, `src/routes/+page.svelte:95`

#### COPY-26 · Low · «Palabras difíciles» is labelled 4 min but has more rounds than the 6-minute session

With ten tricky words the session has 30 rounds: ten cards to read and twenty questions, some of them dictation and writing.  
**Second check:** True for a player with many tricky words. The session is three rounds per word and ten words is the maximum, so with up to about five tricky words the 4-minute label is right.  
**Fix:** Work the label out from the number of tricky words (`profile.trickyWords`), or write «hasta 8 min».  
`src/routes/+page.svelte:30`, `crates/tilde-app/src/session/mod.rs:238-252`

#### COPY-27 · Low · Gramática marks tenses and lessons that can be opened as locked, and says «de todos modos» even when the time is right

STATUS.md: 'Nothing is locked for good'. Yet every later tense and lesson has «🔒 Más tarde», where Historias uses 🌱 for the same state.  
**Second check:** True for the tense cards. For lessons it is wrong or latent. Their button does change to «Empezar» when ready, and the 🔒 'later' state can't be seen today because only one lesson ships (ser-estar), which is always 'next' or 'done'.  
**Fix:** When it is ready, label the button «Abrir» and highlight it. Use 🌱 for 'later'.  
`src/routes/grammar/+page.svelte:25-35, 185-197`, `src/lib/tenses.ts:104`

#### COPY-28 · Low · English fragments on the Ajustes screen: «English primero», the credits paragraph and engine «none»

«🇬🇧 English primero» is half English, half Spanish. «Créditos de los datos» prints a long English paragraph from content.db with no lang="en", so a screen reader reads it with a Spanish voice.  
**Fix:** «Inglés primero». Put lang="en" on the credits or add a Spanish version. Show «No hay voz instalada» for engine none.  
`src/routes/settings/+page.svelte:196, 289-294, 435-441`, `crates/tilde-app/src/tts.rs:120-137`

#### COPY-29 · Low · «Preguntas dudosas» says it lists everything marked «No ha sido culpa mía», but only holds those with a reason

The text reads «Las que marcaste con «No ha sido culpa mía»». A question gets there only if the player then also picks «Mi respuesta también vale» or «No se oía bien».  
**Second check:** In typed rounds the slip is labelled «Me he equivocado al escribir», in the others «Me he equivocado al pulsar» (held.ts:21-24).  
**Fix:** «Las que marcaste con «Mi respuesta también vale» o «No se oía bien».»  
`src/routes/settings/+page.svelte:395-397`, `crates/tilde-app/src/lib.rs:501-508` +1

#### COPY-30 · Low · The import report has fixed plurals: «1 frases vistas», «1 añadidas»

The three figures have plural labels whatever the count, although `plural()` from format.ts is already used further down the same page.  
**Second check:** The noun-only helper that `sessionMinutes()` uses (`nounFor` in format.ts) is not exported, so the fix needs it exported.  
**Fix:** Choose the noun by the count, as `sessionMinutes()` does: frase vista/frases vistas, añadida/añadidas, palabra reconocida/palabras reconocidas.  
`src/routes/sentences/+page.svelte:131-146`

#### COPY-31 · Low · English meanings mix British and American spelling, some both in the same line

«teatro» is 'theater' while «localidad» has 'theatre'; «barrio» is 'neighbourhood' and «vecindad» 'neighborhood'; «colorido» 'colourful' and «colorado» 'colored'; «favorable» 'favorable'.  
**Second check:** The mixed spelling is real. The harm is mainly that the English search in Explorar finds a word under one spelling only ('neighborhood' does not find barrio), not that options look different.  
**Fix:** Choose British, as in the UI texts, and add a spelling map to the pipeline's gloss clean-up. Drop the '/ colour' doubles.  
`content.db words: teatro, favorable, vecindad, colorado, gama, azulejo (American)`, `content.db words: barrio, vecino, vecindario, localidad, carpa, colorido (British)` +1

#### COPY-32 · Low · «Cada sesión te trae palabras nuevas» isn't true for five of the eight kinds of session

Historias tells a player whose story is still too hard that every session brings new words ('Every session brings you new words').  
**Fix:** «Las sesiones rápida, normal y profunda traen palabras nuevas», or a link to a normal session.  
`src/lib/stories.ts:31-32`, `crates/tilde-app/src/session/mod.rs:254-265`

#### COPY-33 · Low · The weeks in the statistics charts are labelled «-7 sem … -1 sem»

A minus sign and an abbreviation without its full stop aren't how Spanish says 'seven weeks ago', and a beginner won't recognise «sem». The chart below writes real dates («13 jun»).  
**Second check:** The defect is as described. The fix needs changing: 'esta semana' is 60 units wide in a 40-unit slot at the right edge of a 320-unit chart, so it would overlap its neighbour and be cut off.  
**Fix:** Send the date each week starts and label it like the other chart («3 nov»), with «esta semana» for the last.  
`crates/tilde-app/src/lib.rs:1337`, `src/routes/stats/+page.svelte:82, 106`

#### COPY-34 · Low · The search hint in Explorar is cut off on a phone

«Buscar palabra o forma… (p. ej. hablar, tengo)» doesn't fit: at 360 px it ends as «Buscar palabra o forma… (p.…», which drops the examples that explain what a 'forma' is.  
**Fix:** A shorter placeholder («hablar, tengo…») with the explanation in the line above.  
`src/routes/explore/+page.svelte:201-203`

#### Info: harmless today

- **COPY-35** The player is addressed as a man. «Sé honesto», «¡Listo para empezar!», and the names «Conversador», «Maestro», «Veterano» and «Maestro de Verbos» are masculine adjectives or nouns that describe the player directly. *Fix:* «Con sinceridad: …», «¡Todo listo para empezar!»; names without gender where possible (Turista, Aprendiz, Bilingüe, Leyenda already are). `src/lib/components/rounds/ReviewCard.svelte:96`, `src/routes/placement/+page.svelte:213` +1
- **COPY-36** The English help texts use three kinds of quotation marks, Spanish guillemets among them. *Fix:* Use “ ” in all English texts. `src/lib/articles.ts:41-67`, `src/routes/play/PlaySession.svelte:63` +3
- **COPY-37** Tilde speaks as «yo», «nosotros» and «Tilde», sometimes in the same section. *Fix:* Settle on «Tilde» plus the third person (or «yo» in the rounds), and remove «nosotros». `src/lib/components/Held.svelte:75`, `src/lib/components/rounds/Speak.svelte:42-51` +5
- **COPY-38** The note on nouns like «el agua» says «es femenino» on the card and «Es femenina» in the exercise. *Fix:* «Lleva «el», pero es una palabra femenina» in both. `src/lib/defs.ts:54`, `src/lib/articles.ts:40`

## Subtitle and text import

#### IMP-01 · Medium · One stray non-UTF-8 byte makes the whole subtitle file decode as Windows-1252 and mojibake is mined

- **Where:** `src/lib/decode.ts:11-15`, `crates/tilde-core/src/srt.rs:64-67`
- **Problem:** decodeText tries strict UTF-8 and, on any invalid byte, decodes the entire file as Windows-1252. A UTF-8 file with one Latin-1 line in it (a credit line added by another tool) or cut off in the middle of a character turns every ñ and accent into 'Ã±', 'Ã³' and so on. The result still passes the 35% test, because the broken words are split at 'Ã' into short pieces that match dictionary words.
- **Effect:** Corrupted sentences and wrong word links are stored permanently (mined sentences cannot be deleted), with a success message.
- **Shown by:** decodeText on a UTF-8 .srt plus one Latin-1 'José' returned 'MaÃ±ana me voy a la montaÃ±a con mi compaÃ±era.'.
- **Second check:** The decoding order itself is documented (ARCHITECTURE, Sentence mining, step 1), but this consequence is not. It needs a file with mixed encodings, or one cut exactly inside a character, which is rare, so I rate it low. The suggested fix is sound.
- **Fix:** Count the errors: decode non-fatally as UTF-8 and use that result if the file has several valid multi-byte sequences and only a few U+FFFD. Fall back to Windows-1252 only when valid multi-byte sequences are absent or outnumbered.

#### IMP-02 · Medium · HTML character references in subtitles are not decoded: '&amp;', '&nbsp;' and '&lrm;' end up in the mined sentences

- **Where:** `crates/tilde-core/src/srt.rs:75, 394`
- **Problem:** WebVTT requires & and < to be escaped, and files often contain &nbsp;, &lrm; or &quot;. parse_subtitles strips tags but never decodes these references, so they are stored, shown and sent to the voice as literal text.
- **Effect:** Sentences look broken in Frases and the voice gets the raw reference. The same sentence from a clean file has a different key, so it is not recognised as a duplicate.
- **Shown by:** A small .vtt sent to srt_import stored these rows in `mined`: '&lrm;¿Dónde está mi hermano?', 'Mi casa&nbsp;es muy grande.', 'Rock &amp; roll toda la noche, amigo.', '&quot;Vamos a la playa&quot;, dijo mi madre.'.
- **Fix:** Decode &amp; &lt; &gt; &quot; &nbsp; &lrm; &rlm; and numeric references in parse_subtitles, after tags are removed and before sentences are split.

#### IMP-03 · Medium · YouTube auto-caption .vtt files import as text repeated two or three times

- **Where:** `crates/tilde-core/src/srt.rs:166-222, 252-311`
- **Problem:** Automatic captions as yt-dlp saves them 'roll': each cue repeats the previous line, and a 10 ms cue repeats it again. Nothing removes repeated lines, so they are joined into one run. The file has no full stops, so the run is cut at 220 bytes or 12 s, and most chunks exceed 40 words and are dropped. The first cue is lost too: its first text line is a single space, which is treated as the blank line that ends the cue (srt.rs:190).
- **Effect:** One of the easiest sources of Spanish subtitles for a learner yields a few garbled sentences with a success message and confetti.
- **Shown by:** Built a 10-line file in that format and imported it through tilde-server and through the UI.
- **Second check:** The lost first cue does no harm in genuine files: the 10 ms cue straight after it repeats its text in full. It would matter once cues under 50 ms are skipped, so those two parts of the fix must go together. The proposed fix is also not enough.
- **Fix:** While flushing, drop leading lines of a cue that equal the last line(s) of the previous cue, and skip cues shorter than about 50 ms. End a cue only on a truly empty line, not on one holding a space.

#### IMP-04 · Medium · An English subtitle file is imported as Spanish: 'no parece español' only shows when not one sentence matches

- **Where:** `crates/tilde-app/src/lib.rs:1144-1149`, `src/routes/sentences/+page.svelte:123-126`, `crates/tilde-core/src/types.rs:683-686`, `crates/tilde-core/src/srt.rs:464-498`
- **Problem:** Whether a file is Spanish is judged sentence by sentence (35% of the words found in the dictionary), never for the file. English, Italian, Portuguese and French lines often pass, because the dictionary has 'he', 'as', 'can', 'red', 'show', 'motor' and so on. The wrong-language message needs zero matches, which a film-length file practically never has. The doc comment on sentences_recognised ('none in a file that has sentences means it is not Spanish') therefore describes a case that hardly occurs.
- **Effect:** Picking the .en.srt instead of the .es.srt fills the collection with English sentences linked to wrong Spanish words.
- **Shown by:** 900 English sentences as Movie.en.srt through the UI: '¡Importado: Movie.en.srt!', 916 frases vistas, 25 añadidas ('They appointed him as a director.', 'Their gang color is purple.'), plus confetti.
- **Second check:** English and French lines do not 'often' pass: about 0.6-3% of English and 6% of French sentences do, against 28% of Italian and 55% of Portuguese. An English file therefore adds some 10-50 junk sentences rather than filling the collection, but it is still reported as a success. The 'about half' threshold would let Portuguese through.
- **Fix:** Judge the whole file first: if fewer than about half of its sentences are recognised, import nothing and show the 'no parece español' message. In the English test the share was about 3%.

#### IMP-05 · Medium · Subtitle files with timings Tilde does not recognise are mined as prose, timings and all

- **Where:** `crates/tilde-core/src/srt.rs:55-62, 160-162`
- **Problem:** If no line matches the timing pattern, the whole file is read as plain text. An .srt without milliseconds ('00:00:01 --> 00:00:03'), or an .ass or .sbv file saved as .txt, therefore turns cue numbers, timings and style codes into sentences instead of being refused. Unlike cue text, prose is not cleaned of tags or override codes either.
- **Effect:** The collection gets rubbish sentences that cannot be deleted. It is rare, because the picker only offers .srt, .vtt and .txt.
- **Shown by:** An .srt without milliseconds gave '1 00:00:01 --> 00:00:03 Hola, ¿qué tal estás?'. An ASS script gave 'Dialogue: 0,0:00:04.00,0:00:06.00,Default,,0,0,0,,Muy bien, gracias.'
- **Second check:** It is not true that 'the picker only offers .srt, .vtt and .txt', nor that the file must be saved as .txt first. The accept list in src/routes/sentences/+page.svelte also has text/plain, and the Linux desktop app's picker then offers any text file, including .ass, .sbv and .sub under their own names.
- **Fix:** Make the milliseconds optional in timestamp_re, and refuse a file (or drop its lines) when many lines contain '-->', start with 'Dialogue:' or hold only timestamps.

#### IMP-06 · Low · Importing a file again reports '0 palabras reconocidas'

Words are counted only for sentences that are added, but the figure is labelled 'palabras reconocidas'.  
**Second check:** If the words of every recognised sentence are counted, topWords ('Las palabras que más aparecen') changes too, since it comes from the same word_freq map; keep the two apart if that is not wanted.  
**Also:** Re-importing a file says '0 palabras reconocidas' next to 'las frases que reconocimos'; The import report counts words only of newly added sentences, and orders equally frequent words at random; The order of equally frequent 'top words' changes from one import to the next  
**Fix:** Count the words of every recognised sentence, or label the figure 'palabras en las frases nuevas'.  
`crates/tilde-app/src/lib.rs:1138-1168, 1201`, `src/routes/sentences/+page.svelte:131-134`

#### IMP-07 · Low · Sentences longer than 220 bytes or 12 s are cut in two and both fragments are mined as sentences

lines_to_sentences closes the buffer at whatever subtitle/line end comes after 220 bytes or 12 seconds, even in the middle of a clause.  
**Second check:** Not every wrapped .txt sentence over about 220 bytes is cut: only one whose buffer reaches 220 bytes before the line it ends on.  
**Fix:** When the cap is hit without an end mark, drop the whole run (discard until the next sentence end) or keep joining up to the 40-word limit, instead of emitting an unfinished buffer.  
`crates/tilde-core/src/srt.rs:299-304`, `docs/ARCHITECTURE.md:692-696`

#### IMP-08 · Low · Sound descriptions wrapped over two lines are not removed and are mined as sentences

description_re is applied to each raw line, so '(…)' and '[…]' only go when both brackets are on the same line. Subtitles for the deaf wrap long descriptions.  
**Second check:** It is rarer than the text suggests: 2 of 273 descriptions were wrapped in one real Spanish TV file and 0 of 449 in another.  
**Fix:** Join the lines of a cue first (keeping the dash-turn boundaries), then remove tags and descriptions from the joined text.  
`crates/tilde-core/src/srt.rs:82-85, 209-217`, `docs/ARCHITECTURE.md:687-691`

#### IMP-09 · Low · Lines without end punctuation are merged across any time gap

The 12-second limit is only checked after the next line has been added to the buffer. The gap is tested beforehand only for lines ending in an ellipsis (srt.rs:294-298).  
**Fix:** Before appending, emit the buffer when the new line starts more than a few seconds after the buffer's end (timed files only).  
`crates/tilde-core/src/srt.rs:278-304`

#### IMP-10 · Low · Headings, list items and paragraphs in .txt files run into the next paragraph

parse_prose throws blank lines away, so lines_to_sentences cannot see paragraph breaks.  
**Second check:** The fix needs more than an empty SubtitleLine: lines_to_sentences skips empty lines (srt.rs:260-262) and so does next_spoken, so both must learn to treat one as a break.  
**Fix:** Keep paragraph breaks (for example an empty SubtitleLine) and emit the buffer at each one.  
`crates/tilde-core/src/srt.rs:223-238`

#### IMP-11 · Low · Speaker labels stay in the sentence, and a long label makes the whole line count as a sign and be dropped

Subtitles for the deaf mark speakers as 'JUAN: …'. The label is neither removed nor treated as a new turn, and is_noise counts its capitals.  
**Second check:** The defect stands as written. In the fix, 'capitalised words' must mean words written entirely in capitals.  
**Fix:** Strip a leading label of one to three capitalised words ending in ':' before the noise check, and start a new turn there.  
`crates/tilde-core/src/srt.rs:209-217, 240-248`

#### IMP-12 · Low · A caption or song line inside a cue drops the dialogue next to it, or sticks to it

The lines of a cue are joined into one turn first, and is_noise is applied to the joined text.  
**Second check:** The defect is right, but the suggested fix is harmful as worded. I applied is_noise per raw line in a private copy; the existing tests still pass, but new faults appear.  
**Fix:** Apply is_noise to each raw line before joining, and accept '#…#' and '\*…\*' lines as songs.  
`crates/tilde-core/src/srt.rs:170-187, 240-262`

#### IMP-13 · Low · 'EE. UU.' and other abbreviations are split into two sentences

split_sentences only spares single capital letters and 13 listed titles. Doubled-letter plurals (EE. UU., JJ. OO., FF.  
**Second check:** Details only. The spelling without a space ('EE.UU. desde…') is not split, so it is not 'any text that mentions the United States', only the spaced 'EE.  
**Fix:** Treat a doubled capital (EE, UU, JJ, OO, FF, AA, CC, RR, HH) like an initial, and add mr, mrs, srs, avda, av, sto, sta, gral, cap, núm, pág and d.ª to ABBREVIATIONS.  
`crates/tilde-core/src/srt.rs:316-319, 375-385`

#### IMP-14 · Low · An abbreviation at the end of a subtitle or text line still ends the sentence

The abbreviation check lives only inside split_sentences. The 'ended' test, which decides whether a line's last piece is complete, looks only at the final character, so a cue or wrapped line ending in 'Sr.' or 'Dra.' is closed there.  
**Second check:** The defect is right, but the fix should not reuse the whole abbreviation/initial test. I did that in a copy: 'Eso depende solo de Ud.' + 'Mañana le llamo otra vez.' and 'Pasemos ya al plan B.' + 'No queda mucho tiempo.' were then glued into one sentence each, although they are correct today.  
**Fix:** Move the abbreviation/initial test into a helper and use it for 'ended' as well.  
`crates/tilde-core/src/srt.rs:287-304`

#### IMP-15 · Low · The leading dash counts as a word, so a short first sentence after a dash is dropped

word_count("- Muy bien.") is 3, which reaches MIN_WORDS, so the piece is emitted on its own. clean_sentence then removes the dash, counts 2 words and discards it.  
**Fix:** Count words after trimming the leading dash, or strip the dash when the turn starts the buffer.  
`crates/tilde-core/src/srt.rs:299, 321-323, 394-403`

#### IMP-16 · Low · A blank line inside a cue ends it, so double-spaced .srt files yield no sentences

Any empty line flushes the current cue, even one directly after the timing line, and text after it is ignored because no cue is open.  
**Second check:** Tilde does lose this text, but the impact is overstated: not 'every video player' shows such files correctly.  
**Fix:** Keep the cue open across blank lines until the next timing line (or a cue number followed by one), at least for SRT.  
`crates/tilde-core/src/srt.rs:188-193`

#### IMP-17 · Low · Files with old-Mac CR-only line endings are read as one line and give nothing

str::lines() splits only on LF. A file whose lines end in a bare CR becomes one line; the timing pattern matches in it, so it is treated as a single cue with no text.  
**Second check:** The defect stands, but the fix as worded breaks a case that works today. Replacing CRLF and then lone CR turns CR CR LF into two line breaks, and in a copy that file then gave no sentences at all (each blank line ends the cue, see core-15).  
**Fix:** Normalise CRLF and lone CR to LF before splitting.  
`crates/tilde-core/src/srt.rs:155-162`

#### IMP-18 · Low · UTF-16 files without a byte-order mark are decoded as garbage and rejected as 'no parece español'

UTF-16 is recognised only by its BOM. Without one, the bytes fail as UTF-8 at the first ñ or accent and are read as Windows-1252 with a NUL after every letter (or pass as UTF-8 with NULs when there are no accents).  
**Fix:** If more than about a fifth of the first bytes are 0x00, pick utf-16le or utf-16be by whether the zeros are at odd or even positions.  
`src/lib/decode.ts:9-15`

#### IMP-19 · Low · Leftover markup: '&lt;br>' glues words together and '{an8}' without a backslash stays

Tags are replaced by nothing, also the ones that mean a line break, so the words on both sides become one token run.  
**Fix:** Replace &lt;br> with a space before removing the other tags, and let the ASS pattern match '{\\?an?\d…}' too.  
`crates/tilde-core/src/srt.rs:75-79, 210`

#### IMP-20 · Low · Words with letters outside Spanish are cut up, so 'el Barça' teaches 'bar'

tokenize_es takes runs of [a-záéíóúüñ], so any other letter splits the word and the pieces are looked up on their own.  
**Fix:** Tokenise on [\p{L}\p{M}]+ and let words that aren't Spanish simply fail the lookup.  
`crates/tilde-core/src/srt.rs:64-67, 410-416`

#### IMP-21 · Low · The stopword list has the masculine of several function words but not the feminine, and 'su' but not 'mi' or 'tu'

unos, algunos, estos, ese, éstos, su, sus, e, o and y are skipped; unas, algunas, estas, esos, esas, éstas, mi, mis, tu, tus, ella, ellos and u are not.  
**Fix:** Complete the list by paradigm (all genders and numbers of un, algún, este, ese, aquel; mi and tu like su; u with o), and add a test that the forms of one word are all in or all out.  
`crates/tilde-core/src/srt.rs:445-454`

#### IMP-22 · Low · Subtitle import counts only words in Spanish letters, so sentences mostly in Russian, Arabic or Chinese are stored as Spanish

tokenize_es matches only [a-záéíóúüñ]+, and coverage is worked out from those tokens alone.  
**Fix:** Count every \p{L}+ token as a word when working out the coverage, and drop sentences above a few hundred characters.  
`crates/tilde-core/src/srt.rs:64-67, 411-416, 464-498 …`

#### Info: harmless today

- **IMP-23** A cue longer than 12 seconds loses its short sentences. The 12-second test runs for every piece of a line, and a single cue of 12 s or more meets it at the first piece. *Fix:* Apply the time limit only when i == last (at the end of a line). `crates/tilde-core/src/srt.rs:269-304`

## Word database: words, glosses, definitions

#### WORD-01 · Medium · Nouns with the wrong gender/article: the app teaches and grades "la pijama" and "la lama", and Explorar shows "el app", "el mercancías", "el jeans", "la hincha"

- **Where:** `content.db words: pijama 5474, lama 6437, app 6679, mercancías 7125, jeans 7165, canalla 7182, hincha 8497, recluta 10793, tata 10976, cachemira 11304, granuja 12326`, `crates/tilde-pipeline/src/lexicon.rs:995-1008`, `crates/tilde-pipeline/curation/genders.tsv:1-4`, `crates/tilde-app/src/session/articles.rs:20-36`
- **Problem:** Correct for Spain: el pijama (DB: f, la); el lama for the gloss "lama (Buddhist monk)" (DB: f, la, which is the word for mud); la app (DB: gender f, article "el", because article() turns every feminine noun whose IPA starts /ˈa/ into "el"; the header of genders.tsv itself says 'app is "la app"'); las mercancías (DB: el, m); los jeans (DB: el, singular); el/la hincha, el/la recluta (gloss should be "recruit", not "recruitment"), el/la granuja, el/la canalla (DB: la); la tata (DB: el); la cachemira (DB: el, inherited from cachemir). pijama and lama are inside the article rounds' rank limit (6500) and are not in NOT_ASKED.
- **Effect:** A learner of Peninsular Spanish is drilled on a wrong article and marked wrong for the right one.
- **Shown by:** SQL over gender/article; the raw Wiktionary snapshot gives "pijama f or (less commonly) m", "lama m" for the monk, "mercancías f pl", "cachemira f".
- **Second check:** The defect is real, but the list of nouns graded wrongly is incomplete. 'beta' (rank 4629, defined as the Greek letter) has gender m and article 'el'. The letter is feminine, 'la beta'. It is within the article rounds' rank limit and not in NOT_ASKED, so three nouns are drilled wrongly: pijama, lama and beta.
- **Same root, also seen as:** "¿El o la?" marks "el pijama" wrong and teaches "la pijama", "la lama" (the monk) and "el beta" (the letter); «¿El o la?» teaches «la pijama», «el beta» and «la lama (Buddhist monk)» and marks the right article wrong; Wrong Peninsular gender where the source's first code is not Spain's: "la pijama", "los blues", "el demo", "el beta", "el cachemira"; El/la rounds count the right article as wrong for pijama, lama and beta, and explain why it is 'wrong'; genders.tsv lacks pijama, lama and beta, so the 'El o la' game marks the right article wrong; giga, mercancías, cachemira and demo also show the wrong one
- **Fix:** Add rows to curation/genders.tsv (pijama m, lama m, mercancías f-p, jeans m-p, hincha mf, recluta mf, granuja mf, canalla mf, tata f, cachemira f) and make article() keep "la" for loanwords such as app; until the rebuild add pijama and lama to NOT_ASKED.

#### WORD-02 · Medium · "sed" (thirst), "vela" (candle), "llama" (flame), "cuesta" (slope) and "era" (age) are not words in content.db; their sentences are filed under ser, ver, ir, velar, llamar, costar

- **Where:** `content.db sentences 14, 1409, 2216, 9004 (sed -> ser, quality 0); 1034, 1040, 1863, 4990, 5255, 9702 (vela/velas -> ir, ver, velar)`, `content.db words: no row for sed, vela, llama, cuesta, era`, `crates/tilde-pipeline/src/lexicon.rs:26`, `crates/tilde-pipeline/curation/lemmas.txt`
- **Problem:** Common nouns spelled like a verb form lose their count and their existence to the verb. "sed" exists only as imperativo|vosotros of ser, "vela" only as an untagged form of ver and ir (ve+la) and as velar. So "Tengo mucha sed. = I'm very thirsty." is a confirmed (quality 0) example of ser, because "'m" counts as "to be". It is the third of the examples a session can use for the third-commonest word. All 41 candle sentences are examples of ir, ver and velar.
- **Effect:** A learner can never look up or be taught thirst, candle, flame, slope or era. An early player sees "Tengo mucha sed" as an example of "to be".
- **Shown by:** SQL: `select lemma from words where lemma in ('sed','vela','llama','cuesta','era')` is empty; `forms` has sed only as ser imperativo|vosotros.
- **Second check:** The defect is real, but three points need correcting. (1) FIX IS HARMFUL AS WRITTEN. A word in curation/lemmas.txt takes the whole count of its written form. Adding all five puts "era" (era, age) at rank 75 and "llama" (flame) at rank 297, so both would be taught in the first weeks. It also pushes llamar from 93 to 133 and costar from 619 to 1087.
- **Same root, also seen as:** "sed" (thirst), "vela" (candle, sail) and "velo" (veil) are not words in the database: they exist only as verb forms; The noun 'sed' (thirst) is missing, so 'Tengo mucha sed.' is a confirmed example of ser; The noun "vela" (candle, sail) is not in the dictionary, and the reader takes it for "ve" + "la"
- **Fix:** Add sed, vela, llama, cuesta and era to curation/lemmas.txt (with glosses), rebuild, and have the build report list nouns with a plain sense that exist only as a verb form.

#### WORD-03 · Medium · capital, cura, disco and editorial have the wrong article, and new-word and review cards teach it too, not only Explorar as STATUS says

- **Where:** `crates/tilde-pipeline/curation/genders.tsv:7-47`, `crates/tilde-pipeline/curation/glosses.tsv:159, 184, 236 …`, `crates/tilde-app/src/session/articles.rs:23-36`, `docs/STATUS.md:309-314` +2
- **Problem:** Common nouns with a hand-written gloss carry the other meaning's gender: 'el capital' = capital (city) (rank 1678), 'la cura' = priest (2089), 'la disco' = disc, record (1093), 'el editorial' = publisher (4576). Seventeen nouns for people that take either article are only 'el': asistente, cliente, coach, coronel, dirigente, fiscal, gerente, huésped, júnior, líder, presidente, profe, sheriff, sobreviviente, teniente, titular, vicepresidente. STATUS says the app leaves these out 'but Explorar shows them'. In fact the new-word card and the review card print the article as well.
- **Effect:** Players are introduced to 'el capital' for a city and 'la cura' for a priest, and learn the wrong gender of four common nouns.
- **Shown by:** word_search on a running server returned capital article el with gloss 'capital (city)', and cura article la with gloss 'priest' and definition 'Sacerdote católico'.
- **Second check:** 'titular' does not belong in the list of person nouns. Its gloss starts with 'headline' and its Spanish definition is 'Cada uno de los títulos de una publicación', which is 'el titular'. The suggested mf row would show 'el/la titular' for a headline, so leave it m, or teach only one sense. That leaves sixteen person nouns shown only with 'el'.
- **Same root, also seen as:** A curated gloss is paired with the gender, article and pronunciation of the page's first entry even when it describes another one: "la cura: priest", "la lama: lama (Buddhist monk)"; The first gloss belongs to the noun's other gender, so article and meaning don't go together (la orden defined as el orden, la frente "front", la radio "radius")
- **Fix:** Add rows capital f, cura m, disco m, editorial f, and mf for the seventeen person nouns, then rebuild. Correct the STATUS sentence until that is done.
- *already noted in the docs*

#### WORD-04 · Medium · Reflexive verbs get almost no conjugation table: every cell with a space ("me quejo") is thrown away

- **Where:** `crates/tilde-pipeline/src/lexicon.rs:1096`, `crates/tilde-app/src/reading.rs:637-680`, `content.db words: quejarse (2431), antojar (7737), escabullirse (10103), entrometerse (11034), incautarse (11091), pegarse (13399)`
- **Problem:** `build_lemma` skips any form containing a space. In the tables of -se verbs all finite cells are "me quejo", "se quejó" and so on, so only gerund, participle and imperative survive: 7 slots instead of 49, and 2 for antojar. The finite forms come back from pass 1 with an empty tag. reading.rs treats an untagged verb form it cannot analyse as unexplained, so sentences with them cannot be read through this verb. In addition both quejarse (rank 2431) and quejar (7238, gloss "to complain, see quejarse") are taught.
- **Effect:** A verb of the first 2,500 shows no present or past in Explorar, and its natural sentences stay unreadable until "quejar" at rank 7238 has been met.
- **Shown by:** SQL: conjugations per verb is 49 for 2,193 verbs, 7 for quejarse, entrometerse, escabullirse, incautarse and pegarse, 2 for antojar. forms has quejo, quejó and quejaba with tag '' for quejarse.
- **Same root, also seen as:** quejarse and other -se headwords can't be read in their finite forms and have no real conjugation table; Reflexive verbs have no finite tenses, and quejarse is split into two words that lock its sentences
- **Fix:** For a lemma ending in -se, strip the leading me/te/se/nos/os from multi-word cells and store the finite form with its tag. Drop quejar as a word, or merge the two.

#### WORD-05 · Medium · Rude words are not flagged and are taught, mild ones are flagged and never taught, and innocent words are glossed with a sexual sense

- **Where:** `content.db words.register and words.gloss_en`, `crates/tilde-pipeline/src/lexicon.rs:391-404`, `crates/tilde-pipeline/curation/vulgar.txt`, `crates/tilde-pipeline/curation/glosses.tsv`
- **Problem:** Taught because no flag is set: cubana 8447, mujercita 12117, muchachita 12137, pinche 9081, putada 9230, leches 9099, porras 12594, mamada 12133, chocho 13027, vergas 13349, folla 13335, meada 13337, cagón 13340, cagarla 13397, furcia 13393, mamón 11210; the first three are glossed only with an obscene or offensive meaning although the everyday one is «Cuban woman», «little woman», «young girl». Flagged although mild and everyday in Spain, so never taught: culo 1427, imbécil 3078, capullo 5046, teta 6177.
- **Effect:** A card for «cucumber», «trumpet» or «hose» shows a sexual meaning beside the right one, and some women's and diminutive nouns are taught as slurs.
- **Shown by:** All quoted flags and glosses read in content.db; TEACHABLE (content.rs:20) lets a word through when `register` is empty.
- **Second check:** Dropping senses tagged vulgar or slang would change nothing: the pipeline does that already, and these carry no such tag. Of the words to unflag, only capullo is in vulgar.txt; the others are flagged by their Wiktionary tags, so an exception list would be needed.
- **Same root, also seen as:** Sexual meanings reach unflagged everyday words because only Wiktionary's "vulgar" tag counts (pepino "penis", higo "snatch, pussy", cubana, pinche "fucking"); Ordinary words are taught with a sexual, vulgar or grotesque sense: 'cubana' is only 'tit fuck, titwank, titjob', 'manguera' is 'hose; penis'; vulgar.txt misses words whose everyday Spanish meaning is vulgar: chocho, mamada, pajero, mamón, putada, furcia
- **Fix:** Give the listed words glosses.tsv rows and add the vulgar ones to vulgar.txt. In the pipeline, check the English of a sense against a short list of obscene words, because Wiktionary tags most of these senses only as colloquial or not at all.

#### WORD-06 · Medium · Latin-American words that are not flagged and so are taught as Peninsular, and standard Spanish words flagged Latin-American

- **Where:** `content.db words.region`, `crates/tilde-pipeline/src/lexicon.rs:383-394, 675-680`, `crates/tilde-pipeline/curation/not_regional.txt`
- **Problem:** Not flagged: vos 919 (glossed just "you"), celular 1540, jalar 3270, chance 3739, nomás 3957, tina 4002, computador 5353, tip 5659, elevador 5691, maní 5794, clóset 6054, halar 6915, atorar 6916, plática 7578 (platicar is flagged), pibe 7867, parlante 7958, dona 8003, aventar 8105, heladera 8161, recámara 8486, pinche 9081, remera 9167, durazno 9373, pileta 9723, alberca 10039, picó 10717, vocero 10900, frutilla 11195, lapicera 11730, planilla 11850, mucama 11986, mesada 12281, resfrío 12529, pizarrón 12533, nafta 12716, estampilla 12856, velorio 12871.
- **Effect:** A course in Castilian Spanish introduces celular as word 1,540 with the bare gloss "mobile phone", beside móvil, and vos as "you".
- **Shown by:** Listed the 83 rows with region='latam'.
- **Second check:** The stated cause is wrong for three of its examples. Philippines and Canary-Islands are both in REGION_TAGS and already count as outside Spain, so 'treat Philippines as not Spain' would change nothing.
- **Same root, also seen as:** Words used only in Latin America are not flagged when their spelling is also a verb form or a function word: lindo, visa, vos, maní, nomás, aló; Words standard in Spain are flagged "latam" and never taught (traficar, jugoso, liviano, saudita), and Andalusia and the Canary Islands count as "outside Spain"; traficar and jugoso, ordinary words in Spain, are flagged Latin American and so never taught
- **Fix:** Treat Philippines as not Spain, decide by the entry the gloss is taken from, add a curated latam list for unlabelled words, and add traficar, jugoso, liviano, estacionamiento, compa, testear and batata to not_regional.txt.

#### WORD-07 · Medium · esta, estos and estas are glossed only "this one / these ones", which almost none of their examples show; four words share the gloss "these ones"

- **Where:** `content.db words: esta 50, estos 157, estas 163, nuestras 434, éste 555, éstas 2620, éstos 2808`
- **Problem:** These are among the first words taught and nearly always stand before a noun (estos libros = these books). este, ese, esos, esas are determiners glossed "this/that/those", but esta is pron "this one", estos and estas "these ones", nuestras pron "ours" (nuestros is "our; ours"). estos, estas and éstos have exactly the same gloss and éstas nearly, so a meaning prompt "these ones" has several right answers.
- **Effect:** A learner is taught a rare use of three of the 200 commonest words, and their examples are ordered as if they didn't show the word.
- **Shown by:** Share of linked sentences whose English shows the gloss: estos 2% of 227, estas 0% of 201, esta 24% of 144, nuestras 33%, against este 97%, esos 89%, esas 92%.
- **Second check:** The glosses are bad and the fix works, but the claim that a prompt 'these ones' has several right answers is defeated by guards. distractor_candidates never offers a word that shares a meaning with the asked one. has_a_double drops the typed round for words with the same meaning, first letter and length, which covers estos/estas and éstos/éstas.
- **Fix:** glosses.tsv: esta "this (feminine)" det, estos "these" det, estas "these (feminine)" det, nuestras "our; ours (feminine)" det.

#### WORD-08 · Medium · Everyday nouns glossed and typed as an obscure adjective: tractor "driving", azulejo "blue colored", bombo "reckless", follón "lazy"

- **Where:** `crates/tilde-pipeline/src/lexicon.rs:1036-1062`, `content.db words with pos='adj': pescador 4153, tercio 4283, referente 4742, dependiente 5339, tutorial 5568 …`
- **Problem:** The first Wiktionary entry wins and that is the adjective.
- **Effect:** Wrong meaning, no article shown or asked, wrong options and wrong example matching for dozens of concrete nouns.
- **Shown by:** For each adj row a script printed the noun senses the raw snapshot has and the gloss lacks: azulejo noun "tile", bombo noun "bass drum", tractor noun "tractor".
- **Second check:** (1) The suggested pipeline fix already exists. used() (lexicon.rs:1431-1474) does compare all of a word's entries by their translations. It fails here because it needs at least 3 confirming sentences and 3 times as many as the first entry. Most of these words have few or no sentences, and tractor scores 6 against 3.
- **Fix:** Choose the entry by the translations across parts of speech, not only within one, or add glosses.tsv rows with pos noun for the list.

#### WORD-09 · Medium · "Female equivalent of…", "diminutive of…" and "plural of…" senses are dropped, so the next sense, often rude or absurd, becomes the gloss

- **Where:** `crates/tilde-pipeline/src/lexicon.rs:1517-1535`, `content.db words: alfileres 7223, capitana 7481, pastelito 7620, jueza 7944, guerrera 8230, cubana 8447, amiguita 8485 …`
- **Problem:** The pipeline skips a sense that only points at another word («female equivalent of juez») when the entry has any other sense, so the odd one becomes the gloss: jueza «wife of a judge» instead of (woman) judge, capitana «captain's wife», gobernadora «creosote bush», loba «fox; bitch» instead of she-wolf, amiguita «lover; girlfriend» instead of little friend, alfileres «throatwort» instead of pins, cañerías «organ pipes» instead of pipes, campanillas «harebell», guerrera «army jacket», pastelito «empanada». mujercita, muchachita and cubana get an obscene or offensive gloss this way and carry no flag, so they can be introduced and offered as wrong answers.
- **Effect:** Wrong and sometimes obscene or insulting meanings for ordinary feminine words in a course; the three offensive ones are teachable.
- **Shown by:** Raw snapshot: jueza senses are "female equivalent of juez" [form-of] then "wife of a judge"; the same pattern holds for all of them.
- **Second check:** Always taking the other word's gloss would break words whose second sense is the everyday one and is right today (cochera, guantera, patilla, cazadora, bragas). Use glosses.tsv rows for the listed words, or prefer the pointer only where the example translations support it.
- **Fix:** Turn a leading "female equivalent of X" or "diminutive of X" into X's gloss (as is already done for clippings) instead of skipping it, and add glosses.tsv rows for these words.

#### WORD-10 · Medium · 371 of today's 3,000 commonest words have no reviewed Spanish definition, and many show a wrong sense (euro = a wind, digital = of the fingers)

- **Where:** `crates/tilde-pipeline/curation/definiciones.tsv:1-10`, `docs/STATUS.md:27, 302-306`
- **Problem:** The review was made against the old film-only ranking. After the 2026-12-30 rebuild (films plus YouTube) 379 words of rank 1-3000 have no row in definiciones.tsv; 8 of them are flagged vulgar. They take Wikcionario's first sense, which is often not the everyday one: euro (1602) 'Viento del este...'; digital (1910) 'Propio o relativo a los dedos'; cuadrado (1877) 'persona socialmente convencional'; aplicación (1756) 'untar algo'; compuesto (2868) 'persona que va muy bien vestida'; soporte (2872) 'Telonero'; especialista (2823) stuntman; seguidor (2478) a spotlight; secuencia (2768) a text said at mass; componente (2827) 'módulo de una fuerza'; percibir (2689) 'Recibir una cosa y entregarse de ella'; prever (2688) 'Ver o examinar algo antes de su versión definitiva'; ministerio, abordar, servidor, contribuir, margen, circuito, avance, expuesto, justamente, etiqueta, facultad and others.
- **Effect:** With 'Español primero' on, players get wrong or misleading definitions as prompts and answers for common words.
- **Shown by:** Joined content.db ranks with the 3,246 rows: words without a row are 2 in the top 1,000, 35 in the top 2,000, 379 in the top 3,000. Read all 379.
- **Second check:** The core stands, with three corrections. (1) Of the 371 teachable words, 19 have no Spanish definition at all and fall back to English; 352 show an unreviewed one. (2) 'The next --refresh can change any of these without anyone noticing' is wrong: docs/WORD_DATABASE.md step 3 tells the maintainer to list every changed gloss_es by SQL, commonest first.
- **Same root, also seen as:** 371 of the 3,000 commonest words have no reviewed Spanish definition, though README and STATUS say they were all reviewed by hand; Spanish definitions of common words (rank under 3,000) describe another word entirely, e.g. euro = "Viento del este"
- **Fix:** Write rows for the current top 3,000 words that lack one, starting with the wrong ones named here. Have the build report list words above a chosen rank that have no curated definition.

#### WORD-11 · Medium · Over 100 Spanish definitions past rank 3,000 are for a different sense than the card's English gloss

- **Where:** `content.db words.gloss_es, ranks 3046-13300`, `docs/STATUS.md:304-306`
- **Problem:** Word (rank): what the DB defines instead. lazo 3046 leather braid; rol 3066 list; merced 3070 wage; inspiración 3206 breathing in; módulo 3467; humillar 3546 to bow; legado 3609 envoy; protestar 3650 "Expresar o publicar un propósito"; precisión 3810 "Obligación o necesidad"; nevera 3840 "Lugar donde se guarda nieve"; radical 3956 of the root; balance 3992 swaying; transacción 4025; farmacia 4035 the science; heredar 4057 "Transmitir... de padres a hijos" (reversed: it means to receive); hacha 4087 a big candle; ámbito 4132; pañuelo 4137 "Diminutivo de paño"; antena 4192 a sail yard; plátano 4246 plane trees …
- **Effect:** In rounds with Spanish definitions these prompts are unsolvable or teach a wrong meaning.
- **Shown by:** Read gloss_en beside gloss_es for the filtered list of ranks 3,000-8,120 and the domain-labelled definitions beyond; each text above was printed again from content.db.
- **Second check:** A handful of the 120 do match a later part of the card's English gloss, so they are 'not the everyday sense' rather than 'a different sense than the gloss': prenda ('pledge, pawn'), rancho ('mess'), grifo ('griffin'), avatar ('vicissitudes, ups and downs'), tara ('tare') and resaca ('undertow'). Over 110 remain.
- **Fix:** Add definiciones.tsv rows for the listed words. In the pipeline prefer the Wikcionario sense that shares the English gloss's meaning, and show the English gloss when none does.
- *already noted in the docs*

#### WORD-12 · Medium · Counts of the inflected forms of function words (otra, todos, alguna, nuestra, tus...) go to no lemma, so those words are ranked far too late, and "tus" is a form of no word

- **Where:** `crates/tilde-pipeline/src/lexicon.rs:579-600, 604-641, 488-498`, `crates/tilde-app/src/reading.rs:169`, `content.db words: otro (129), todo (47), alguno (1222), ninguno (1026), nuestro (149), vuestro (1314), suyo (1593), cuyo (2595), quien (236), cuál (313)`
- **Problem:** `collect_targets` pushes a target only when the target is a `lex_lemma` (noun/verb/adj/adv). For a closed-class lemma (det/pron) `lemma` is false, so "otras", "todos", "alguna", "ninguna", "nuestra", "vuestra", "quienes", "cuáles", "mis" and "tus" resolve to nothing. They are not words themselves either (`only_forms`), so `candidates` returns an empty list and their whole count is thrown away. ARCHITECTURE step 3 says each count is lemmatised. For the same reason `inflections_of` never lists them.
- **Effect:** New words are taught in rank order, so basic words such as alguno, ninguno, otro and nuestro arrive hundreds of words late, or are skipped by placement.
- **Shown by:** Built the pipeline from the pinned sources (output identical to the pinned db) with --credits. Credit per million: otro 906.8 and otra/otros/otras 0; todo 3131 and toda/todos/todas 0; alguno 59.9 and alguna/algunos 0.
- **Fix:** In collect_targets accept a target whose info is `closed` as well as `lex_lemma`, at least for forms that are `only_forms`. Then drop MISSING_FORMS from reading.rs. Add a test with todo/todos and tu/tus.

#### WORD-13 · Medium · 42 verbs are taught with a meaning only their -se form has (enamorar "to fall in love", levantar "to get up", cabrear "to get angry")

- **Where:** `crates/tilde-pipeline/src/lexicon.rs:358-415, 1475-1490`, `content.db words: levantar (433), alegrar (895), atrever (1477), enamorar (1803), arrepentir (2471), oponer (3276) …`
- **Problem:** `Sense` ignores the tags "reflexive" and "pronominal". `used` counts translations of all forms, including "me levanto" and "se enamoró", and moves the pronominal sense to the front. The plain infinitive is then taught with the meaning of the -se verb and with no hint. Hand-written glosses do say it ("to remember (acordarse de)").
- **Effect:** Learners store enamorar = to fall in love and levantar = to get up, a typical English-speaker mistake that the app reinforces and then grades by.
- **Shown by:** Script over the snapshot: 42 uncurated verbs whose first gloss comes only from a sense tagged reflexive or pronominal, 18 of them in the first 5,000.
- **Fix:** Keep the pronominal tag on the sense and print it, e.g. "to lift; to raise; (levantarse) to get up". Do not let `used` rotate a pronominal sense in front of a plain one.

#### WORD-14 · Medium · English glosses in the first 5,000 words that miss or misstate the everyday meaning in Spain

- **Where:** `content.db words.gloss_en, ranks 24-4806`, `crates/tilde-pipeline/curation/glosses.tsv`
- **Problem:** Word (rank): DB -> should be. me 24 "to me, for me; myself" -> add plain "me" (te has "you"); le 39 only him/her/it -> add "to you (formal)" (les has "to you all"); media 638 "half; stocking; pantyhose" -> add average; dejado 821 "sloppy, careless; left" -> it is the participle "left"; efectivo 1470 "effective; real" -> add cash; centrar 1900 "...; cross" -> to cross; justamente 2011 "justly, fairly, fair and square" -> exactly, precisely (17% of its examples match); cierre 2071 "zipper; shutting" -> closing, closure; clasp (Spain: cremallera); implicar 2175 "to oppose, to contradict" -> drop …
- **Effect:** Wrong, incomplete or Latin-American-first meanings on common cards.
- **Shown by:** Read every gloss of ranks 1-5,000 (the first 1,600 with definition and IPA). Shares of confirming examples from sentence_links: cultural 5% of 21, justamente 17% of 12, duelo 33% of 9.
- **Second check:** True as a group. Small errors: - concluir is rank 2798. - torta already has 'slap' as its second sense, and tina is listed with no proposed gloss (both glosses are right; its problem is the region, see data-words-17). - dejado, efectivo, botar, torta and tina already have hand-written rows in glosses.tsv, so those rows need editing, not adding.
- **Fix:** Add or correct the rows in curation/glosses.tsv.

#### WORD-15 · Medium · "novia" (girlfriend, bride) is ranked 6,702nd although it is commoner than "novio" (675th), because its count goes to "novio"

- **Where:** `content.db words novia (rank 6702), novio (rank 675)`, `crates/tilde-pipeline/src/lexicon.rs:605-640`, `crates/tilde-pipeline/curation/lemmas.txt`
- **Problem:** Wiktionary defines the everyday senses of novia as 'female equivalent of novio', so every 'novia' in the frequency lists is credited to novio and the word is ranked by its plural alone. hermana, abuela and hija have sensible ranks.
- **Effect:** One of the first words of any conversation comes years late, if ever.
- **Shown by:** In the snapshots novia has about 57,500 occurrences and novio 47,800. A trial build with novia in lemmas.txt moved novia to rank 1111 and novio to 1268.
- **Fix:** Add novia to curation/lemmas.txt and rebuild. Have the build report list words whose own count is many times what their rank implies.

#### WORD-16 · Low · The variant chain and vos+pronoun forms attach common words to paper verbs: avezar has 134 examples of "veces", principar has "principales", humar has "humanos"

`collect_targets` follows spelling variants after inflections: veces is a form of vezar, a variant of avezar, so "veces" becomes a form of avezar.  
**Also:** Rare words are taught and listed only with sentences about another word (avezar: "Llamé dos veces."); About 30 rare words have nothing but another word's sentences as examples; `forms` lists common spellings under the wrong word: veces under avezar, suele under solar, valles under vale  
**Fix:** Do not follow spelling_of for a form that already has a mainstream target (vez).  
`crates/tilde-pipeline/src/lexicon.rs:579-600, 688-702`, `content.db words: avezar (10597), humar (10772), rever (11265), agir (11864), principar (11911)` · *already noted in the docs*

#### WORD-17 · Low · genders.tsv says 'app' is 'la app', but its row 'app f' still teaches 'el app'

The article function gives every feminine word that starts with a stressed a the article 'el'.  
**Second check:** It is shown on cards, in Explorar and in the story panel, but the 'El o la' game does not ask it, since its rank is past 6,500.  
**Fix:** Let genders.tsv carry an article, or exempt listed words from the stressed-a rule, and add a test that 'app' is 'la'.  
`crates/tilde-pipeline/curation/genders.tsv:1-3, 20`, `crates/tilde-pipeline/src/lexicon.rs:995-1007` +1

#### WORD-18 · Low · Everyday words of Spain are missing, and six curated glosses are for words that aren't in the list (nochevieja, pedicura, tilde, crepe)

Checked 753 everyday words; absent altogether: merluza, gazpacho, turrón, bocata, lentillas, papelería, frutería, pescadería, polideportivo, grapadora, chincheta, fabada, torrija, bombona, jolín, and estanco (only a form of estancar).  
**Second check:** The words are missing because they fall below the 12,000-word frequency cut, not because 1,600 rare words were 'kept instead'.  
**Also:** Curated words never reach the dictionary: the app has no 'tilde' and no 'nochevieja', and the glosses.tsv row for 'aplique' can never work; Rows of glosses.tsv for words not in the list are not reported, unlike definiciones.tsv: "tilde" itself is curated but missing  
**Fix:** Add a small list of words to include whatever their rank, take prostituta and embarazada as headwords, and report curated rows that match no word.  
`content.db words`, `crates/tilde-pipeline/curation/glosses.tsv` +2

#### WORD-19 · Low · The same word taught twice under misspelt, unaccented, inflected or pre-2010 spellings

Unaccented misspellings with a gloss of their own: incomodo noun "uncomfortable" (incómodo 2417), limite "limitation" (límite 1241), valido "valued" (válido 3822) …  
**Second check:** The duplicates are real, but these claims are wrong: 1. 'Write rounds have several equally right answers' does not happen. has_a_double refuses a write round when another teachable word shares a meaning, the first letter and the length.  
**Also:** Misspellings are taught as words, one of them through a curated gloss: 'el incomodo' = uncomfortable, 'practicamente', 'limite', 'aja'; Pre-2010 accents are mixed with the current spelling: sólo in 255 sentences, éste and its kin in 166, and éste, ése, éstas, éstos, aquél, ésos taught as separate words  
**Fix:** Put the misspellings in exclude.txt, merge the accented demonstratives into este/ese/aquel and the inflected forms into their base word through inflections.txt.  
`content.db words: éste 555, ése 3115, aquél 6770, quejarse 2431 / quejar 7238, incomodo 12664, limite 9263 …`

#### WORD-20 · Low · 42 set phrases with a poor or American meaning are blocked by name in the app, and none has been added to bad_phrases.txt

STATUS says the next rebuild should mend these phrases in bad_phrases.txt.  
**Second check:** Only 40 of the 42 have a poor or American gloss; 'heavy metal' and 'ping pong' are left out because they are the same in both languages.  
**Fix:** Move the 42 phrases to bad_phrases.txt at the next rebuild and empty the first two groups of NOT_ASKED.  
`crates/tilde-app/src/phrases.rs:12-23`, `crates/tilde-pipeline/curation/bad_phrases.txt:3-18` +1 · *already noted in the docs*

#### WORD-21 · Low · Defective verbs are shown with invented forms (haber: habe, habed; soler: soleré, solería, soled; llover: lluevo), and haber's table lacks hay

Tables come from Wiktionary with all 49 cells. haber has no command in modern Spanish, soler no future, conditional or imperative, and llover and nevar no yo, tú or nosotros in their weather sense.  
**Fix:** Add a curation list of cells to blank per verb, and add hay to haber's present (for example as the impersonal form of él/ella).  
`content.db conjugations of haber (13), soler (r859), llover (r1988), nevar (r6586), ocurrir (r306)`, `src/routes/explore/+page.svelte`

#### WORD-22 · Low · "tus" and "china" are forms of no word, so Explorar and subtitle import don't know them

"tus" is patched in for the reader only (`MISSING_FORMS`); `search` and `FormIndex` still lack it.  
**Second check:** The "tus" half stands: it is patched for the reader only, so Explorar never offers tu for it and a subtitle sentence with "tus" is not linked to tu.  
**Also:** The feminine china is no form of chino: "comida china" is readable by nobody, and a search for "china" finds only enredo; tus is still missing from the database and patched in the app  
**Fix:** Add both forms in the pipeline at the next rebuild (tus as plural of tu, china as feminine of chino), then drop `MISSING_FORMS`.  
`content.db forms (no rows for tus or china)`, `crates/tilde-app/src/reading.rs:168-169` +1 · *already noted in the docs*

#### WORD-23 · Low · aterrar "to terrify" has the conjugation of the other aterrar: atierro, atierras, atierra

There are two verbs aterrar. The one glossed (to terrify) is regular: aterro, aterras, aterra. The table taken is the first one found, that of "to bring down to earth", with e > ie.  
**Fix:** Take the table from the entry the gloss was taken from rather than the first with one, or add an override for aterrar.  
`content.db conjugations of aterrar (r5938)`, `crates/tilde-pipeline/src/lexicon.rs:1081`

#### WORD-24 · Low · Everything after the first semicolon of a sense is dropped, losing the everyday half: zapatería "shoe factory", jaqueca "headache", cultural "culture"

`clean_gloss` keeps only the part before the first ';', although a gloss may be 48 characters long and is usually much shorter. Wiktionary often puts the better translation second.  
**Fix:** Treat the parts split by ';' as further alternatives of the same sense and let join_glosses fill the 48 characters.  
`crates/tilde-pipeline/src/lexicon.rs:1653, 1636`, `content.db words: cada (150), cuánto (415), cultural (2650), nieto (2724), corporal (3462), braga (12546), jaqueca (12199), zapatería (13001), retirado (13599)`

#### WORD-25 · Low · Glosses that are dictionary notes, broken or misspelt text rather than a meaning

pedo "fart; lie or joke, see puro pedo"; quejar "to complain, see quejarse"; mestizo "of mixed" ("race" cut off) …  
**Second check:** Small points. For mestizo the source reads 'of mixed, Spanish and Native American heritage' and was cut at the comma, so what is missing is 'heritage', not 'race'.  
**Fix:** glosses.tsv rows for these; let the build fail or report on "see X", "form of", "pejorative of", a final "…" and a verb gloss without "to".  
`content.db words.gloss_en: pedo 4419, insinuar 4871, delatar 5210, vencedor 6774, quejar 7238, mestizo 8761 …`, `docs/STATUS.md:336-337`

#### WORD-26 · Low · 19 words are defined only as 'Grafía alternativa de…' or 'Grafía anticuada de…', among them tejano, whose headword spellings.tsv chose on purpose

The filter for definitions that merely point at another word does not know 'Grafía'. marketing (3740), consciencia (4273), ferry, spa, hockey, aquél, curry, spoiler, graffiti, catering …  
**Second check:** One location is wrong: spellings.tsv:18 is cactus/cacto. The promoted ferry/ferri is line 15, and tejano/texano is line 40. ferry, like tejano, was therefore promoted on purpose and is then defined by the spelling it replaced.  
**Fix:** Add 'grafía ' to POINTERS and write rows for ferry, tejano, marketing, pañuelo and horquilla.  
`crates/tilde-pipeline/curation/spellings.tsv:40, 18`, `crates/tilde-pipeline/src/definiciones.rs:73-84`

#### WORD-27 · Low · 66 uncurated definitions contain the very word they define, starting with ángulo (rank 2327) and estándar (2730)

Only the curated file is held to the rule that a definition never has its own word.  
**Fix:** Skip a sense whose text has the headword when another exists, or give these words a row; '-' falls back to English.  
`crates/tilde-pipeline/curation/definiciones.tsv:1-10`, `crates/tilde-pipeline/src/definiciones.rs:144-175`

#### WORD-28 · Low · Synonyms that only share an ambiguous English word: ventilador = abanico, cerradura = candado, reflejar = reflexionar, contratar = contraer

Pairs shown in Explorar that a learner should not swap, with the shared English: ventilador-abanico (fan), cerradura-candado (lock), reflejar-reflexionar (to reflect) …  
**Second check:** mirada is not linked to face (rostro and cara are), and bad_synonyms.tsv already blocks 218 pairs, not 170.  
**Fix:** Add the pairs to bad_synonyms.tsv; removing the junk headwords clears the second group.  
`content.db synonyms`, `crates/tilde-pipeline/src/lexicon.rs:1172-1262` +1 · *already noted in the docs*

#### WORD-29 · Low · freír and imprimir show only the participles freído and imprimido

Both verbs have two correct participles. The table keeps the first Wiktionary lists and has room for one, so "he frito" and "he impreso", the usual forms in Spain, are missing. frito and impreso are stored for these verbs only as untagged spellings.  
**Second check:** freír is right: "frito" is the usual participle everywhere and is missing. For imprimir the claim is overstated: imprimido and impreso are both normal in compound tenses in Spain, and it is America that clearly prefers impreso.  
**Fix:** Prefer frito and impreso through a small override file, or show both.  
`content.db conjugations: freír (r3099) participio freído, imprimir (r3239) participio imprimido`, `crates/tilde-pipeline/src/lexicon.rs:1323`

#### WORD-30 · Low · 263 words have no pronunciation, among them "y", tecnología and navidad

Wiktionary has no sound section for most of them, and "y" is lost because its /i/ has the note "preconsonantal".  
**Fix:** Fill the gap for non-loanwords by rule, and accept the note "preconsonantal".  
`content.db words.ipa IS NULL: y 7, tecnología 1045, navidad 1150, quiénes 1822, supervivencia 3363, formulario 3468, furgoneta 4174, papás 4442, chiquillo 5166, periodismo 5503, financiación 5665`, `crates/tilde-pipeline/src/lexicon.rs:1009-1026`

#### WORD-31 · Low · Curated definitions describe another sense or part of speech than the card's gloss and article (orden, tercera, blanco, interior, conocedor, subtítulo)

orden (rank 464) is taught as 'la orden' but defined as 'Organización de cosas de acuerdo con una secuencia' …  
**Second check:** All six rows read as quoted, but the title fits only four of them. orden: 'la orden' is defined with the sense of 'el orden'. tercera: glossed 'third (feminine)', defined as third gear. interior and conocedor: nouns with an article, defined like adjectives.  
**Fix:** Rewrite these six rows, for example orden: 'Mandato que hay que obedecer'; blanco: 'Del color de la nieve o de la leche'.  
`crates/tilde-pipeline/curation/definiciones.tsv:421, 456, 1597 …`

#### WORD-32 · Low · english_forms.tsv has no afraid, hot, true, elves or gentlemen, so the most natural examples of miedo, calor and verdad count as not showing the word

The file's section for adjectives English uses where Spanish has a noun covers luck/lucky and hunger/hungry, but not fear/afraid, heat/hot or truth/true.  
**Second check:** The effect is stronger than 'shown last'. In sessions, reading.rs `examples` uses quality-1 sentences only when the player can read no quality-0 one, and `could_meet` ignores them altogether.  
**Fix:** Add the rows: fear/afraid, heat/hot, truth/true and the five plurals.  
`crates/tilde-pipeline/curation/english_forms.tsv:335-363, 365-393`

#### WORD-33 · Low · Obsolete, archaic and rare words are taught like any other when they have no current sense

`primary` tries again with allow_marginal=true when no plain sense exists, and the word then goes out as an ordinary one: there is no field or flag for "obsolete".  
**Fix:** Skip a word whose only senses are obsolete or archaic when ranking (treat it as uncounted), or store a register value that TEACHABLE excludes.  
`crates/tilde-pipeline/src/lexicon.rs:1406-1420`, `content.db words: ojalar (9008), humar (10772), della (11137), agir (11864), principar (11911), carminar (12872) …`

#### WORD-34 · Low · first_sentence cuts definitions at abbreviations: "…la ciudad de Nueva York, en EE"

A full stop, a space and a capital are taken for the end of a sentence, so "EE. UU." and "a. C." / "d. C." end the definition. No "…" marks the cut.  
**Fix:** Do not split after a token of one or two letters or a doubled capital abbreviation (EE., UU., a., d., C.).  
`crates/tilde-pipeline/src/definiciones.rs:370-380`, `content.db gloss_es of neoyorquino (11046), fariseo (10253)`

#### WORD-35 · Low · Misspellings, English and archaic words are shown as synonyms of common words: porque = car, éxito = hit, perfecto = perfect, carácter = caracter

`synonyms_of` accepts any word of the list without a region or register flag.  
**Second check:** The wrong synonyms are real, but many of the 36 rows are good ones. Leaving out all uncounted words not in inflections.txt would also drop residir/morar, estafar/timar, barril/cuba and rebaño/grey.  
**Fix:** Leave uncounted words out of `taught` in synonyms_of unless they are listed in inflections.txt too.  
`crates/tilde-pipeline/src/lexicon.rs:1211-1262`, `content.db synonyms of pero (27), porque (55), sino (337), cara (367), perfecto (394), negocio (458), éxito (745), rostro (1428), carácter (1892), rebaño (5677)`

#### WORD-36 · Low · Labels on a noun's second gender mark all its senses "uncommon", which drops "apocalipsis" from the dictionary and strips others of synonyms and examples

In kaikki's data a head such as "m,f&lt;l:nonstandard,uncommon>" puts the tags nonstandard and uncommon on every sense.  
**Fix:** Ignore uncommon, nonstandard, archaic and rare on a sense when the same label stands in the head template's gender argument.  
`crates/tilde-pipeline/src/lexicon.rs:391-394, 560-568, 871-875`, `content.db words: fin (310), presidente (544), web (1445), pijama (5474), selfie (10322); missing: apocalipsis`

#### WORD-37 · Low · Words among the 12,000 commonest disappear without a line in the build report when no gloss survives (tv, islam, led), some taking an adjective's count with them (deportiva, chula)

A ranked lemma with no usable gloss is filtered out in silence.  
**Fix:** Print the ranked lemmas without a gloss, commonest first.  
`crates/tilde-pipeline/src/main.rs:187-206`, `crates/tilde-pipeline/src/lexicon.rs:1541-1551, 1672-1685` +1

#### WORD-38 · Low · Plural and feminine possessives are separate words only when Wiktionary happens to repeat the meaning, and "nuestras" is glossed "ours"

A closed-class form becomes a word when one of its entries has a colon or quoted meaning ("feminine plural of nuestro: ours"), and stays a form otherwise.  
**Fix:** Fold gendered and plural forms of possessives and demonstratives into their lemma, or curate them all.  
`crates/tilde-pipeline/src/lexicon.rs:488-498`, `content.db words: nuestras (434), mías (4004), tuyos (4017), suyas (5122), tuyas (5243), esos (219), estos (157), cuyos (5031), cuyas (5993), ciertas (1836)`

#### WORD-39 · Low · Garbled, vandalised, circular or meta Spanish definitions

Garbage: dopamina "-CH-CH-NH)"; deliberadamente "De un modo sensual o patas, con plena conciencia o deliberación¹"; peculiaridad "calidad de peculiar el segunda cosa igual a y insistir la misma cosa que la otra persona…"; ordenanza "Conjunto" (cut off); relevante "Notable Por ejemplo: La analogía requiere un ejemplo...".  
**Second check:** Two details are wrong. (1) ordenanza is not cut off: 'Conjunto.' is the whole of Wikcionario's first sense, which is useless rather than truncated.  
**Fix:** In definiciones.rs reject definitions that contain the headword, begin "Grafía alternativa" or "Infinitivo de" …  
`content.db words.gloss_es: relevante 3402, definido 4161, deliberadamente 7101, ordenanza 7563, neuronal 7837, enérgico 8396, endeudar 8456, dopamina 9736, peculiaridad 10675, adueñar 11506`, `crates/tilde-pipeline/src/definiciones.rs`

#### WORD-40 · Low · English glosses past rank 5,000 that are wrong or miss the everyday Spanish sense

Wrong: apache 7967 "jaguarundi" -> Apache; legua 11562 "mile" -> league; ántrax 13240 "carbuncle" -> anthrax; graficar 11436 "to sign" -> to plot; caerle 13398 "to come here" …  
**Second check:** The list is real, but the 'Wrong' group mixes two cases.  
**Fix:** Add the rows to curation/glosses.tsv; prefer senses tagged Spain or colloquial-in-Spain when ordering.  
`content.db words.gloss_en, ranks 5160-13240`, `docs/STATUS.md:304-306` · *already noted in the docs*

#### WORD-41 · Low · About 40 verbs and other words that hardly exist are taught because accentless misspellings, plurals and names are counted for them (ojalar, victimar, seriar, elijar, barbar)

Verb and the form that feeds it: ojalar "to make buttonholes" <- "ojala" (ojalá); victimar "to murder someone" <- "victima(s)"; seriar <- "seria" (sería); paginar <- "pagina(s)" …  
**Second check:** The words and the kind of cause are right, but several stated feeders are wrong.  
**Fix:** Add them to exclude.txt, and let the report flag verbs whose infinitive is (nearly) absent from both counts while one form supplies almost all of them.  
`content.db words: orlar 6510, barbar 5722, victimar 7682, combar 7843, paginar 8272, barritar 8340, toar 8532, ferrar 8741, ojalar 9008, seriar 9126, moscar 10083, humar 10772, elijar 12877`, `crates/tilde-pipeline/curation/exclude.txt`

#### WORD-42 · Low · Conjugated forms and gerunds are taught as rare nouns (cierro, cuido, lloro, operando, cancela)

cierro "close, closing" (I close); cuido "care"; lloro "cry"; tardo adj "tardy"; percibo "receipt"; alquilo 13223 "alkyl"; tiemblo 13227 "weeping willow"; escapo 12284 "scape" …  
**Second check:** - nadando does not belong here: it is already in both inflections.txt and uncounted.txt, which is why it is at 13,553.  
**Fix:** Add these forms to curation/inflections.txt so that they count for their verb (or adjective).  
`content.db words: cierro 4239, monto 4995, cuido 6072, operando 6372, lloro 7051, remonta 7673, cancela 7921 …`, `crates/tilde-pipeline/curation/inflections.txt`

#### WORD-43 · Low · Names, English words and fragments are still headwords with absurd glosses (zelda = "link", god = "fire", liza = "battle")

Names: liza "battle, fight; list", zelda "link", cora "a territorial subdivision in al-Andalus", cisco "coaldust; culm", roque "rook", molinar 8950, momo 10973, pacheco 11061 "weedhead", della 11137 "of it", nuño 13149 "sisyrinchium", rene 13061 "kidney", sita 13288 "nuthatch", amador 12571.  
**Second check:** True for most of the list. Exceptions: - rolling and put are flagged latam, so they are never taught or offered as wrong answers.  
**Fix:** Move them to exclude.txt or uncounted.txt.  
`content.db words: can 3341, seo 6148, pos 6825, liza 7024, break 7478, rolling 7714, land 7827, god 8223, brother 8236 …`, `crates/tilde-pipeline/curation/exclude.txt`

#### WORD-44 · Low · IPA writes c/p/t at the end of a syllable as voiced: opción /obˈθjon/, actor /aɡˈtoɾ/, ritmo /ˈridmo/

Some 430 transcriptions follow English Wiktionary's convention of neutralising syllable-final stops: aceptar /aθebˈtaɾ/, perfecto /peɾˈfeɡto/, técnico /ˈteɡniko/, examen /eɡˈsamen/, étnico /ˈedniko/, fútbol /ˈfudbol/.  
**Second check:** The count is wrong: about 690 words are affected, not 430 (155 of them in the first 3,000).  
**Fix:** Rewrite coda ɡ, b, d to k, p, t from the spelling when the IPA is read in, and w̝ to w, or say what the convention is.  
`content.db words.ipa, about 430 rows`, `src/lib/components/rounds/NewWord.svelte:54-55` +1

#### WORD-45 · Low · Glosses padded with species names, technical oddities and obscure English instead of a second everyday meaning

Latin names: palomita "popcorn; Codonorchis lessonii; diving header", roble "Quercus robur", incienso "Myrocarpus frondosus", burrito "Aloysia polystachya", viudo "widower, widow; Sixalix atropurpurea", azulejo "Passerina cyanea", cascarón 11924, baza 11756 "Aviceda, cuckoo-hawk".  
**Fix:** Skip senses with a taxonomic name, a topic label (heraldry, football, botany) or no support in the translated sentences once one confirmed sense is found.  
`content.db words.gloss_en, e.g. túnel 2497, palomita 5553, roble 5375, incienso 7102, burrito 8124, viudo 9958, cigüeña 12215`

#### WORD-46 · Low · 38 curated definitions contain a form of the word they ask for, such as listar 'Poner en una lista' and facturar 'Hacer la factura de algo'

The header says a definition never holds the word it defines, because it is the prompt of rounds whose answer is that word. The test looks only for the headword itself.  
**Second check:** The count is right: 38 curated definitions contain another form of their headword, and none contains the headword itself. The stated impact is not.  
**Fix:** Reword the worst ones and extend the test to reject any form of the headword, with an allow list for nationalities.  
`crates/tilde-pipeline/curation/definiciones.tsv:3257, 3185, 3249 …`, `crates/tilde-pipeline/src/definiciones.rs:744-757`

#### WORD-47 · Low · A third of the reviewed definitions of the 500 commonest words use words a beginner cannot know

Definitions meant for learners use rare or grammatical vocabulary for the very first words: que 'Nexo gramatical...', pregunta 'Locución o enunciación que solicita del interlocutor...' …  
**Second check:** The counts are exact, but 'words a beginner cannot know' overstates what they measure. The test is a rank beyond 4,000 or a word missing from the list.  
**Fix:** Rewrite the definitions of the first few hundred words within the 2,000 commonest words, in the style of the rows written for Tilde further down the file.  
`crates/tilde-pipeline/curation/definiciones.tsv:19-520`

#### WORD-48 · Low · 157 reviewed definitions stop in mid-sentence with '…', some before the part that defines the word

The header says Wikcionario wordings that were cut short were rewritten.  
**Second check:** 157 of 3,246 rows do end in '…', but most stop at the end of a clause and read as a whole definition (cama, taza, toalla, domingo, verano, coma).  
**Fix:** Rewrite the rows as whole sentences and make the well-formedness test reject '…' at the end of a curated definition.  
`crates/tilde-pipeline/curation/definiciones.tsv:978, 1188, 1136 …`

#### WORD-49 · Low · The curated gloss of eventualmente includes 'eventually', the false friend that its own Spanish definition contradicts

In Spain eventualmente means possibly or occasionally, and the definition row says so ('De manera incierta o casual').  
**Fix:** Drop 'eventually' from the gloss and rebuild, so that those sentences are no longer confirmed examples.  
`crates/tilde-pipeline/curation/glosses.tsv:1653`, `crates/tilde-pipeline/curation/definiciones.tsv:3137`

#### WORD-50 · Low · A gloss that is the word itself with a capital letter is thrown away, so apache is taught as "jaguarundi", tao as "tau cross" and zumba as "bashing, beating"

entry_glosses skips a sense whose gloss equals the headword ignoring case, on the grounds that it is a name.  
**Second check:** The case rule alone explains only apache. For tao and zumba the capitalised sense is in a later entry, and the first entry (tau cross; bashing) would win even if it were accepted, so those two need rows in glosses.tsv.  
**Fix:** Accept such a gloss when it leads the entry, as is done for 'hotel', and add glosses.tsv rows.  
`crates/tilde-pipeline/src/lexicon.rs:1535-1551`, `content.db words apache 7967, tao 9261, zumba 12889`

#### WORD-51 · Low · Cards of pieza, plata, seguido and cierre teach a Latin-American sense without saying so

The hand-written glosses have 'room' for pieza, 'money' for plata, 'often' for seguido and 'zipper' first for cierre, without the label that auto and carro carry.  
**Second check:** Only pieza, plata and seguido have hand-written glosses. The gloss of cierre is automatic: Wiktionary lists 'shutting, closing' first and the pipeline's translation evidence moved 'zipper' to the front, so cierre needs a new row in glosses.tsv.  
**Fix:** Drop these senses or label them '(Latin America)', and put 'closing, shutting' first for cierre.  
`crates/tilde-pipeline/curation/glosses.tsv:152, 198, 1087`

#### WORD-52 · Low · 'hincha' (fan) and 'canalla' (scoundrel) are shown as 'la' only, the gender of another meaning

Both are glossed and defined as a person, who can be el or la, but carry the gender of the entry for hatred and for rabble.  
**Fix:** Add 'hincha mf' and 'canalla mf' to genders.tsv.  
`crates/tilde-pipeline/curation/genders.tsv:7-47`, `crates/tilde-pipeline/src/lexicon.rs:1062-1078`

#### Info: harmless today

- **WORD-53** Senses marked as Spain's own get no priority: cromo "chromium", cocido "cooked", matrícula without "number plate". *Fix:* In join_glosses let a plain sense tagged Spain take the last of the three places when it would otherwise be cut. `crates/tilde-pipeline/src/lexicon.rs:387-393, 1594-1632`, `content.db words: matrícula (4577), cocido (4729), pipa (5359), canguro (8395), cromo (9619), pincho (7665)`
- **WORD-54** Typo 'fetuss' in english_forms.tsv: the plural 'fetuses' is never matched for foetus. *Fix:* Change 'fetuss' to 'fetuses'. `crates/tilde-pipeline/curation/english_forms.tsv:444`
- **WORD-55** Seven curated definitions write 'etc' without its full stop, five of them because the format forbids a final stop. *Fix:* End these with 'y otros' or 'y cosas así', or let the test accept 'etc.'. `crates/tilde-pipeline/curation/definiciones.tsv:1641, 1782, 1794 …`
- **WORD-56** Wording slips in curated definitions: American words the app itself never teaches, 'hombre' for human beings, bread wheat for pasta. *Fix:* Reword the five rows. `crates/tilde-pipeline/curation/definiciones.tsv:370, 584, 854 …`
- **WORD-57** Plain plurals and feminines are still introduced as separate words with their base word's meaning. *Fix:* List them in inflections.txt, or say in its header why determiners are the exception. `crates/tilde-pipeline/curation/inflections.txt:1-10`, `crates/tilde-pipeline/curation/glosses.tsv:1269, 50`

## Word database: sentences and set phrases

#### SENT-01 · High · Sexual, hateful and violent sentences are served as ordinary examples, one of them sexual and about a child

- **Where:** `crates/tilde-pipeline/src/sentences.rs:518-526, 736-758`, `crates/tilde-pipeline/curation/bad_sentences.txt:1-37`, `content.db sentences 49115, 73554, 33123, 6087, 68389, 57711, 43444, 28149, 30160, 32884, 56206, 32788, 57044, 26618-26620, 45661, 59103, 71014, 24085, 5403, 11260, 11355, 34262, 38574, 73575, 73862`
- **Problem:** Nothing screens the sentences by content. The only filter looks for Spanish words flagged vulgar and just sorts those sentences last; the English side and the topic are never checked, and only 16 sentences are blocklisted. So sentences with a sexual act by a child (49115), a call to kill gay people (73554), a wish that somebody is raped (33123), the slogan of the Nazi camps (6087), a sexual assault by a parent (68389), explicit sex, suicide, and polemics about abortion, wars and named politicians are in the database, on Explorar cards and in sessions. Some are the first example of a taught word: 33123 (violación), 6087 (liberar), 43444 (aborto), 57711 (abortar), 28149 (perra), 11260 (pecho), 34262 (bendito, its only good example). Set-phrase gaps draw on them too: «en público» can use 49115, and «tener sexo» has only two explicit sentences to choose from. About 30 clean Spanish sentences have an obscene English translation, as in 24085 and 5403.
- **Effect:** A learner of any age meets these at random, with nothing to skip or report them by. The word database is also published as a public download.
- **Shown by:** Read in the database and seen through the running server: word_detail returned 33123 first for violación and 6087 first for liberar; the gap questions for «tener sexo» used the explicit pair in all four generated rounds. The code has no other filter than `unsuitable` in sentences.rs and curation/bad_sentences.txt.
- **Second check:** "First example" means the first on the word's Explorar card. In sessions the example is drawn at random among readable ones of the right length, so there these turn up by chance.
- **Fix:** Put the listed ids in bad_sentences.txt now, 49115 first, and publish a new content.db. Then add a reject list to `pick` that looks at both the Spanish and the English (slurs, sex acts, rape, suicide, obscenities, named politicians and wars) and drops the pair instead of sorting it last. Apply the list to phrase examples as well (see the entry on blocked sentences coming back as phrase examples).

#### SENT-02 · Medium · 84 sentences written with vos forms are still in the database, and 46 of them are served in sessions

- **Where:** `crates/tilde-app/src/reading.rs:643, 622`, `crates/tilde-pipeline/src/sentences.rs:533`, `crates/tilde-pipeline/src/lexicon.rs:1144`, `docs/STATUS.md:28` +2
- **Problem:** The docs say pairs with vos forms are left out. The build knows only the bare vos cells (tenés, sos). A vos command with a pronoun gets through (Quedate, Contame, Decime, Ponete, Dejame, Mandame), and so do "Dejá" (listed as a spelling of dejado) and "Salí de acá" (read as a preterite). The app then accepts them: reading.rs says "contame" is a form Spain doesn't use and returns None, but its rule for "sentaos" (add a d) turns conta- into the vosotros command contad, so it is read as an ordinary imperative.
- **Effect:** A course of the Spanish of Spain shows and dictates Rioplatense commands as normal Spanish.
- **Shown by:** Regex over all sentences for unaccented command+pronoun, read by hand: 84 sentences.
- **Second check:** Real, and the count is right. The cause in reading.rs and the fix for it are only half the story. - The "+d" rule explains contame, decime, ponete, haceme and seguilo. - Quedate, Dejame, Avisame, Mirate, Perdoname, Matalo, Fijate and the like get in another way.
- **Fix:** In the build, treat a token as voseo when it is &lt;vos command without accent> + pronoun and not a tú, usted or vosotros form. In reading.rs apply the "+d" rule only to the pronoun "os".

#### SENT-03 · Medium · Some translations say the opposite of the Spanish or something else entirely

- **Where:** `content.db sentences 7277, 7278, 8871, 12479, 35184, 55949, 59271, 43834, 46958, 43203, 65940`
- **Problem:** "Les alegra verte. / veros. = They aren't happy to see you."; "Tengo dinero a montones. = I don't have tons of money."; "No me convence. = I'm convinced."; "Este es el portátil que suelo usar. = This isn't the laptop that I usually use."; "No valió la pena que Lander hiciera... = It is worth noting that Lander made..."; "Cada sábado... = Every Sunday..."; "Ella amarró sus zapatos. = He tied his shoes."; "Tom está chantajeando a Mary. = Tom was blackmailing Mary."; "Mi salario es mensual." has the Spanish as its English.
- **Effect:** The app shows the English to settle which answer a gap wants, so a player is misled in cloze, build and write rounds and in Explorar.
- **Shown by:** Scans for a negation, number, weekday, pronoun or tense present in only one of the two languages, with every hit read by hand.
- **Same root, also seen as:** Pairs whose English says something else, often the opposite, are used as examples; Example sentence 716 has a wrong translation: 'Ahora le llamo.' = 'I see him now.'
- **Fix:** Blocklist these ids, and add the negation, weekday and identical-text checks to the build report so new source data is screened.

#### SENT-04 · Medium · About 600 sentences use Latin-American words or grammar as the norm, and they are the first example of 58 words

- **Where:** `content.db sentences 2791 (ganar r260), 5640 (auto r528), 5873 (profundo r931), 5945 (piso r903), 6057 (pieza r737) …`
- **Problem:** Only sentences containing a word flagged latam are pushed back. Usages that differ from Spain without such a flag are not: auto and carro, celular, computadora, manejar (drive), jugo, papas, boleto, apurarse, enojado, "¿Cuál equipo ganará?", "¿Qué tan profundo?", "¿Vas seguido allí?", "Recién me levanto", "Encera el piso", "Tengo presión alta", "Has ganado muchas competencias", "Anda a la sala".
- **Effect:** Learners of Castilian are taught, with nothing to warn them, wording that is marked in Spain.
- **Shown by:** A regex for 25 clear markers finds 603 of 73,889 sentences, first example for 58 words, 11 of them in the first 2,600.
- **Second check:** Real, with these corrections. - "computadora" does not belong in the list. It is flagged latam, and its 35 sentences are numbered last (from id 73342). The unflagged words are computador, celular, auto, carro, jugo, boleto, anteojos, refrigerador and the grammar patterns. - "Nothing to warn them" is wrong for auto and carro.
- **Fix:** Extend the "untaught" rule to a curated list of markers (words, qué tan, cuál + noun, recién + verb) so those pairs are numbered last, and blocklist the first examples listed here.

#### SENT-05 · Medium · About 18 set phrases have an example that is ungrammatical, mistyped, or does not show the phrase

- **Where:** `content.db phrases 91, 93, 257, 303, 377, 426, 461, 494, 548, 601, 646, 706, 725, 760, 843, 994, 1020, 1047, 1071`
- **Problem:** Wrong Spanish: dar de comer "¡No da de comer al trol!" (No des); mucho gusto "¡Mucho gusto conocerte!" (en conocerte); muela del juicio "Me duela la muela" (duele); eclipse lunar "Habrá en eclipse" (un); sacar lo mejor de "Tendremos que que"; dióxido de carbono "El dióxido... se le llama" (Al); delante de "delante de mi" (mí); hecho a mano "es hecho a mano" (está); en definitiva "la conferencia fue un suceso = a success" (éxito); hacia atrás "Tienes todo hacia atrás = You have it all backwards" (al revés); en cambio for "instead" in a suggestion.
- **Effect:** The example is on the phrase's card and is the first sentence used for its rounds, so learners copy the errors.
- **Shown by:** Read all 1,134 phrases with gloss and example and checked these against NOT_ASKED in phrases.rs: all of them are asked about.
- **Second check:** The examples are bad, but two statements are wrong. - The example is not "the first sentence used for its rounds". sentence_of in session/phrases.rs orders all uses by length with a shuffle, so the example is one candidate. It is always used only for the 9 phrases that have no other.
- **Fix:** Block these examples (after fixing the blocklist for phrases) so the next best sentence is taken, and let bad_phrases.txt pin an example by hand.

#### SENT-06 · Medium · First examples of common words are mistranslated, not good Spanish, or show another word or meaning

- **Where:** `content.db sentences 645 (día r71), 4095 (quitar r308), 4176 (real r399), 4609 (servir r359), 7383 (detrás r564) …`
- **Problem:** Examples: "La comida está servida. = Breakfast is served."; "Está detrás de él. = I'm behind him."; "Ellos evitaron pelear. = They refused to fight."; "¡Qué pesado eres! = How heavy you are!" (it means what a pain you are); "Efectivamente, lo maté. = Effectively, I killed him."; "Elige tu carácter. = Choose your character." (personaje); "Perdí mi clave. = I lost my key."; "Aplica por escrito. = Apply in writing." marcar is shown with "Marco tiene mi libro. = Mark has my book.", where Marco is a name. pasada (a pass) is confirmed by "passed away". real (real; royal) is shown with a coin, "Me debes un real".
- **Effect:** Roughly 1 word in 100 among the first 2,700 is introduced with a sentence that teaches it wrongly, several of them classic false friends.
- **Shown by:** Read the first example of all teachable words of rank 1-2760 in the app's own order. Each listed link has quality 0.
- **Second check:** The 20 sentences are linked and mistranslated as listed. Corrections: - They are the first example on the Explorar card, not the sentence a word "is introduced with". Sessions choose among the readable examples by length and chance: día got "¿Sabes qué día es?", real "Su nombre real es Tom.", marcar "...marcaron el primer punto." pasada did get the bad one (18957).
- **Same root, also seen as:** The example 'Ni uno ni lo otro.' is not correct Spanish and is used as a question
- **Fix:** Add these to curation/bad_sentences.txt. Two rules remove whole classes: a token that is a form of the word only when capitalised and matches a first name confirms nothing, and "passed" before "away" is not "pass".

#### SENT-07 · Medium · Participles after haber/había/haya/habría are linked to the adjective, so 'dejado: sloppy, careless' is shown only in 'to have left'

- **Where:** `crates/tilde-pipeline/src/sentences.rs:357-374, 570-588`, `docs/ARCHITECTURE.md:968`, `content.db sentences 5620, 5621, 5687, 7055, 7209, 7806, 8011, 8503, 9399, 10312, 10356, 10375, 10459, 39710, 40265, 41238, 24762, 25842`
- **Problem:** BEFORE_PARTICIPLES lists 13 forms of haber. It leaves out había, haya and hubiera on purpose, because they can also mean 'there is'. It also leaves out forms that can mean nothing else before a participle: haberlo, haberme, haberte, haberse, habrás, hubieras, habrían, hubiéramos. After those, the token goes to the adjective that has the participle as its headword, and is marked quality 0. The comment and ARCHITECTURE say that after haber comes a participle.
- **Effect:** Cards, gaps and Explorar show adjectives such as dejado, visto, dicho and hecho in sentences where the word is the verb.
- **Shown by:** SQL over content.db: 297 such links, 232 of them quality 0.
- **Fix:** Add every unambiguous form of haber, including haber plus a pronoun. For había/haya/hubiera/habrá/habría, treat a following token in -o that is a participle as the verb, since 'hay hecho' does not occur.

#### SENT-08 · Low · A zero-width space makes one dictation impossible to get right

"Déjame ayudarte con ese paquete pesado." has U+200B before the full stop. norm() removes punctuation and symbols but not format characters, so the answer keeps an invisible character that nobody can type.  
**Second check:** Only 18788 can be a dictation: 35439 and 48327 are 49 and 50 characters long. The round counts as a miss, but wroteWord() still finds dejar, paquete and ese, so those words keep a right grade; only pesado is marked wrong.  
**Fix:** Strip U+200B-U+200F, U+FEFF and U+00AD from both languages in the pipeline, and also remove \p{Cf} in norm().  
`content.db sentence 18788 (also 35439, 48327; 31027 in the English)`, `src/lib/grading.ts:18` +1

#### SENT-09 · Low · Everyday phrases are missing from the phrase list: de nada, buenas noches, de acuerdo, qué tal, tener que

The list has buenos días, buenas tardes, hasta luego and por favor, but not de nada, buenas noches, hasta mañana, qué tal, de acuerdo, muchas gracias, tener que, hacer falta, tener hambre or hacer caso.  
**Second check:** All ten are absent from `phrases`, but not all are unfindable. Searching 'de acuerdo' shows 'acuerdo: agreement (de acuerdo: agreed, OK)', and 'tener hambre' shows 'hambre: hunger; to be hungry (tener hambre)'.  
**Fix:** Add a curated list of phrases that must be present, and have the build report the ones that were dropped.  
`content.db table phrases`

#### SENT-10 · Low · A few phrases still asked about have a gloss that is wrong or too narrow, or are not said in Spain

al azar is glossed "random" (at random); ahora bien "now then" (it mostly means however, that said); abuelo paterno "grandfather", while abuelo materno is "maternal grandfather"; buena gente "good person" with an example about good people.  
**Second check:** Four of the seven hold as faults: "ahora bien" (now then) is the one where a right understanding can be marked wrong, abuelo paterno is too broad, and dar vuelta and sala de emergencias are American.  
**Also:** Several set phrases are taught with a wrong or partial meaning, or are not Spain's, and are missing from NOT_ASKED  
**Fix:** Correct the four glosses in the build and add the three American phrases to NOT_ASKED or bad_phrases.txt.  
`content.db phrases 308 (al azar), 324 (dar vuelta), 348 (tener sexo), 620 (buena gente), 800 (ahora bien), 947 (abuelo paterno), 1105 (sala de emergencias)`, `crates/tilde-app/src/phrases.rs:12`

#### SENT-11 · Low · Phrases are filed under words they do not contain: "a veces" under avezar, "morir de sed" under ser

The words of a phrase are looked up with linker.link(t, &[]), without the English, which returns every word the token could be.  
**Second check:** The wrong links are real, but the last claim is imprecise: "morir de sed" opens for a player who has met ser, morir and de and has the imperative open ("sed" is read as the vosotros command of ser).  
**Also:** Phrases are listed on the cards of unrelated verbs: 'a veces' under avezar, 'guerra fría' under freír  
**Fix:** Link with the phrase's gloss or example as English, and where several readings remain keep the commonest one of a fitting part of speech.  
`crates/tilde-pipeline/src/phrases.rs:159`, `content.db phrase_words`

#### SENT-12 · Low · Sentences blocked in bad_sentences.txt come back as the examples of set phrases

phrases::pick gets the list of blocked phrases but not that of blocked sentences, and chooses an example from all pairs.  
**Fix:** Filter `pairs` by the blocklist once, before both sentences::pick and phrases::pick, and add a test with a blocked sentence that contains a phrase.  
`crates/tilde-pipeline/src/main.rs:365`, `crates/tilde-pipeline/src/phrases.rs:47` +2

#### SENT-13 · Low · About 135 sentences are misspelled, some of them the first example of a common word

105 sentences have a word with a missing or wrong accent (facil, reir, adios, increible, maiz, verguenza, historicamente, usásteis, estabá, ésto).  
**Second check:** The counts of the sentences that sessions really use are too low: 24 sentences (not 13) start with 'El' for 'Él' (6743, 8756, 16897, 17604, 20656 …  
**Fix:** Drop a pair at build time when a token is unknown but its accent-folded form is known, and when "El" starts a sentence whose English starts with "He".  
`content.db sentences 8756 (retirar r805: "El tuvo"), 8689 (colocar r608: "Dime donde"), 13016 (aceite r1309: "Vacia") …`

#### SENT-14 · Low · Over 90 words are illustrated by a person's, place's or brand name spelled like them

"A Ron le gusta el surf. = Ron likes surfing." is the example for rum, "Viene de Ginebra. = He comes from Geneva." for gin, "A Rosario le encantará este plan." for rosary.  
**Fix:** Do not link a token that is capitalised in mid-sentence, or that appears capitalised in the English, to a lower-case headword.  
`content.db sentences 48777 (ron r3262), 27529 (trauma r3570, quality 0), 33562 (look r3990), 49770 (rosario r4506) …`

#### SENT-15 · Low · About 70 sentences lack final punctuation, an opening ¿ or ¡, or have a space before the full stop

41 end without punctuation, 13 are questions without ¿, 4 exclamations without ¡, 2 open one and never close it, 12 have a space before a mark, 2 start in lower case, 1 ends in two dots.  
**Second check:** Four of the twelve 'space before a mark' hits are a spaced ellipsis (' ...') and one is a game title ('Metroid Prime 3 : Corruption'), so about seven are real.  
**Fix:** Repair these mechanically in the build (trim, add the final stop, reject unbalanced ¿? and ¡!).  
`content.db sentences 9774 (velocidad r912), 26378 (fortalecer r3360), 26875 (letras r2371), 23575 (cuero r3052) …`

#### SENT-16 · Low · 91 sentences are about Tatoeba itself, and 18 words get one as their first example

"¿Para qué utilizas Tatoeba?", "Apoya a Tatoeba.", "Tatoeba es una comunidad.", "Bienvenido a Tatoeba, tequila, sexo y marihuana." are in-jokes of the source site.  
**Fix:** Number pairs that mention Tatoeba after all the others, like those with an untaught word.  
`content.db sentences 2823 (significar r318), 4072 (utilizar r324), 6595 (apoyar r785), 8945 (comunidad r913), 16866 (fan r1709), 22679 (contribuir r2972), 24610, 50113, 21532, 11804 (poseer r1722)`

#### SENT-17 · Low · One slang sentence makes all 257 uses of the name María unreadable; about 900 sentences are lost to names

`names_in` takes a token for a name only if it is never written in lowercase anywhere and is seen at least once in the middle of a sentence. "Esta maría es la hostia."  
**Second check:** Small number fixes: 257 is the count of tokens; there are 256 sentences, one of them the slang one.  
**Fix:** Judge each token where it stands: a capitalised token that the dictionary lacks is a name if it is mostly capitalised in the middle of sentences, or if the English translation has the same word.  
`crates/tilde-app/src/reading.rs:516-533`, `docs/STATUS.md:290-293`

#### SENT-18 · Low · "We found…" counts as the present, and "we now work" or "are we fighting?" as the past

`we_do_now` takes the word after "we" for a present if it heads some verb's gloss, and "found" does ("to found").  
**Second check:** The found/took half is already admitted in STATUS (a past let through as a present), though its reason, "loose translation", is wrong because these translations are exact.  
**Fix:** Leave irregular pasts (found, lay) out of `english_verbs`, look only at the "we" of the clause, add now, just and generally to the words skipped, and accept "are we", "do we" and "we'll".  
`crates/tilde-app/src/reading.rs:174-175, 199-233`

#### SENT-19 · Low · An unknown first word counts as a name, so sentences with a word nobody can look up are numbered among the easiest

`unknown_names` counts every capitalised token the dictionary lacks, including the first word of a sentence, which always has a capital.  
**Fix:** Count as names only tokens capitalised in the middle of a sentence (reuse `proper`), or first words that are seen capitalised in the middle of other sentences, as reading.rs `names_in` does.  
`crates/tilde-pipeline/src/sentences.rs:684-691, 790-805`, `content.db sentences 411, 498, 1546, 1569, 1870, 1992, 3017, 3162, 3239, 3893, 5775, 5945`

#### SENT-20 · Low · A headword loses its sentence to a verb because some other word of the English matches the verb's gloss

`choose` compares glosses with the whole English sentence, in any order.  
**Second check:** The 'reporte' cases have another cause: the noun is not in the word list, so reportar is the only reading. link_in rules it out after 'el' or 'mi', then falls back to it anyway (sentences.rs:583-586).  
**Fix:** Let a headword give way only when the token's context allows a verb: not after 'de', 'un', 'el día' or 'hacer(se)', and not after estar.  
`crates/tilde-pipeline/src/sentences.rs:602-634`, `content.db sentences 5483, 5489, 6822, 14398, 12691, 12709, 13990, 18079, 18200, 1433, 21050, 29048, 30396, 37058, 44015, 68577, 7724, 14692, 21882, 65222`

#### SENT-21 · Low · Gender and number variants of one sentence fill a word's dozen examples

Duplicates are detected by identical Spanish tokens only. Tatoeba has many sets that differ in one ending (tú/usted/vosotros/ustedes, -o/-a), all with the same English.  
**Fix:** In `pick`, let one English sentence count at most once or twice per word in the first pass, and use further variants only when a word is still short.  
`crates/tilde-pipeline/src/sentences.rs:748-758, 812-827`, `content.db sentences 34822-34829, 14089-14091, 5897, 5898, 6152`

#### SENT-22 · Low · 158 words have as their first example a sentence that is really about a commoner word

When the English shows no reading of a token, the build links every candidate with quality 1.  
**Second check:** The counts are right (1,393 of 11,453, and 158 that share the token with a commoner word), but "158 words ... really about a commoner word" is not.  
**Fix:** When no reading is shown, link only the commonest one, or drop quality-1 links whose token is also a form of a commoner word that has them.  
`content.db sentences 2450 (igualar r5164), 50639 (lance r5319), 1034 (velar r5864), 6068 (condicionar r6380) …`, `crates/tilde-app/src/content.rs:348`

#### SENT-23 · Low · Things done today are mostly told in the pretérito: 135 sentences against 69 in the perfecto that Tilde teaches

In Spain hoy, esta mañana, esta semana and todavía no go with the perfecto (¿Has venido solo hoy?, Todavía no he terminado).  
**Second check:** The proportion is about 134 to 81 (62 in 100). A few hits tell nothing done today ('Leí eso en la edición de hoy.', 'Pensé que hoy tenías el día libre.', 'la extra de esta mañana').  
**Fix:** Number these after the others in the build, so that the perfecto version comes first where there is one.  
`content.db sentences 1340 (first example of hoy r140), 1465, 1562, 5264, 11681 (lastimar r1862), 14625, 22247, 23315`

#### Info: harmless today

- **SENT-24** 2,056 teachable words have no usable example. Of 13,509 teachable words, 2,056 have no sentence of 15 to 140 characters. 26 of them are among the first 5,000, as STATUS says; it gives no figure for the rest. (Also: Beyond rank 5,000 more than a thousand teachable words have no example, and the docs give only the figure for the first 5,000.) *Fix:* Take the 26 commonest from Wiktionary's examples or write them by hand, and print the full count in the build report. `content.db words, e.g. inspector (r2726), vincular (r2925), milímetro (r3265), despido (r3585), fusión (r3912)` · *already noted in the docs*
- **SENT-25** A statement and a question with the same words count as one sentence, and only the first in the file is considered. *Fix:* Add to the key whether the sentence is a question, and among equal ones keep the pair with the most confirmed links. `crates/tilde-pipeline/src/sentences.rs:754-756`, `content.db sentences 7364, 24265, 11081, 13622`
- **SENT-26** The second pass forgets the examples a word already has, so 628 sentences are stored for nothing. *Fix:* Count all links of a picked sentence towards a second counter, and use that one in the second pass. `crates/tilde-pipeline/src/sentences.rs:8-9, 812-827`
- **SENT-27** 35 sentences are in the database twice, differing only in an accent. sentence_key folds case only, so spelling variants of one sentence both count towards a word's dozen: "Mandame un mensaje." and "Mándame un mensaje.", "Solo para adultos." and "Sólo para adultos.". *Fix:* Compare by accent-free words when picking, and keep the variant whose tokens are all known. `content.db sentence pairs 52/511, 292/374, 317/318, 3328/3488, 3931/3932, 5908/5909, 5945/6903, 6015/6150, 6246/6476 …`

## The lesson and the story

#### LES-01 · Medium · Verb tenses are opened and then tested by typing, but no screen that opens them ever shows how they are formed

- **Where:** `src/lib/tenses.ts:17-58`, `src/routes/grammar/+page.svelte:136-195`, `crates/tilde-app/src/session/conjugation.rs:110-140`, `crates/tilde-app/src/lessons.rs:48` +1
- **Problem:** A tense card in Gramática holds one line on when it is used and one example ('Ayer comí pan.'). After 'Abrir de todos modos', ordinary sessions ask the player to type forms such as 'él ___ (tener · pretérito)' with only the first letter as a hint. No ending, no irregular stem and no table is shown, and the card does not point to Explorar, the only place with conjugation tables. The engine has lessons that open a tense (`opens:`), but no lesson uses it, so the 'Leer su lección' button never appears for any of the 8 tenses.
- **Effect:** A learner who did not already know the tense meets it as a quiz and learns the endings only by failing. That is every beginner from about word 80 on.
- **Shown by:** Read TENSE_TEXTS, the grammar page, conjugation.rs `practice`/`round` and Conjugation.svelte. lessons_list on a running server returns one lesson with "opens": null.
- **Second check:** Three details. (1) The hint is the first letter plus one underscore per remaining letter, so the length is shown too. (2) 'Learns the endings only by failing' is too strong: once a tense is open, example sentences in it also appear on cards and in games ('No les dije nada', 'Lo dije sin pensarlo'), and the right form is shown after a miss.
- **Fix:** Give each tense card its forms (regular endings for -ar/-er/-ir and two or three irregulars), or at least a link to a model verb in Explorar. Then write the tense lessons that `opens:` was built for.

#### LES-02 · Low · Opening 'Subjuntivo' also lets in the imperfect subjunctive (dijeras, quisiera, hubiera), which no text mentions and no round practises

The key 'subjuntivo' covers two tables, 'subjuntivo presente' and 'subjuntivo imperfecto'.  
**Second check:** Small imprecision: Explorar does name it, since its conjugation table has a 'subjuntivo imperfecto' tab with the forms.  
**Fix:** Make the imperfect subjunctive a tense of its own, or mention it on the card with a second example ('Quería que comieras').  
`crates/tilde-app/src/tenses.rs:32-37`, `src/lib/tenses.ts:53-57` +1

#### LES-03 · Low · The twelve months are asked with 'el', and the learner is told to memorise 'el septiembre'

Months take no article in Spanish ('en septiembre', 'enero es frío'), unlike the days of the week. Tilde asks '¿«El» o «la»? ___ septiembre' and after a miss says 'Su final no dice nada.  
**Second check:** The advice to learn 'el &lt;month>' appears only for the five months that do not end in -o: abril, septiembre, octubre, noviembre and diciembre.  
**Fix:** Add the months, satanás and hércules to NOT_ASKED, and store no article for them in the database.  
`crates/tilde-app/src/session/articles.rs:22-36, 95-102`, `src/lib/articles.ts:45-50` +1

#### LES-04 · Low · Home and Gramática say 'Ya conoces todas sus palabras' of the lesson when over a quarter of its text is words the player has not met

`isReadable` only means that ten of the questions can be read. Yet the message is 'Ya conoces todas sus palabras' / 'You know all its words already', and on Home 'Ya conoces sus palabras.'  
**Second check:** The numbers are slightly high because the English words quoted in the lesson ('to be', 'How are you?') were counted as unknown Spanish.  
**Also:** Tilde says "Ya conoces todas sus palabras" of a lesson with 19 words the player has never met  
**Fix:** Say what is true ('Ya puedes leer sus preguntas'), or also count the words of the lesson text in `Reads::count`.  
`src/lib/lessons.ts:19-22, 46`, `src/routes/+page.svelte:200` +1

#### LES-05 · Low · When Home proposes the ser/estar lesson, only 10 of its 32 questions can be read, and none has cansado, abierto, roto or cerrado

The lesson becomes 'ready' at 135 words. The questions readable then are 3 for ser-que-es, 3 for estar-persona, 3 for ser-como-es and 1 for estar-cosa, so every run asks the same ten.  
**Second check:** Low rather than medium: nothing taught is wrong, there are just too few early questions. 'Every run asks the same ten' holds only just after the lesson becomes ready; by 160-175 words 13 to 15 questions are readable.  
**Fix:** Add questions with adjectives the learner has early, e.g. claro (word 81), seguro (150) and muerto ('Todo está claro.' is in the database).  
`crates/tilde-app/lessons/ser-estar.txt:216-265, 128-154`, `crates/tilde-app/src/session/grammar.rs:55-66, 79-99` +1

#### LES-06 · Low · The Subjuntivo card says it comes 'casi siempre después de «que»' and never mentions negative commands, its most frequent use without que

The card says: 'Para deseos, dudas y emociones, casi siempre después de «que»' / 'nearly always after “que”'.  
**Second check:** The omission is real, but the card is not 'a wrong rule'. It says 'Para deseos, dudas y emociones, casi siempre después de «que»', which is right for wishes, doubts and feelings.  
**Fix:** Say e.g. 'Para deseos, dudas y emociones (Quiero que comas), y para decir que no se haga algo (¡No comas!)'.  
`src/lib/tenses.ts:48-57`

#### LES-07 · Low · The lesson's reasons tie single adjectives to one verb ('«Fácil» y «difícil»… Por eso, ser'), which Tilde's own sentences contradict

The explanations read as rules about the word: '«Fácil» y «difícil» dicen cómo es una cosa. Por eso, ser'; '«Alto» y «bajo» dicen cómo es una persona.  
**Second check:** Only two of the four reasons are stated as general rules about the word that Tilde's sentences contradict: '«Fácil» y «difícil» dicen cómo es una cosa' and 'El color dice cómo es una cosa', and the contradicting sentences are few.  
**Fix:** Tie each reason to the sentence instead of the word ('Aquí «alto» dice cómo es tu padre').  
`crates/tilde-app/lessons/ser-estar.txt:191-192, 198-199, 205-206 …`

#### LES-08 · Low · The ser/estar lesson leaves out place, the first use of estar a learner needs, and nothing else in Tilde covers it

The text starts 'En español hay dos verbos para «to be»' and gives estar one use: 'cómo está'.  
**Second check:** The count of '¿Dónde está(n)…' is 198, not 208. 'Presenting itself as the rule for both verbs' is too strong: the title limits the lesson to 'qué es y cómo está' ('what something is, and how it is').  
**Fix:** Add a paragraph and a point for place ('Con estar decimos dónde está'), or end the text with 'Estar sirve también para decir dónde: eso viene en otra lección'.  
`crates/tilde-app/lessons/ser-estar.txt:4-29`, `README.md:37-40`

#### LES-09 · Low · 12 of the 32 reasons only repeat the answer ('«Cerrado»… dice cómo está…, no cómo es. Por eso, estar')

For solo, cansado, dormidos, ocupado, grande, importante, fácil, alto, inteligente, cerrado, abierta and vacía, the Spanish reason is 'X dice cómo está/es…, no cómo es/está.  
**Second check:** The twelve reasons do only assign the adjective to 'cómo es' or 'cómo está' without saying why it belongs there, and in Spanish that is close to circular.  
**Fix:** Name the difference, e.g. 'La ventana puede estar abierta o cerrada: es la misma ventana.  
`crates/tilde-app/lessons/ser-estar.txt:111, 132, 146 …`

#### LES-10 · Low · 'Su final no dice nada' is said of nouns whose ending is a better guide than the rules Tilde does teach (‑ón, ‑r, ‑ez)

Any noun outside the 11 listed endings gets 'Su final no dice nada'.  
**Fix:** Add 'ón' (m, but: la razón) and 'ez' (f, but: el pez, el ajedrez) to ENDINGS and RULES, and perhaps consonant + r.  
`src/lib/articles.ts:12-24, 45-50`, `crates/tilde-app/src/session/articles.rs:38-53`

#### LES-11 · Low · 'vuelve en tus sesiones, para no olvidarla' says that the lesson comes back so as not to forget itself

In 'Dentro de unos días vuelve en tus sesiones, para no olvidarla' the subject is the lesson, and 'para' + infinitive takes the same subject. Two subjects need 'para que' + subjunctive.  
**Second check:** It does not say that the lesson forgets itself. That would be 'olvidarse', and 'olvidarla' rules out the lesson as the one who forgets.  
**Fix:** '… vuelve en tus sesiones, para que no la olvides.'  
`src/lib/lessons.ts:63`, `src/routes/grammar/+page.svelte:17`

#### Info: harmless today

- **LES-12** A story in the pretérito and the imperfecto would say 'verbos en pretérito y imperfecto' instead of 'e imperfecto'. *Fix:* Use 'e' when the last name starts with 'i', and test with ['pretérito','imperfecto']. `src/lib/stories.ts:35-41`, `tests/stories.test.ts:62-68`
- **LES-13** The keyed answer to '¿Cómo es usted?' is 'What do you look like?', though the lesson teaches '¿Cómo es…?' as 'What is … like?'. *Fix:* Ask another sentence whose English has 'What is … like?', or add 'y también: ¿es divertida?' to the reason. `crates/tilde-app/lessons/ser-estar.txt:180-185, 23-24`
- **LES-14** Two of the three wrong answers in every ser/estar gap never agree with the subject, so each question is really a coin toss. *Fix:* Offer just the two real options, or two gaps at once ('Ana ___ alta y hoy ___ cansada'), so that a right answer means more. `crates/tilde-app/lessons/ser-estar.txt:32-265`
- **LES-15** The story's notes explain 'su' with «usted», a word its reader has not met and that no note explains. *Fix:* First note: 'your (polite: he calls her «usted», the formal "you")'. The later ones can stay short. `crates/tilde-app/stories/eres-tu-hijo.txt:36, 59, 117 …`
- **LES-16** No native speaker has read the lesson, the story or the explanations. All the teaching text was written by one Claude and checked by another, against two published grammars that the docs do not name. *Fix:* Have a Spanish teacher read lessons/, stories/, tenses.ts and articles.ts (about ten minutes of reading), and name the two grammars in ARCHITECTURE.md. `docs/STATUS.md:86-90, 121-123`, `crates/tilde-app/lessons/ser-estar.txt:1` +1 · *already noted in the docs*

## Web server and web delivery

#### SRV-01 · Medium · A host name in TILDE_ADDR works for the server but fails the health check, so every update is rolled back

- **Where:** `crates/tilde-server/src/main.rs:402-406`, `deploy/tilde-update:49, 51-60`, `docs/SERVER.md:248`
- **Problem:** `TcpListener::bind` resolves names, but `healthcheck()` parses the address as a `SocketAddr`, which takes only IP:port. With `TILDE_ADDR=localhost:8080`, a natural way to follow "let only the proxy reach Tilde's port", Tilde runs well while `tilde-server healthcheck` always fails. `tilde-update` uses that check to decide whether a new version started: it waits 60 s, marks the version bad and puts the old one back, for every version. A container with the same setting stays unhealthy.
- **Effect:** The server never updates again, and the phone is told that new versions don't start, which points at the wrong cause.
- **Shown by:** Server started with TILDE_ADDR=localhost:18645: log "Tilde abc is on http://localhost:18645" and curl on /healthz gave ok:true.
- **Fix:** Resolve the address in `healthcheck` with `ToSocketAddrs`, as the bind does, or refuse a host name at startup with a clear message. State the format in SERVER.md.

#### SRV-02 · Medium · The phone message about damaged progress or a failing backup is tried once and lost if ntfy isn't reachable at that moment

- **Where:** `crates/tilde-server/src/main.rs:373-379, 70-76`, `crates/tilde-server/src/ntfy.rs:69-79`, `deploy/tilde.service:6`, `docs/SERVER.md:156-158`
- **Problem:** `send_soon` tries once and never again. The damage message goes out during startup, and the unit waits only for `network.target`, not for the network to be up. After a power cut, when damage is likeliest, the network or the ntfy container may not be ready yet. The next start finds nothing wrong, so the player is never told. It is also lost if startup fails later (port taken), because the process exits while the thread is sending.
- **Effect:** The message is missed in the very situation it is for, and on a server without it the player gets no other notice that progress was replaced by an older backup.
- **Shown by:** lost.py. A: damaged file and nothing on the ntfy port: log "didn't reach ntfy: Connection refused"; second start with ntfy up: 0 messages.
- **Fix:** Retry with growing pauses for some hours, set `backup_failing` only once a message was accepted, keep an undelivered damage notice in a file for the next start, and use `After=network-online.target` with `Wants=`.

#### SRV-03 · Medium · In a browser nothing tells the player that damaged progress was replaced by an older backup or by an empty profile

- **Where:** `crates/tilde-server/src/main.rs:373-379`, `docs/ARCHITECTURE.md:1015`
- **Problem:** The desktop app shows a dialog when progress was set aside at a start. The server only prints to its log and, if ntfy is set up, messages the phone. ntfy is off by default. In the browser the player simply finds older progress, or the placement quiz of a new profile, with no word about the file that was kept or the backups that can be restored.
- **Effect:** A player without ntfy may start over or play on, not knowing that newer data was set aside.
- **Shown by:** No code in src/ mentions it: a search for dañad, set_aside, setAside and recovered over src/ and src-tauri/src finds only the desktop dialog (src-tauri/src/lib.rs:331-333).
- **Fix:** Keep the text of `set_aside_message` in the server's state until it has been seen, and show it in the browser as a dialog at the first page load.
- *already noted in the docs*

#### SRV-04 · Low · After 30 s the page reports a restore, reset or import as failed while it goes on and succeeds

The timeout only stops waiting; the request is neither cancelled nor looked at again.  
**Fix:** Use no timeout, or a long one, for backup_import, backup_restore, progress_reset and srt_import, or on a timeout say the result is unknown and reload.  
`src/lib/api.ts:44-78`, `src/routes/settings/+page.svelte:146-158` +1

#### SRV-05 · Low · One stalled client keeps the server from stopping until it is killed

Graceful shutdown waits for every request under way with no limit. A client that has sent half a request, or stopped reading an answer (a phone that lost its Wi-Fi in the middle), holds it for good.  
**Fix:** Give up on open connections about 5 s after the signal, or at once on a second one, and set `TimeoutStopSec=15` in the unit.  
`crates/tilde-server/src/main.rs:426-445, 498-501`, `deploy/tilde.service:11-26`

#### SRV-06 · Low · Failed commands and a full connection table leave no trace in the server's log

SERVER.md sends the owner to `journalctl -u tilde` to see "what it says", but a command that fails (progress not saved because the disk is full or the file is damaged, an import or export that fails) is only answered with 422 to the browser.  
**Fix:** In `command()`, print the command's name and the error for each 422 and 500, and log the original SQLite error in `user_error`.  
`crates/tilde-server/src/main.rs:240-247`, `crates/tilde-app/src/db.rs:385-392`

#### SRV-07 · Low · A long command blocks other requests and the health check, though ARCHITECTURE.md says it never does

"A slow command (speech, a large subtitle file, a backup) never blocks the window or other requests" holds for speech only.  
**Fix:** Correct the sentence. In `healthz`, use `try_lock` and answer "busy, but well" when the lock is taken, or ask through a read-only connection of its own.  
`docs/ARCHITECTURE.md:88-90`, `crates/tilde-server/src/main.rs:278-284` +1

#### SRV-08 · Low · ntfy: a redirect or any page that answers 200 counts as delivered

ureq follows a 301, 302 or 303 by asking for the new address with GET, without the message and without the token. If that answers 200, `send` returns Ok.  
**Fix:** Set `max_redirects(0)` and treat 3xx as an error that names the target.  
`crates/tilde-server/src/ntfy.rs:57-64`, `docs/SERVER.md:142-146`

#### SRV-09 · Low · The restart check for sessions depends on the clock: after it goes back, answers are lost silently

`first_session` is the wall clock at the start, and an older id counts as one from before the restart. The comment says ids start "above any that an earlier run gave out".  
**Fix:** Decide by whether the session is known, not by its number, or give each run a random part in the id.  
`crates/tilde-server/src/main.rs:62-66, 51-54, 185`

#### SRV-10 · Low · Nothing the server sends is compressed: 200 KB for the first page where 70 KB would do

There is no compression layer and there are no precompressed files, so JS, CSS and JSON go out raw even when the browser sends `Accept-Encoding: gzip, br`.  
**Second check:** Nothing is compressed, as stated, but base64 WAV does not shrink to about 40%: gzip leaves 50-54% of a single word and 61-68% of a sentence.  
**Fix:** Add tower-http's CompressionLayer (gzip and/or br, default predicate) around the router, or write .gz/.br files at build time and use ServeDir::precompressed_gzip()/precompressed_br().  
`crates/tilde-server/src/main.rs:299-302, 384-399`, `crates/tilde-server/Cargo.toml:18` +1

#### SRV-11 · Low · A mistyped or unknown argument starts a server instead of an error

Only `healthcheck` and `test-message` are looked for. Anything else, `--help`, `--version` or a typo such as `healthchek`, is ignored and starts a full server on 0.0.0.0:8080, creating `./data` in the current directory.  
**Fix:** Exit with 2 and a short usage text for any argument that isn't known, and answer `--help` and `--version`.  
`crates/tilde-server/src/main.rs:447-457`

#### SRV-12 · Low · A server that refuses to start tells only its log, though the phone is configured

When the word database can't be opened, the progress is from a newer Tilde, there is no room for the copy before an upgrade, or the port is taken, `fail()` prints and exits, although `phone` has already been read at that point. systemd then restarts it every 2 s without end.  
**Fix:** Send one message from `fail()` during startup, remembered in a file so that restarts don't repeat it.  
`crates/tilde-server/src/main.rs:369-372, 464-496`, `deploy/tilde.service:7-8, 23-24`

#### SRV-13 · Low · Wrong or incomplete ntfy settings are not mentioned at startup

SERVER.md says that an https address doesn't work for Tilde's own messages and that all three settings are needed, but the server doesn't check either.  
**Fix:** At startup print whether phone messages are on, and warn when only some of the settings are there, the scheme is https, or the address can't be parsed.  
`crates/tilde-server/src/ntfy.rs:34-45`, `crates/tilde-server/src/main.rs:453` +1

#### SRV-14 · Low · PlacementResult is both wire type and storage format: a new field in it would bring the placement quiz back

The stored placement is the JSON of the wire struct, read back with from_str(..).ok() and no serde defaults.  
**Second check:** True for a new required field only: serde reads a missing Option field as None, so adding one of those breaks nothing.  
**Fix:** Store the result in a struct of its own with #[serde(default)] on each field, or treat a value that can't be read as "done".  
`crates/tilde-app/src/lib.rs:954-958, 972-981`, `crates/tilde-core/src/types.rs:510-516`

#### SRV-15 · Low · An unknown or missing time zone silently means UTC, and nothing ever says which zone Tilde goes by

chrono falls back to UTC without a word when TZ names a zone it can't find.  
**Second check:** An unknown TZ falls back to the machine's own zone, and to UTC only if that is unset or UTC, as in the image.  
**Fix:** Print the zone and local time in the start message, warn when TZ is set but can't be loaded, install tzdata-legacy in the image, and have deploy/install warn when the machine is on UTC.  
`crates/tilde-server/src/main.rs:5-17, 490-502`, `Dockerfile:5-7, 48-51` +2

#### SRV-16 · Low · When the password changes while a page is open, the player gets 'Tilde ha fallado (401).' or a 500 page, never a mention of the password

The 401 body 'Tilde necesita la contraseña.' is plain text, but the client only understands a JSON string, so it falls back to 'Tilde ha fallado (401).'  
**Fix:** In httpInvoke handle 401 on its own: show 'Tilde necesita la contraseña' and reload the page so that the browser asks once for the document.  
`src/lib/api.ts:60-61`, `crates/tilde-server/src/main.rs:342-347`

#### SRV-17 · Low · The page is an empty dark screen until the scripts run, and stays that way if one of them fails to load

app.html has no loading text, no `<noscript>` and no handling for a failed entry import.  
**Fix:** Put a static '~' splash and a `<noscript>` line in app.html, plus a small script that shows 'No se ha podido cargar Tilde · Reintentar' if the app hasn't started after some seconds or a module fails to load.  
`src/app.html:14-16`

#### SRV-18 · Low · Tilde can't be served under a path such as https://home.example/tilde/, and SERVER.md doesn't say so

All addresses are absolute from the root (/_app/…, /api/…, the manifest's start_url, scope and icons, and every goto()).  
**Fix:** Add a sentence to SERVER.md: give Tilde a (sub)domain of its own, not a path.  
`docs/SERVER.md:205-210, 216-222`, `src/lib/api.ts:52, 265` +2

#### Info: harmless today

- **SRV-19** Any address that isn't a file answers 200 with the app, including robots.txt, favicon.ico and /healthz/. *Fix:* Fall back to index.html only for paths whose last part has no dot and that aren't under /api or /healthz, and answer 404 to the rest. `crates/tilde-server/src/main.rs:295-302, 397`
- **SRV-20** Empty settings are treated as unset for some variables and used as they are for others. *Fix:* Filter out empty values in `env_path` and for TILDE_ADDR too, so that the defaults apply. `crates/tilde-server/src/main.rs:360-362, 449, 461-462`
- **SRV-21** A "not modified" answer for a hashed piece says no-store. `cache_headers` marks a piece as kept for good only when the status is a success. *Fix:* Count 304 as well: `status.is_success() || status == StatusCode::NOT_MODIFIED`. `crates/tilde-server/src/main.rs:313-323`
- **SRV-22** The word "basic" in small letters is refused in the Authorization header. *Fix:* Split at the first space and compare the scheme with `eq_ignore_ascii_case`. `crates/tilde-server/src/main.rs:336`
- **SRV-23** backup_download looks up files on the async threads. `listed_backup` reads device.json and calls `canonicalize` and `is_file`. *Fix:* Do the lookup inside `spawn_blocking`, and stream the file with `ServeFile` or `ReaderStream`. `crates/tilde-server/src/main.rs:257-262, 200-204`
- **SRV-24** The two shells send different numbers for f32 fields, though SERVER.md says "the same JSON". *Fix:* Use f64 for these fields in types.rs. `crates/tilde-server/src/main.rs:90-101`, `docs/SERVER.md:272-273` +1
- **SRV-25** A negative limit means "everything" in word_search, "nothing" in phrase_search and 1 in sentences_list. *Fix:* Clamp all three in the same way, for example to 1..=200. `crates/tilde-app/src/content.rs:125-141`, `crates/tilde-app/src/lib.rs:1002-1004, 1210-1211`
- **SRV-26** watch_backups reads the error and updates its flag in two steps, so a parallel request can repeat or misreport the phone message. *Fix:* Do the comparison while holding the backup_error lock, or keep the 'told' flag inside BackupProblem. `crates/tilde-server/src/main.rs:70-76`
- **SRV-27** A URL with a path segment longer than 255 characters gets a 500 with an empty body. *Fix:* Map file-system errors from ServeDir to 404 with handle_error, or refuse over-long paths in a small middleware. `crates/tilde-server/src/main.rs:299-311`
- **SRV-28** Every build gets a timestamp as its version, so an update that changes nothing on screen still discards half the bundle. *Fix:* Set `version: { name: … }` from the commit, for example an environment variable that deploy/build fills from `git rev-parse HEAD` with a fallback for Docker. `svelte.config.js:11-15`, `deploy/build:9-10`
- **SRV-29** Icons, favicon and manifest are sent with no-store too, so they are downloaded again each time. *Fix:* Send `max-age=86400` for /icons/\*, /favicon.png and the manifest, and keep no-store for index.html, version.json and the API. `crates/tilde-server/src/main.rs:313-323`

## Installing and updating a server

#### DEP-01 · Medium · An update cut off while it waits for the new version leaves a mix of old code and new data, or a dead version for good, and later runs call it fine

- **Where:** `deploy/tilde-update:68-85, 123-152`, `docs/SERVER.md:89-100`
- **Problem:** Nothing on disk says that a switch is in progress. (1) A signal between `activate "$new"` and `trap - EXIT` (the 1 h service timeout, `systemctl stop tilde-update`, a shutdown, Ctrl-C by hand): the EXIT trap only re-activates the old files and runs `systemctl start tilde`. It doesn't stop the new process and doesn't put the progress copy back. The new process keeps running, and the next restart starts the OLD code on progress the new version may already have migrated, which it refuses. The next update then deletes the only good copy (`rm -rf before-update`) and copies the migrated file over it.
- **Effect:** Tilde stays down until a newer commit arrives or somebody repairs it by hand, the rollback copy can be destroyed, and the updater reports success every night.
- **Shown by:** Reproduced in a Debian 13 container with systemd 257 and the real scripts. Case 1: a version that sets user_version=99 and never answers; `systemctl stop tilde-update` during the wait gave current -> OLD while the new process still ran, live schema 99, copy schema 3.
- **Fix:** Write a marker (`switching OLD NEW`) before `activate "$new"` and remove it once the version is proven or rolled back. At the start of every run, if the marker exists, finish the rollback (stop, restore before-update, activate old). Make the trap do that same full rollback, and restore the files by renaming over the live ones instead of deleting first (lines 144-145).
- *open pull request 23 says it fixes this*

#### DEP-02 · Medium · With TILDE_DATA_DIR set as SERVER.md allows, an update copies nothing, and a rollback says "with your progress as it was" when the progress is gone

- **Where:** `deploy/tilde-update:22, 127-129, 144-151`, `docs/SERVER.md:240-250`
- **Problem:** The updater has DATA=/var/lib/tilde hard-coded, while docs/SERVER.md lists TILDE_DATA_DIR among the settings that go in /etc/tilde.env. With another directory, `find ... -exec cp` matches no file and succeeds, so before-update/ is empty. If the new version migrates or breaks the progress and then doesn't come up, nothing is restored, yet the script prints "Back on X, with your progress as it was" and the phone is told "tu progreso está a salvo".
- **Effect:** The rollback safety net is silently missing for anyone who moves the data directory. What is left is Tilde's own zip backups, if there are any.
- **Shown by:** Run in the systemd container with TILDE_DATA_DIR=/srv/tilde-data and a version that breaks tilde_user.db and exits (the case deploy/test.sh uses).
- **Fix:** Read the directory with `setting TILDE_DATA_DIR`, falling back to /var/lib/tilde, and fail before stopping Tilde if no tilde_user.db is found there. Otherwise take TILDE_DATA_DIR out of the /etc/tilde.env table.

#### DEP-03 · Low · The Docker image reports its version as "dev", though the server's documentation comment says the image sets the commit

main.rs documents TILDE_VERSION as "what /healthz says is running (the image sets the commit)".  
**Fix:** Add `ARG VERSION=dev` and `ENV TILDE_VERSION=$VERSION` to the Dockerfile, pass `--build-arg VERSION=$(git rev-parse HEAD)` in the documented command, and correct whichever text remains wrong.  
`crates/tilde-server/src/main.rs:13, 462`, `Dockerfile:59-64` +1

#### DEP-04 · Low · A development server keeps its player's progress in `data/`, the folder that also holds the pipeline's downloads

SERVER.md's command for working on the server sets no TILDE_DATA_DIR, so it uses `./data` under the repository root.  
**Fix:** Give the documented command `TILDE_DATA_DIR=.dev-data` (and ignore it), or change one of the two defaults.  
`crates/tilde-server/src/main.rs:458`, `crates/tilde-pipeline/src/main.rs:62` +1

#### DEP-05 · Low · With Podman the image's health check is dropped at build time

SERVER.md's section is 'With Docker or Podman, by hand', but `podman build` writes OCI-format images by default and that format has no HEALTHCHECK.  
**Fix:** Give the Podman command in SERVER.md with `--format docker`.  
`Dockerfile:68-69`, `docs/SERVER.md:170-184`

#### DEP-06 · Low · Folders mounted into the image other than a named volume on /data are not writable, and the user id is documented nowhere

The image runs as uid 1000, gid 999. A named volume on /data works. A bind mount of a root-owned host folder makes the server exit.  
**Fix:** Create /data/backups owned by tilde in the image, so a named volume mounted there takes that ownership, and state uid 1000 and gid 999 for bind mounts in SERVER.md.  
`Dockerfile:50-53`, `crates/tilde-server/src/main.rs:171-173` +1

#### DEP-07 · Low · Two updates at once are not prevented, and with a version that breaks the progress both restore a broken copy

There is no lock. systemd keeps its own unit single, but `tilde-update` by hand (which SERVER.md mentions) or a second run of `install` can overlap with the timer's run.  
**Fix:** Take `flock -n` on a file in /opt/tilde at the start of main, and say that an update is already running.  
`deploy/tilde-update:69-153`, `deploy/install:46` · *open pull request 23 says it fixes this*

#### DEP-08 · Low · A good version that failed because of the machine (a port busy for a moment) is never tried again, and SERVER.md doesn't say how to retry it

Any failure to answer in time writes the commit to /opt/tilde/bad-version: a port in use, a mistake in /etc/tilde.env, a slow or overloaded machine.  
**Fix:** Add `tilde-update retry` (or clear bad-version when run by hand) and name it in the "Staying on" message and in SERVER.md.  
`deploy/tilde-update:81-85, 141-149`, `docs/SERVER.md:98-100`

#### DEP-09 · Low · A power cut during the fetch or checkout can leave a git lock file that stops every later update

If the machine dies or git is killed outright while it holds .git/index.lock or .git/shallow.lock in /opt/tilde/src, every later `git checkout` or `git fetch` stops with "File exists".  
**Fix:** At the start, once the updater holds a lock of its own, delete \*.lock files in the clone's .git, or make a fresh shallow clone when a git command fails.  
`deploy/tilde-update:73, 88` · *open pull request 23 says it fixes this*

#### DEP-10 · Low · An interrupted first install is never finished: `install` says all is well while Tilde won't start at boot and never updates

The first install makes `current` first and enables tilde.service and the timer only after the health check.  
**Fix:** Enable the service and the timer in the "nothing new" branch as well, or make `current` count as installed only once both are enabled.  
`deploy/tilde-update:76-80, 107-121`, `deploy/install:8-9` · *open pull request 23 says it fixes this*

#### DEP-11 · Low · A version that answers once and then crashes passes as a good update, and a Tilde that is down with nothing new to install is never reported

`starts` returns at the first healthy answer. A version that dies seconds later is kept and announced as "Ya está funcionando".  
**Fix:** Require the version to stay healthy for a while (say 20 s with NRestarts unchanged).  
`deploy/tilde-update:47-56, 76-80, 220-232` · *open pull request 23 says it fixes this*

#### DEP-12 · Low · The "60 seconds to come up healthy" are 60 attempts: a version that hangs keeps Tilde down for over five minutes

The loop runs 60 times, and each round may wait 4 s for a server that accepts the connection and never answers, plus 1 s of sleep.  
**Fix:** Loop on `$SECONDS` against a deadline, as `is_up` already does.  
`deploy/tilde-update:23, 49-54`, `crates/tilde-server/src/main.rs:407-414`

#### DEP-13 · Low · "Didn't start. Its last words" shows the previous version's log and hides the health check's own error

`health` sends its error to /dev/null and the failure text is always "didn't start", even when the version started and only the check failed.  
**Fix:** Keep the last healthcheck error and print it ("started, but doesn't answer at ..."), limit journalctl to this start with the unit's InvocationID, and use setpriv in place of runuser for the polling.  
`deploy/tilde-update:45, 58-61, 27-30`

#### DEP-14 · Low · install's password prompt drops spaces at the ends, accepts bytes systemd refuses, and doesn't apply a password chosen later

(1) `read` without IFS= strips leading and trailing spaces without a word, so the password typed isn't the one that works.  
**Fix:** Use `IFS= read -r`, reject input that isn't valid UTF-8, and restart tilde whenever install wrote the file.  
`deploy/install:30-44`, `deploy/tilde-update:76-80`

#### DEP-15 · Low · SERVER.md says `NAME=value` without saying that systemd eats backslashes and quotes, so a password edited by hand can silently be another one

To change the password the docs send the owner to nano, with "one NAME=value on each line". systemd's file format removes unquoted backslashes and surrounding quotes, and has no comments after a value. install escapes the password for this; the docs don't mention that the owner has to.  
**Fix:** Say to put the value in double quotes with a backslash before \, ", $ and `, or add a `tilde-update password` command that reuses install's prompt.  
`docs/SERVER.md:83-84, 242-243`

#### DEP-16 · Low · TILDE_ADDR is documented as "where it listens", but ports below 1024 are refused and an empty value stops Tilde

`TILDE_ADDR=0.0.0.0:80`, a natural wish for a phone at home, fails because the unit runs as an ordinary user without CAP_NET_BIND_SERVICE; the docs don't say so.  
**Fix:** Add AmbientCapabilities=CAP_NET_BIND_SERVICE to the unit, or write in the table that the port must be 1024 or higher.  
`docs/SERVER.md:248`, `deploy/tilde.service:10-23` +1

#### DEP-17 · Low · SERVER.md doesn't say how to pause the updates or remove Tilde

"Looking after it" says how to update now, but not how to stop the nightly updates (`systemctl disable --now tilde-update.timer`), nor how to uninstall: units in /etc/systemd/system, /usr/local/sbin/tilde-update, /opt/tilde, /var/cache/tilde-build, /etc/tilde.env and two system users.  
**Fix:** Add a short "Pausing updates and removing Tilde" section, with how to go back to the release that is kept.  
`docs/SERVER.md:72-127`

#### DEP-18 · Low · Nobody is told when Tilde itself doesn't start or keeps dying

If the server can't start (word database missing, progress locked or unreadable, no room for the copy before an upgrade) it exits before sending anything, and systemd restarts it every 2 s for ever.  
**Fix:** In `tell` check is_up on the success path too, and send a (rate-limited) message from the server when open_state fails.  
`deploy/tilde-update:215-232`, `deploy/tilde.service:5-24` +2

#### DEP-19 · Low · The Dockerfile does not build with Ubuntu's docker.io as installed by default, nor with Debian 12's Podman/Buildah

SERVER.md says "With Docker or Podman" and gives a plain `docker build -t tilde .`.  
**Fix:** Say in SERVER.md that BuildKit (docker-buildx) or Podman 5 is needed.  
`Dockerfile:30-31, 68`, `docs/SERVER.md:170-181`

#### DEP-20 · Low · On a machine that is off at 05:00 the update runs soon after it is switched on, when the player is likely to play

The timer is at night 'because an update cuts off a session being played', but Persistent=true makes up for a missed night at the next boot, at most ten minutes later.  
**Fix:** Before switching, ask the server whether a round was answered in the last few minutes and wait if so.  
`deploy/tilde-update.timer:5-9`, `deploy/tilde-update:150-160` +1

#### Info: harmless today

- **DEP-21** What a killed run leaves behind is not swept at the next start, as the resilience table says, but only at one more than an hour later. *Fix:* The instance lock already proves that no other Tilde uses the data directory: when it is held, sweep that directory with no age limit. `docs/ARCHITECTURE.md:1032`, `crates/tilde-server/src/main.rs:478-486` +2
- **DEP-22** tilde.service has almost no sandboxing for a program that faces the network. *Fix:* Add those directives to tilde.service, and have deploy/test.sh keep checking speech and a backup under them. `deploy/tilde.service:10-23` · *open pull request 23 says it fixes this*
- **DEP-23** SERVER.md says a change to deploy/tilde-update works one update later, but the phone messages come from the new script at once. *Fix:* Correct the sentence, and say in the script that last-run and told must stay readable from one version to the next. `docs/SERVER.md:107-108`, `deploy/tilde-update:32-37` +1
- **DEP-24** The message about a new version lists at most ten titles and doesn't say that it left some out. *Fix:* Count the rest and add a last line such as "y 4 más / and 4 more". `deploy/tilde-update:186-203`, `docs/SERVER.md:152`
- **DEP-25** A crash loop restarts every 2 seconds without slowing down and fills the journal. *Fix:* Add RestartSteps=8 and RestartMaxDelaySec=5min (systemd 254 and later; Debian 13 has 257), which keeps trying but less often. `deploy/tilde.service:7-8, 22-23`
- **DEP-26** The build leaves things on the 8 GB disk that nothing removes: the replaced word database and npm's cache. *Fix:* In tilde-update, delete content.db.replaced and run `npm cache clean --force` after a successful build. `scripts/fetch-content-db.sh:43-46`, `deploy/tilde-update:99-101` +1
- **DEP-27** A clone made under a strict umask (077) makes install fail with a bare "cannot change directory". *Fix:* Add `chmod 755 "$ROOT"` to install, before the first runuser. `deploy/install:12-28`, `docs/SERVER.md:45-46`
- **DEP-28** Run by a user who isn't root, `tilde-update test-message` says a setting is missing when it only couldn't read the file. *Fix:* Add the same `[ "$(id -u)" = 0 ]` check that install has. `deploy/tilde-update:39, 256-272`

## Desktop app and packages

#### DESK-01 · High · On Ubuntu, `apt upgrade` replaces the installed Tilde .deb with an unrelated text editor also called `tilde`

- **Where:** `src-tauri/tauri.conf.json:3`, `src-tauri/Cargo.toml:2`, `README.md:101-102`
- **Problem:** The bundler derives the Debian package name from the product name (`tilde`) and installs /usr/bin/tilde. Ubuntu (universe) and Debian 12 ship another package named `tilde`, a terminal text editor, at version 1.1.2. That is higher than 0.1.0, so apt treats it as an upgrade of the Spanish trainer. The next `apt upgrade` removes the app, its dictionary and its menu entry, and installs the editor.
- **Effect:** Anyone who installs the .deb on Ubuntu or Debian 12 loses the app on a routine system upgrade, with no explanation. Progress in ~/.local/share is untouched, but the app is gone.
- **Shown by:** Built the .deb with `tauri bundle --debug --bundles deb`: Package: tilde, Version: 0.1.0. In an ubuntu:24.04 container, after `apt install ./Tilde_0.1.0_amd64.deb`, `apt-cache policy tilde` gave Candidate 1.1.2-1build2 from noble/universe. `apt upgrade -y` printed 'Unpacking tilde (1.1.2-1build2) over (0.1.0)'. Afterwards /usr/lib/Tilde and Tilde.desktop were gone and dpkg listed 'Intuitive text editor for the terminal'. Debian bookworm also offers tilde 1.1.2-1; trixie has none. Plain `apt-get upgrade` held it back because it needs new dependencies.
- **Fix:** Give the package and binary names that are not taken (for example set `mainBinaryName` and a product or package name such as `tilde-es`), and check them against the Debian, Ubuntu and Fedora archives.

#### DESK-02 · High · The AppImage that `npm run tauri build` makes has no sound at all, so every spoken word, listening round and dictation is silent

- **Where:** `src-tauri/tauri.conf.json:47-58`, `README.md:101-102`
- **Problem:** `bundle.targets` is `all`, so an AppImage is built, but `bundle.linux.appimage.bundleMediaFramework` is left at its default (false). The AppImage then carries the core GStreamer libraries without any plugins, and that bundled copy does not find the host's plugins either. WebKit cannot create an audio sink, and `audio.play()` neither resolves nor rejects, so no error is shown.
- **Effect:** The voice is a core part of the app and does not work for anyone using the AppImage. Listening and dictation rounds are still served, because a speech engine is found, but cannot be heard.
- **Shown by:** Built the AppImage; the AppDir holds libgst\*.so but no gstreamer-1.0 plugin folder. Ran AppRun on a machine with 109 GStreamer plugin files and Piper working, and started a session. The app log said 'GStreamer element appsink not found' and 'GStreamer element autoaudiosink not found', while the wavs were synthesised into audio_cache. The unbundled binary on the same machine played a clip to its end ('play ok 1.198', 'ENDED'). With the plugin folder hidden, `await audio.play()` never settled.
- **Fix:** Set `bundle.linux.appimage.bundleMediaFramework: true` and check that a clip plays from the AppImage, or restrict `bundle.targets` to deb and rpm. My one attempt with the option on failed inside linuxdeploy here, so it needs checking.

#### DESK-03 · Medium · Closing the window during a session skips the automatic backup and the badge check

- **Where:** `src-tauri/src/lib.rs:278-397`, `src/routes/play/PlaySession.svelte:140-154`, `docs/ARCHITECTURE.md:724`
- **Problem:** Leaving a session inside the app, or reloading the page, ends in `session_finish`, which writes the automatic backup and awards badges. The desktop shell has no close-request handler and the page gets no unload event when the window is destroyed, so closing the window calls nothing. The app does not ask first either, while the session's own ✕ does. The next start does not catch up on the missing backup.
- **Effect:** Someone who plays a few minutes and closes the window never gets an automatic backup, which is what Tilde recovers from when the progress file is damaged.
- **Shown by:** Novice profile in the real app: answered several rounds, then closed the window with WM_DELETE_WINDOW.
- **Same root, also seen as:** Closing the window in the middle of a session skips session_finish: no automatic backup and no badges; A session whose page is killed is dropped without being finished: no automatic backup and no badges for it; Placement, subtitle imports, 'Ya me la sé' and a session cut off by closing the window make no backup
- **Fix:** Handle `WindowEvent::CloseRequested` in the shell: finish open sessions that have answers, or at least write the automatic backup, before the window goes. Alternatively, back up at start when the newest event is later than the newest backup.
- *already noted in the docs*

#### DESK-04 · Medium · With current stable cargo, the release binary in target/release says the dictionary is missing unless it is started from src-tauri

- **Where:** `src-tauri/src/lib.rs:236-257`, `README.md:101-102`, `docs/STATUS.md:348-349`
- **Problem:** `resolve_content_db` looks in Tauri's resource folder, which for a cargo output folder is the binary's own folder, and then in paths relative to the current directory. With cargo 1.100, tauri-build copies the resource to `target/<profile>/build/resources/content.db`, because the build-script output folder is one level deeper than it assumes. The binary looks in `target/<profile>/resources/content.db`, which does not exist. Only a start from `src-tauri` works.
- **Effect:** The 'release binary' the README tells people to build does not start when double-clicked, run from the repo root or linked into ~/bin.
- **Shown by:** After a normal cargo build, target/debug/build/resources/content.db exists and target/debug/resources does not.
- **Fix:** Add a fallback that does not depend on the current directory (the `CARGO_MANIFEST_DIR` path in development builds, plus `build/resources` beside the binary), drop the `../resources` one, or tell people to install the package.

#### DESK-05 · Medium · Every desktop build is version 0.1.0, so apt refuses to install a newer build over an older one

- **Where:** `src-tauri/tauri.conf.json:4`, `src-tauri/Cargo.toml:3`, `package.json:3`
- **Problem:** The version is 0.1.0 in every manifest and in every revision of these files in the history, although the progress schema alone has had three versions. Someone who builds a new installer after a pull and runs `apt install ./Tilde_0.1.0_amd64.deb` is told the newest version is already installed, and keeps the old app.
- **Effect:** The only way to update the desktop app through apt silently does nothing. Bug reports and backups cannot be tied to a build either.
- **Shown by:** In a debian:trixie container I built two packages with the same name and version 0.1.0 but different contents.
- **Fix:** Raise the version for each build meant to be installed, or derive it from the commit date. Keep it in one place: `version` can be left out of tauri.conf.json so that Cargo.toml's is used.

#### DESK-06 · Medium · When the web view's process dies the window stays frozen for good; it dies on the first spoken word where GStreamer's 'good' plugins are missing

- **Where:** `src-tauri/src/lib.rs:285-397`, `README.md:85`, `src-tauri/tauri.conf.json:49`
- **Problem:** Nothing listens for WebKitGTK's web-process-terminated. If WebKitWebProcess crashes, the last picture stays on screen and no key or click does anything, with no message. A sure way to get there: gst-plugins-good (autoaudiosink) isn't installed. README names only webkit2gtk-4.1 as a prerequisite, and on distributions where the GStreamer plugins are optional dependencies nothing pulls it in. `targets: all` also builds an AppImage, and `bundleMediaFramework` ('gstreamer dependencies needed for audio and video playback') is left at its default, false.
- **Effect:** On such a system Tilde freezes on the very first word of the first session. Any other web process crash (GPU driver, out of memory) looks the same.
- **Shown by:** Ran the app with only gst-plugins-base visible (GST_PLUGIN_SYSTEM_PATH_1_0). As the first new-word card spoke: 'GStreamer element autoaudiosink not found', then the WebDriver session was 'deleted because of page crash or hang'.
- **Fix:** Through with_webview connect web-process-terminated: reload the page or show the native dialog. Name the GStreamer plugins in README and set bundle.linux.appimage.bundleMediaFramework to true.

#### DESK-07 · Low · There is no release, tag, changelog or visible version of the app: every build ever made is 0.1.0

The version has been 0.1.0 in seven files since the first commit, no tag or release belongs to the app, there is no CHANGELOG, and no screen of the desktop app shows a version or commit.  
**Second check:** 'In seven files since the first commit' should read: 0.1.0 in every manifest since each was created (five at the first commit, tilde-app and tilde-server later).  
**Also:** There is no release of the app: no binaries, no app tags, and the version has stayed at 0.1.0; No changelog, and no way to see which version of the desktop app is running; The app never shows its version, and the desktop version has been 0.1.0 through three schemas; There is no way to update the desktop app or to see its version, yet a startup dialog says 'Actualiza Tilde para abrirlo'  
**Fix:** Take the version from one place (workspace.package, with tauri.conf.json's version removed so that it falls back to Cargo's), stamp the commit into the build, show it in Ajustes and in the backup description.  
`package.json:3`, `src-tauri/tauri.conf.json:4` +7

#### DESK-08 · Low · The desktop window cannot be zoomed: Ctrl + and Ctrl − do nothing and there is no text-size setting

`zoomHotkeysEnabled` is not set, and it defaults to off, so the usual browser zoom keys have no effect in the app window. Settings has no text size either.  
**Fix:** Set `"zoomHotkeysEnabled": true` on the window and grant `core:webview:allow-set-webview-zoom`, which it needs on Linux and macOS.  
`src-tauri/tauri.conf.json:13-21`, `src-tauri/capabilities/default.json:6-10`

#### DESK-09 · Low · The shell also builds a static and a dynamic library for a mobile app that does not exist

`crate-type` is staticlib, cdylib and rlib, and `run` has a mobile entry point, as in Tauri's template. The first two types are only for Android and iOS, and there is no such project here.  
**Fix:** Keep only `rlib` and drop the mobile_entry_point attribute until a mobile build is wanted.  
`src-tauri/Cargo.toml:9-11`, `src-tauri/src/lib.rs:278`

#### DESK-10 · Low · On the desktop a command that crashes leaves the screen waiting for 30 seconds before anything is said

When a command panics, Tauri never answers the call, so the page waits for its own 30 s timeout and then says 'Tilde no ha respondido'.  
**Fix:** Wrap each command body in `catch_unwind`, or run it through `spawn_blocking` and turn the join error into the same Spanish message the server gives.  
`src-tauri/src/lib.rs:22-230`, `src/lib/api.ts:44-81` +1 · *already noted in the docs*

#### DESK-11 · Low · A slow command can stall every other command on the desktop, although ARCHITECTURE.md says it never does

`#[tauri::command(async)]` on a plain function runs its blocking body directly on one of Tokio's async worker threads, of which there is one per CPU core. The server uses `spawn_blocking`.  
**Fix:** Make the wrappers `async fn`s that run the call in `tauri::async_runtime::spawn_blocking`, or correct the claim in ARCHITECTURE.md.  
`src-tauri/src/lib.rs:22-230`, `docs/ARCHITECTURE.md:86-90`

#### DESK-12 · Low · The app window flashes light grey and white at every start before the dark page appears

The window is shown as soon as it is created and has no `backgroundColor`, so GTK's grey and then the empty webview's white are painted until index.html's own dark background arrives.  
**Fix:** Set `"backgroundColor": "#171040"` on the window, or create it hidden and show it once the page has painted.  
`src-tauri/tauri.conf.json:13-21`

#### DESK-13 · Low · The window forgets its size and position between runs

Nothing stores the window's geometry, so each start opens at 1160x780 (clamped to the screen) wherever the window manager puts it.  
**Fix:** Add tauri-plugin-window-state.  
`src-tauri/tauri.conf.json:13-21`, `src-tauri/src/lib.rs:296-298`

#### DESK-14 · Low · A right click anywhere shows the web view's own menu, and 'Reload' there replaces a running session without asking

The default browser menu (Back, Forward, Stop, Reload) is left on in the desktop app.  
**Fix:** Suppress the menu outside text fields with a `contextmenu` handler when not in a browser, keeping copy and paste in inputs.  
`src-tauri/src/lib.rs:296-351`, `src/routes/+layout.svelte:1`

#### DESK-15 · Low · `npm run tauri dev` runs on the installed app's real progress and will migrate it

Development builds use the same identifier as the installed app, so they share its data folder.  
**Fix:** Give development its own identifier with a `--config` file (for example com.tazwinator.tilde.dev) in the npm script, or say in the README to set XDG_DATA_HOME.  
`src-tauri/tauri.conf.json:5`, `README.md:96-99`

#### DESK-16 · Low · The desktop build accepts any content.db, although it watches the pin that says which one belongs to the commit

build.rs re-runs when content.db.pin changes but only checks that content.db exists.  
**Fix:** Compare the file's sha256 with the pin in build.rs and print a `cargo:warning`, or fail for release builds, when they differ.  
`src-tauri/build.rs:5-12`, `src-tauri/resources/content.db.pin:6-7`

#### DESK-17 · Low · The Linux packages have no menu category, no licence files and '(none)' as their description

The bundle section sets only targets, resources and icons. The .desktop file has an empty `Categories=`, so menus file Tilde under 'Other'.  
**Fix:** Set `category: "Education"`, `longDescription`, `licenseFile`, `copyright` and `homepage` in the bundle section, and add CONTENT_LICENSE.md to `resources`.  
`src-tauri/tauri.conf.json:47-58`, `src-tauri/Cargo.toml:4-7`

#### DESK-18 · Low · An installed package comes without a voice, and nothing in the app says how to get one

The .deb and .rpm neither depend on nor recommend espeak-ng, and setup-tts.sh is only in the repo. Without an engine the listening, dictation and speaking rounds are simply left out.  
**Second check:** Without a speech engine the installed app leaves out listening and dictation rounds, and Ajustes shows only 'Motor: none · Voz: es' with no hint how to get a voice.  
**Fix:** Add `bundle.linux.deb.recommends: ["espeak-ng"]` and the rpm equivalent, and show a sentence in Ajustes when the engine is 'none'.  
`src-tauri/tauri.conf.json:47-58`, `src/routes/settings/+page.svelte:289-295`

#### DESK-19 · Low · 'Mostrar' opens the folder above the backups, not the backup folder itself

`revealItemInDir` selects an item in its parent folder. Given the backup folder, it shows Tilde's data folder with `backups` highlighted, next to the live database, its -wal file, the lock file and the web view's caches.  
**Fix:** Reveal the newest backup file when there is one, or open the folder with `openPath` and a scope limited to it.  
`src/routes/settings/+page.svelte:323`, `crates/tilde-app/src/backup.rs:125`

#### DESK-20 · Low · The Linux window icon is the 32x32 picture because it is listed first; the 512x512 one is not listed

For Linux, Tauri embeds the first .png in `bundle.icon` as the window icon. That is icons/32x32.png.  
**Second check:** The defect is real and now proven, but the suggested fix makes it worse. With icons/icon.png (512x512) first, an X11 window gets no icon at all, because GTK 3 drops window icons over its size limit: 511x511 is accepted and 512x512 is not.  
**Fix:** Put icons/icon.png first in `bundle.icon` and keep the others after it.  
`src-tauri/tauri.conf.json:51-57`, `src-tauri/icons/icon.png`

#### DESK-21 · Low · Earned badges spin without end on Home and keep the CPU busy while nothing happens

Each earned badge's medal has `anim-sparkle`, an infinite animation, so a page left open repaints for ever, and the more badges, the more of them move.  
**Fix:** Let the medals sparkle once or twice when they come into view (animation-iteration-count: 2), and the empty-state icons too.  
`src/routes/+page.svelte:232`, `src/routes/sentences/+page.svelte:97` +2

#### DESK-22 · Low · The background gradient in app.css never shows: app.html paints over it

&lt;body style="background:#171040"> is an inline style and beats the `background` that app.css gives the body: two radial gradients and a linear one, fixed.  
**Fix:** Keep the inline colour on &lt;html> only (it is there already) and take it off &lt;body>.  
`src/app.html:14`, `src/app.css:101-111`

#### DESK-23 · Low · The 940x620 minimum window size keeps 'Modo secundario' from sitting beside a film on most laptops

The README says this mode is 'designed to run next to a film or series', but the window cannot be narrower than 940 px.  
**Fix:** Lower minWidth and minHeight to what the phone layouts support (about 360x480), or shrink the limits with `set_min_size` while /sidecar is open.  
`src-tauri/tauri.conf.json:18-19`, `README.md:55-57` +1

#### DESK-24 · Low · The page is granted more than it uses, and nothing stops the window from navigating to a website

The UI uses one opener call (`revealItemInDir`) and one dialog call, but `opener:default` also lets the page open any http(s), mailto or tel address in the system browser.  
**Fix:** Grant only `opener:allow-reveal-item-in-dir` and `dialog:allow-open`, add an `on_navigation` handler that allows only the app's own origin and the dev URL, and add `form-action 'none'` to the CSP.  
`src-tauri/capabilities/default.json:6-10`, `src-tauri/tauri.conf.json:22-33` +1

#### DESK-25 · Low · `npm run tauri build` fails at the AppImage step on a machine without xdg-open, which the README does not mention

Because the opener plugin is present, the AppImage bundler copies /usr/bin/xdg-open and stops if it is not there.  
**Fix:** List xdg-utils in the README's prerequisites, or limit `bundle.targets` to the formats that are really used.  
`README.md:85-103`, `src-tauri/tauri.conf.json:49`

#### DESK-26 · Low · The 'Mostrar' button shows a raw English D-Bus error when there is no file manager to answer

The error from `revealItemInDir` is shown as it comes, while the rest of the app words its errors in Spanish.  
**Fix:** Catch it and say 'No se ha podido abrir la carpeta'; its path is already on the screen.  
`src/routes/settings/+page.svelte:321-326`

#### DESK-27 · Low · Tilde crashes at start, without a dialog, when the D-Bus address variable is empty or malformed

The single-instance plugin unwraps the parsed session bus address. With DBUS_SESSION_BUS_ADDRESS set but empty or invalid, the process panics before setup.  
**Fix:** Register the plugin only if the variable is unset or parses as an address, and rely on tilde.lock otherwise.  
`src-tauri/src/lib.rs:283-295`, `docs/ARCHITECTURE.md:107-109`

#### DESK-28 · Low · The Linux packages declare no minimum WebKitGTK, no emoji font and no speech engine

tauri.conf.json has no bundle.linux section, so the .deb depends only on unversioned libwebkit2gtk-4.1-0 and libgtk-3-0 and recommends nothing. Three things follow.  
**Fix:** Add bundle.linux.deb with depends such as "libwebkit2gtk-4.1-0 (>= 2.40)" and recommends for espeak-ng and fonts-noto-color-emoji, the same for rpm, and list the three in the README prerequisites.  
`src-tauri/tauri.conf.json:51-62`, `README.md:85-86`

#### DESK-29 · Low · macOS bundles claim to support macOS 10.13, whose web view cannot draw this UI

There is no bundle.macOS.minimumSystemVersion, so Tauri writes its default, 10.13, into the app. The UI needs a WebKit of the Safari 16.4 generation, which came with macOS 13.3.  
**Fix:** Set bundle.macOS.minimumSystemVersion to "13.3", or leave macOS out of the bundle targets until it is supported.  
`src-tauri/tauri.conf.json:51-62`

#### DESK-30 · Low · The placement quiz can't be started or left with the keyboard's Enter

Its onKey acts only in the 'quiz' phase. On the first screen of the app ('¡Vamos!') and on the result ('¡Empezamos!') Enter and Space do nothing and no button has the focus.  
**Second check:** Enter does nothing on the quiz's first and last screens unless the player first tabs to the button.  
**Fix:** Handle activates(e) in the intro and done phases, or focus the main button when they appear.  
`src/routes/placement/+page.svelte:119-123, 130-235`

#### DESK-31 · Low · Escape does nothing in a session; its ✕ comes after nine links for the keyboard

The sidecar leaves on Esc and says so. In an ordinary session, otherwise playable by keyboard alone, Esc neither opens '¿Salir de la sesión?' nor is there another key for it.  
**Fix:** Open the exit dialog on Escape when no dialog is open.  
`src/routes/play/PlaySession.svelte:255-262, 318-326`

#### Info: harmless today

- **DESK-32** On the desktop every change of page makes a request that the app's own CSP blocks. *Fix:* Return early from `loadNewest` when `inBrowser` is false. `src/routes/+layout.svelte:20-22`, `src/lib/newest.ts:10-12` +1
- **DESK-33** What goes wrong on the desktop is written only to standard error. Panics, a Piper that was given up on, lock problems and startup failures go to stderr with eprintln!. *Fix:* Add tauri-plugin-log writing a small rotating file in the app's log folder, and mention it in Ajustes. `src-tauri/src/lib.rs:266`, `crates/tilde-app/src/lib.rs:98-101` +1
- **DESK-34** On Windows a console window would open with Tilde: main.rs lacks the windows_subsystem attribute. *Fix:* Add the attribute to main.rs, and set creation_flags(0x08000000) on the speech commands under cfg(windows). `src-tauri/src/main.rs:1-15`, `crates/tilde-app/src/tts.rs:164-196, 247-255` · *already noted in the docs*
- **DESK-35** Eleven committed icon files are used by nothing. The nine Square\*Logo.png files and StoreLogo.png are Microsoft Store tiles, a format that Tauri's bundler does not make and tauri.conf.json does not list. icon.png is only Tauri's fallback when no .png is listed, and three are. *Fix:* Delete the ten Store tiles and add icon.png to `bundle.icon`, where it is useful. `src-tauri/icons/Square30x30Logo.png`, `src-tauri/icons/Square44x44Logo.png` +9
- **DESK-36** The stated reason for having no microphone on the desktop is wrong for current WebKitGTK. *Fix:* Correct the two texts. If speaking on the desktop is wanted, handle the permission request in the shell and find out what MediaRecorder needs. `docs/ARCHITECTURE.md:826-831`, `src/lib/mic.ts:5-10`
- **DESK-37** After a 'Tilde no puede arrancar' dialog the process still reports success. *Fix:* Build the app, use `run_return` and pass its code to `std::process::exit`. `src-tauri/src/lib.rs:271-275`
- **DESK-38** If no data folder can be found, progress is silently written to the current directory. *Fix:* Treat it like the other startup problems and call `cannot_start` with an explanation. `src-tauri/src/lib.rs:300-304`
- **DESK-39** A speech process outlives Tilde, and its 10 s limit goes with the parent. *Fix:* Start the child with PR_SET_PDEATHSIG on Linux (or in a process group that is killed on RunEvent::Exit). `crates/tilde-app/src/tts.rs:283-317`
- **DESK-40** After setting a damaged file aside Tilde advises restoring a copy even when there is none. *Fix:* Check list(dir).is_empty() and say that no copies were found. `crates/tilde-app/src/lib.rs (set_aside_message)`

## Word-database pipeline

#### PIPE-01 · Medium · The build's only check that word ids stayed the same runs after content.db is overwritten, does not fail the build, and is gone on the second run

- **Where:** `crates/tilde-pipeline/src/main.rs:404-447, 412`, `crates/tilde-pipeline/src/ids.rs:111-179, 31-54`, `crates/tilde-app/src/tests.rs:2036-2059`
- **Problem:** Progress is keyed by words.id. If word_ids.tsv lost or changed a line (a merge of two branches that both added words, or the hand edit its header describes), a real build (1) writes the new content.db, (2) prints 'ERROR: n lemmas would change id; do not ship this build', (3) then saves the wrong registry as well and exits 0. The comparison is with the file just overwritten, so the next run compares wrong with wrong and prints no error. committed_content_matches_the_word_id_registry then passes too, since database and registry agree with each other; no test compares ids with an earlier release.
- **Effect:** If the printed line is missed, or the build is run again after it, a database ships in which players' cards point at other words, and no later check notices.
- **Shown by:** Private copy, small data set. Removed the line `casa 86`: build 1 printed 'ERROR: 1 lemmas would change id', then 'updated …/word_ids.tsv', exit code 0; build 2 printed '13 kept, 0 entered, 0 left' and no ERROR, with casa = 13916 in both files.
- **Fix:** Compare before writing anything, against the pinned database (check its sha256 against content.db.pin), and exit non-zero without touching either file when a lemma's id moved or an id has another lemma that is not a declared rename. Fail when the old database can't be read. Trim or refuse whitespace in registry lines.

#### PIPE-02 · Low · The content database's schema version is written but never checked

The docs say the `version` in `meta` is 4 and an older file fails to open. The app never reads it. An older file is refused only if one of nine columns of `words` is missing.  
**Fix:** Compare `meta.version` with a constant in `open` and refuse any other.  
`crates/tilde-app/src/content.rs:44-55`, `crates/tilde-pipeline/src/db.rs:222` +1

#### PIPE-03 · Low · `tilde-pipeline` ignores arguments it does not know: `--help` or a mistyped `--out` starts the real build

The parser prints "unknown arg" and goes on. So `tilde-pipeline --help`, `--output (a scratch path)` or `--out=(a scratch path)` is not a trial build.  
**Fix:** Print usage and exit with status 2 for unknown arguments and missing values, and support `--help`.  
`crates/tilde-pipeline/src/main.rs:65-79`

#### PIPE-04 · Low · Source snapshots are released under a name made of the date only, so a second refresh on the same day pins files that are never uploaded

The tag is `sources-<UTC date>`. If a refresh was already published that day and another gives a different snapshot (a site changed, or a rule in sources.rs was fixed), sources.tsv gets new hashes under the same tag. publish-sources.sh sees the release, says 'already exists; not uploading again' and exits 0.  
**Fix:** Put part of a hash over the pinned files into the tag, or have publish-sources.sh compare the digests of an existing release's assets with the pins and fail when they differ.  
`crates/tilde-pipeline/src/sources.rs:177-180`, `scripts/publish-sources.sh:41-44`

#### PIPE-05 · Low · After a refresh is discarded or fails half-way, the data folder no longer matches the pins and every build stops, one file at a time

refresh() overwrites the snapshots in data/ in place and writes sources.tsv only at the end.  
**Fix:** Keep snapshots in a folder per release (data/&lt;tag>/).  
`crates/tilde-pipeline/src/sources.rs:143-166, 193-202`, `docs/WORD_DATABASE.md:81-83`

#### PIPE-06 · Low · An interrupted upload makes the publish scripts pin a draft release that nobody can download

`gh release create` with files first makes a draft, uploads, then publishes. If it is killed during the 62 MB (or 150 MB) upload, for example with Ctrl+C or a closed laptop, the draft stays.  
**Second check:** The mechanism is right, the impact is overstated. Both CI jobs run scripts/fetch-content-db.sh, and the cache key is the hash of the pin, so a pin that names a draft gets a 404 and turns the pull request red before it is merged.  
**Fix:** Check `gh release view "$TAG" --json isDraft,assets` for a non-draft release with the expected asset digest, and otherwise upload with `gh release upload --clobber` and publish it.  
`scripts/publish-content-db.sh:25-27, 35-36`, `scripts/publish-sources.sh:36-39`

#### PIPE-07 · Low · The data releases are tagged on commits that contain neither their pin nor the code that built them, and the notes show a raw Unix time

Both scripts create the tag with `--target master`, and the documented order is publish first, commit the pin afterwards. So the tag always lands on the commit before the change.  
**Second check:** The defect is as described (the value the script prints for the current database is 1798596014, not 1798600000), but the first form of the fix cannot work as the scripts are written. publish-content-db.sh itself writes the pin after publishing, so there is no pin to commit and push beforehand; and pushing one first makes CI's fetch-content-db.sh fail with a 404 until the release exists.  
**Fix:** Pass `--target "$(git rev-parse HEAD)"` after committing and pushing the pin and the curation change (or tag later), and format built_at with `datetime(value,'unixepoch')`.  
`scripts/publish-content-db.sh:28-31`, `scripts/publish-sources.sh:41` +1

#### PIPE-08 · Low · --refresh pins the date the site shows now, not the date of the file it used, so --check can report 'no change' over old data

refresh() reuses whatever is in data/upstream, makes the snapshot, and only then asks the site with a separate HEAD request for Last-Modified and pins that.  
**Fix:** Take Last-Modified from the response of the GET that downloaded the file and store it beside the file in data/upstream; pin that, and compare it with the site's when reusing the file.  
`crates/tilde-pipeline/src/sources.rs:171-203, 195, 209-222`, `docs/WORD_DATABASE.md:61`

#### PIPE-09 · Low · Three large tables of content.db are stored twice for want of WITHOUT ROWID, which makes the file 40 % bigger than it needs to be

forms, conjugations and sentence_links have composite primary keys but are ordinary rowid tables, so SQLite keeps each row in the table and its key again in an automatic index. form_keys, synonyms and phrase_words in the same schema already use WITHOUT ROWID.  
**Fix:** Add WITHOUT ROWID to forms, conjugations and sentence_links at the next rebuild.  
`crates/tilde-pipeline/src/db.rs:32-37, 42-47, 54-62`

#### PIPE-10 · Low · Pipeline downloads have no timeout, no progress and no resume, so a stalled 3 GB transfer hangs for good without a word

agent() sets no timeouts, and ureq 3's defaults are none for connecting, for the response and for the body. download() copies the body to disk without printing anything, and File::create empties the .part file, so a transfer that breaks at 2.9 GB starts from nothing.  
**Fix:** Set timeout_connect and timeout_recv_response, end a transfer that brings no bytes for a minute, print progress, and continue a .part file with a Range request.  
`crates/tilde-pipeline/src/sources.rs:233-248, 270-280`

#### PIPE-11 · Low · A source whose layout changed gives an empty snapshot that is pinned and built from without an error

spanish_entries refuses a dump without Spanish entries, but the readers for TUBELEX, FrequencyWords and Tatoeba skip every line they can't parse and accept zero rows. blend() then ranks by one corpus alone.  
**Second check:** The pipeline itself never checks sizes, but a collapsed word list would fail a tilde-app test (more than 9,000 Spanish definitions) that WORD_DATABASE.md says to run before publishing.  
**Fix:** Fail when a snapshot has fewer rows than a floor (say 90 % of the pinned one), and when a build has far fewer words or sentences than the database it replaces.  
`crates/tilde-pipeline/src/frequency.rs:36-72`, `crates/tilde-pipeline/src/sources.rs:449-460` +1

#### PIPE-12 · Low · --check can't tell an unreachable site from an unchanged one, and always says the two git sources have 'not changed in years' without looking

upstream_date turns every failure (offline, 404, 500, a redirect, no Last-Modified header) into None, printed as 'the site did not say; look by hand' with exit code 0.  
**Second check:** All true except that whoever looks by hand has nothing to compare with: the pinned refresh date can be compared with the date of the file's last commit on GitHub.  
**Fix:** Print the actual error and exit non-zero when a site can't be asked, follow redirects, and pin the commit or ETag of the two git files and compare it.  
`crates/tilde-pipeline/src/sources.rs:207-233, 195`, `crates/tilde-pipeline/sources.tsv:9-10`

#### PIPE-13 · Low · content.db records which source files it was built from but not which curation files or pipeline version, and nothing notices when it is out of step with them

`meta` has the sha256 of the five snapshots only. Curation files and rules decide as much of the content, but a commit that changes glosses.tsv or lexicon.rs without a rebuild passes all checks: CI never runs the pipeline, and the only cross-check covers word ids.  
**Fix:** Store a hash over the curation directory (and the git commit) in `meta`, and add a test that compares it with the files in the tree, at least as a reminder that a rebuild is due.  
`crates/tilde-pipeline/src/main.rs:388-402`, `crates/tilde-app/src/tests.rs:2036-2059` +1

#### PIPE-14 · Low · Trial databases hold made-up ids for new words, and the instructions say to play with one

A trial build gives words not yet in the registry the next free ids in order of rank and records them nowhere.  
**Fix:** Say in step 4 to use a throwaway profile (HOME or TILDE_DATA_DIR as in STATUS.md), and mark trial databases in `meta` so the app can warn.  
`docs/WORD_DATABASE.md:87-89`, `crates/tilde-pipeline/src/ids.rs:71-85` +1

#### PIPE-15 · Low · check.sh silently swaps an unpublished word database for the pinned one, tests that, and the publish step then succeeds without publishing anything

After a real pipeline build, running scripts/check.sh replaces the new content.db with the one the pin names.  
**Fix:** Let check.sh use a content.db that differs from the pin and say so, or stop and explain.  
`scripts/check.sh:37`, `scripts/fetch-content-db.sh:43-47` +2 · *already noted in the docs*

#### PIPE-16 · Low · A malformed row in bad_synonyms.tsv passes every test and only stops the build in its last step, contrary to ARCHITECTURE

ARCHITECTURE says the tests read the real curation files 'so a malformed row fails a test before it fails a build'. bad_synonyms.tsv is parsed only in main.rs, with a panic, and no test reads it.  
**Second check:** bad_synonyms.tsv is not the only list without a duplicate check: spellings.tsv, genders.tsv, bad_phrases.txt and bad_sentences.txt have none either.  
**Fix:** Parse the file in a function that a test also calls, and reject duplicates in either order.  
`crates/tilde-pipeline/src/main.rs:357-364`, `crates/tilde-pipeline/src/lexicon.rs:2643-2696` +1

#### Info: harmless today

- **PIPE-17** Rebuilding the word database from the same inputs never gives the same file, because `built_at` is the current time. *Fix:* Derive built_at from the date of the sources release, or honour SOURCE_DATE_EPOCH, and add a CI or manual check that compares the rebuilt sha256 with the pin. `crates/tilde-pipeline/src/main.rs:390, 451-456`, `scripts/publish-content-db.sh:8-10`
- **PIPE-18** publish-sources.sh can publish to another repository, but the pipeline downloads snapshots only from the original. *Fix:* Read the same variable in sources.rs, or put the base URL in sources.tsv beside the release name, and document it in WORD_DATABASE.md. `crates/tilde-pipeline/src/sources.rs:20, 154`, `scripts/publish-sources.sh:16` +1
- **PIPE-19** The docs say no word ever leaves the list, but 282 registered words are not in the database. *Fix:* Say in the three places that only rarity never removes a word, and that a line in inflections.txt or exclude.txt does and hides its card. `docs/STATUS.md:218-219`, `docs/ARCHITECTURE.md:906-908` +1
- **PIPE-20** A real build replaces content.db before it saves the id registry, so a failure in between leaves a database with unregistered ids. *Fix:* Save the registry first: spare lines in it are harmless, missing ones are not. `crates/tilde-pipeline/src/main.rs:421, 439-442`
- **PIPE-21** The pipeline's own redirect handling fails on a relative Location header. *Fix:* Resolve Location against the current URL before the next request. `crates/tilde-pipeline/src/sources.rs:252-268`
- **PIPE-22** --credits is documented as a count of each lemma's forms but writes the blended frequency. *Fix:* Correct the comment, or write the two counts and the blend as separate columns. `crates/tilde-pipeline/src/main.rs:12-13, 172-178`
- **PIPE-23** Some pipeline errors end in a Rust panic instead of the clean message the rest gives. *Fix:* Use or_exit throughout, and create the credits and temporary database files before the long steps. `crates/tilde-pipeline/src/main.rs:127-129, 178, 358-363`, `crates/tilde-pipeline/src/sources.rs:464-467` +1
- **PIPE-24** The pipeline introduces itself as version 0.3 while its crate is 0.1.0. *Fix:* Build it from env!("CARGO_PKG_VERSION") and add the repository's address. `crates/tilde-pipeline/src/sources.rs:235`, `crates/tilde-pipeline/Cargo.toml:3`
- **PIPE-25** The pipeline drops source lines it can't parse without counting them. JSON entries that don't fit the expected structs, and Tatoeba rows with another number of columns, are skipped silently. *Fix:* Count the skipped lines per source, print the number, and stop the build above a small threshold. `crates/tilde-pipeline/src/lexicon.rs:463-465, 830-832`, `crates/tilde-pipeline/src/definiciones.rs:169-171` +1
- **PIPE-26** Rows that change nothing in the build: 61 synonym pairs, 6 pairs entered twice, and 6 list entries. *Fix:* Delete the six duplicates. Have the build print rows that had no effect, so each can be kept on purpose or dropped. `crates/tilde-pipeline/curation/bad_synonyms.tsv:3-221, 181, 206 …`, `crates/tilde-pipeline/curation/genders.tsv:47` +2

## CI, scripts, dependencies and toolchains

#### CI-01 · Medium · CI never runs `tauri build` or `docker build`, the two packagings the README and SERVER.md tell people to make

- **Where:** `.github/workflows/ci.yml:36-61, 65-72`, `package.json:18-27`, `Dockerfile:1-73`
- **Problem:** CI compiles the workspace and installs the server through deploy/, but nothing builds a desktop bundle or the image. A change that breaks either is merged green. A concrete case exists today: the npm ranges for the Tauri packages are `^2`, while the Rust side is locked at 2.11, and Tauri's CLI refuses to build when the two differ in minor version.
- **Effect:** The desktop installer, the app's primary form, can be unbuildable on master without anyone noticing until a user follows the README.
- **Shown by:** grep for `tauri build` and `docker build` in .github, scripts and deploy finds nothing.
- **Second check:** Stands. For precision: nothing is broken at this commit, and following the README does not trigger the mismatch, since `npm install` respects the lockfile. It takes a committed `npm update` or a similar bump. src-tauri/Cargo.toml:23-24 already explains why the Rust side is held at 2.11; the npm ranges simply don't follow that decision.
- **Same root, also seen as:** No check ever bundles or starts the desktop app, and the shell crate has no tests; CI never builds the Docker image; CI never builds the desktop app the way it is shipped
- **Fix:** Add a CI job that runs `npx tauri build --debug --bundles deb` and one that runs `docker build --build-arg PIPER=0 .`. Pin the @tauri-apps packages to `~2.11`, `~2.7` and `~2.5` to match Cargo.lock.

#### CI-02 · Medium · Dependabot alerts are off and no check audits dependencies, so 22 Rust and 5 npm advisories sit unnoticed in the lockfiles

- **Where:** `.github/workflows/ci.yml:14-61`, `scripts/check.sh:31-48`, `Cargo.lock`, `package-lock.json`
- **Problem:** There is no dependabot.yml, Dependabot alerts are disabled in the repository settings, and neither CI nor scripts/check.sh runs `npm audit`, `cargo audit` or `cargo deny`. CI runs only on pushes and PRs, so nothing re-examines the locked versions while the repository is quiet, although `tilde-server` is a network service that documentation tells people to run unattended.
- **Effect:** Known security fixes reach a server only when somebody happens to run `cargo update` by hand. Nobody is told that they exist.
- **Shown by:** `gh api .../dependabot/alerts` answers "Dependabot alerts are disabled for this repository"; grep finds no audit step in CI or scripts.
- **Second check:** The counts and the missing checks are right, but 'all with `npm audit fix` available' is wrong: after that command 3 of the 5 npm advisories remain (1 high), and they need SvelteKit 3, which does not build on the servers' Node 20 (repo-hygiene-6). Likewise `cargo update` clears only 14 of the 22 Rust ones; zip 9 and rusqlite 0.41 are deliberate upgrades.
- **Same root, also seen as:** Nothing watches dependencies for known vulnerabilities, and CI passes with 22 RustSec vulnerabilities and 5 npm ones present; Nothing looks for vulnerable or outdated dependencies, and every npm install in the scripts silences the audit; Cargo.lock has 22 known vulnerabilities, 4 unsoundness notices and 7 yanked crates; nearly all have a compatible fix; package-lock.json has five packages with advisories, among them a critical one in Vite's dev server
- **Fix:** Enable Dependabot alerts and security updates, add .github/dependabot.yml for cargo, npm and github-actions, and add a scheduled weekly job with `cargo deny check advisories` and `npm audit --audit-level=high`.

#### CI-03 · Medium · The web app breaks on browsers older than Safari/iOS 16.4 or Chrome 111, while SERVER.md promises "any browser" and nothing warns the player

- **Where:** `docs/SERVER.md:5-7, 216-226`, `src/app.css:47-56, 86-101`, `src/lib/screen.ts:5`, `src/app.html:4-13` +1
- **Problem:** The UI depends on Tailwind 4 output (@property, color-mix, `in oklab` gradients) and on range media queries such as `(width < 48rem)` for the whole phone layout. Safari has @property and range queries only from 16.4, and Chrome has color-mix and `in oklab` only from 111. Below that, `phone:` and `side:` never match, matchMedia(PHONE) is false, and every gradient background disappears.
- **Effect:** A player with an older iPhone, iPad or Android tablet who follows the 'On your phone, as an app' section gets a page that is close to unusable, with no hint why.
- **Shown by:** Ran the built UI in WebKitGTK 2.36.0 (Safari 15 generation, Ubuntu 22.04 release pocket) through WebDriver. matchMedia('(width < 4800px)') returned false and its media text was 'not all'.
- **Fix:** State the minimum versions in SERVER.md (Safari/iOS 16.4, Chrome 111, Firefox 128) and replace "any browser". Pin build.target in vite.config.js. Add a small inline check to app.html (for example matchMedia('(width > 0px)').matches) that shows a plain message on older browsers.

#### CI-04 · Low · Three different Node versions are in use, none is declared, and the server's Node 20 blocks the next SvelteKit

CI and the Dockerfile build with Node 22, while the documented server install uses Debian 13's own Node 20.19.2, a line that reached end of life upstream in April 2026. package.json has no `engines`, there is no .nvmrc, and the README asks for "Rust, Node.js" without versions.  
**Also:** No minimum Rust or Node version is stated, and the stock versions of Debian 13 are too old for the build or the tests; No minimum Rust version is declared, although the code needs 1.89; The code needs Rust 1.89, but no rust-version is declared and the README does not say it; Tests need Node 22.18 or newer, but no document or package.json engines field says so; The minimum Node and Rust versions are stated nowhere: 'npm test' cannot run on Node 20, and the README only says 'Rust, Node.js'; The Node version the tests need is stated nowhere, and npm test fails on Debian 13's own Node 20; README lists "Rust, Node.js" as prerequisites without versions, and the versions in current Debian and Ubuntu do not work  
**Fix:** Add `engines` (and engine-strict) plus `rust-version`, name the minimum versions in the README, and have deploy/build bring its own Node 22, as it already does for Rust through rustup.  
`package.json:1-32`, `README.md:85` +3

#### CI-05 · Low · Four of the five Rust crates are not rustfmt-clean and nothing records their style, so format-on-save rewrites whole files

Only tilde-pipeline is formatted. The rest follows a wide hand style that no rustfmt.toml or .editorconfig describes, and the TypeScript, Svelte and CSS have no formatter either.  
**Second check:** "Format-on-save rewrites whole files" and "rewrites most of a file" are wrong. rustfmt with default settings would replace 1,737 of 19,584 lines in the four crates (about 9 %), at most 23 % of any one file, and 0 to 2 % of several.  
**Fix:** Choose a rustfmt.toml, format all crates in one commit listed in .git-blame-ignore-revs, and check the whole workspace in CI.  
`docs/ARCHITECTURE.md:1082-1083`, `.github/workflows/ci.yml:60-61` +2 · *already noted in the docs*

#### CI-06 · Low · All toolchains float: CI, servers and the image take whatever Rust stable is current, with `clippy -D warnings` on top

There is no rust-toolchain.toml. CI uses `dtolnay/rust-toolchain@stable`, deploy/build installs `stable`, and the image uses `rust:1-slim-trixie`, `node:22-trixie-slim` and `debian:trixie-slim` without digests.  
**Second check:** 'The same commit gives different server binaries on different nights' holds only between machines or manual rebuilds: tilde-update builds a commit once, keeps it in releases/&lt;commit> and skips the build if version.env is there.  
**Fix:** Commit a rust-toolchain.toml with an exact channel plus clippy and rustfmt, drop RUSTUP_TOOLCHAIN=stable from deploy/build so that the file decides, and raise it on purpose.  
`.github/workflows/ci.yml:29, 58`, `deploy/build:14-15` +1

#### CI-07 · Low · CI uses action majors that target the retired Node 20 runtime, by floating tag, and does not state its permissions

actions/checkout, setup-node and cache are at v4, which GitHub now forces onto Node 24 with a warning on every run, while v7, v7 and v6 exist.  
**Second check:** The facts are right: old majors, a deprecation warning on every run, six mutable refs, no permissions block. The impact is not established.  
**Also:** Actions are referenced by movable tags, two of them from third parties; CI runs third-party actions by movable tags and does not limit the job token; The workflow declares no permissions and leaves the token in .git/config while npm and cargo scripts run; checkout, setup-node and cache are at v4, which targets the retired Node 20 runtime; The GitHub actions in CI target Node 20, which GitHub has retired  
**Fix:** Update to the current majors pinned by commit SHA with the version in a comment, let Dependabot keep them current, and add `permissions: contents: read` at the top.  
`.github/workflows/ci.yml:17, 24, 29 …`

#### CI-08 · Low · The app asks players to copy a doubtful question "para avisar del error", but nothing says where to send it

Ajustes shows the unfair questions with "Cópialas para avisar del error".  
**Fix:** Add an issue template for a wrong word or question and link to it from the Ajustes section and from a short "Found a mistake?" part of the README.  
`src/routes/settings/+page.svelte:396`, `README.md:119-163`

#### CI-09 · Low · No .gitattributes: a Windows checkout gives the shell scripts CRLF line ends, and none of them runs

Git for Windows converts text files to CRLF by default (core.autocrlf=true), and the repository has no .gitattributes to stop it. `set -euo pipefail` then fails on its first use.  
**Fix:** Add a .gitattributes with `* text=auto eol=lf`, or at least `*.sh`, `deploy/*`, `Dockerfile` and `*.pin` with eol=lf.  
`scripts/fetch-content-db.sh:13`, `scripts/setup-tts.sh:10` +2

#### CI-10 · Low · chrono, which decides when Tilde's day starts, is deprecated by its authors

chrono is a direct dependency used for the 04:00 day boundary, the statistics by day and the dates of backups.  
**Fix:** Move day.rs and the few formatting calls to jiff. The existing day tests cover the switch.  
`crates/tilde-app/Cargo.toml:17`, `crates/tilde-app/src/day.rs:10` +2

#### CI-11 · Low · zip 6 and rusqlite 0.37 are old release lines whose security fixes exist only in newer majors

Seven advisories against zip 6.0.0 are fixed only in 9.x, and CVE-2026-119375 in the bundled SQLite 3.50.2 (June 2025) only from rusqlite 0.41.  
**Fix:** Move to zip 9 and rusqlite 0.44 (needs Rust 1.89) in a calm moment, with the backup and restore tests as the check.  
`Cargo.toml:12, 14`, `Cargo.lock:5958, 2256`

#### CI-12 · Low · Downloads in the scripts do not retry a dropped connection and wait forever on a stalled one

Both scripts call curl with `--retry 3` only. curl does not count a transfer cut off half way (exit 18) as retryable without --retry-all-errors, so the 62 MB database or 60 MB voice fails on the first drop and starts from zero next time.  
**Second check:** True for both scripts run by hand; the nightly server update is stopped by systemd after an hour.  
**Fix:** Add `--retry-all-errors --connect-timeout 20 --speed-limit 1000 --speed-time 60` to both curl calls, and `-C -` on the .part file if resuming is wanted.  
`scripts/fetch-content-db.sh:38`, `scripts/setup-tts.sh:44`

#### CI-13 · Low · Pushing to master cancels the CI run of the commit before, so many merges never get a result

The concurrency group is the ref, with cancel-in-progress always true. That suits pull requests, but on master two merges within about four minutes cancel the first one's run.  
**Fix:** Set `cancel-in-progress: ${{ github.event_name == 'pull_request' }}`, and add the commit sha to the group for pushes.  
`.github/workflows/ci.yml:9-11`

#### CI-14 · Low · The shell scripts and the workflow are not linted in CI, although one script runs as root every night

The repository has nine bash scripts, among them tilde-update, which runs as root on the player's server, and they carry shellcheck directives, so shellcheck is evidently used by hand.  
**Fix:** Add a step to CI and check.sh that runs shellcheck on scripts/\*.sh and deploy/{build,install,test.sh,tilde-update}, and actionlint on the workflow.  
`.github/workflows/ci.yml:13-72`, `scripts/check.sh:26-42` +1

#### CI-15 · Low · check.sh ignores an option it does not know and reports that all checks passed

Only the exact word --server is recognised. A typing error skips the server test without a word, and --help starts the full run, which begins by reinstalling node_modules.  
**Fix:** Accept no argument or --server, and print the usage and exit 2 for anything else.  
`scripts/check.sh:49-51`

#### CI-16 · Low · `npm install`, the command the README gives, rewrites package-lock.json on a clean checkout

The lockfile was last written by a newer npm than the one that comes with Node 22, the version CI uses.  
**Fix:** Tell people to run `npm ci` in the README and declare `packageManager` or `engines.npm` for the npm version that writes the lockfile.  
`package-lock.json`, `README.md:98`

#### Info: harmless today

- **CI-17** Package manifests do not guard against publishing and repeat or omit metadata. *Fix:* Add `"private": true` and a description to package.json. `package.json:1-5`, `src-tauri/Cargo.toml:2-7` +3
- **CI-18** tilde-server uses tokio::fs without asking for tokio's fs feature. The manifest enables rt-multi-thread, macros, signal and net. backup_download calls tokio::fs::read, which needs `fs`. *Fix:* Add "fs" to tokio's features in tilde-server. `crates/tilde-server/Cargo.toml:14`, `crates/tilde-server/src/main.rs:262`
- **CI-19** Compiled-in code Tilde has no use for: a second deflate compressor, a second base64 and a root certificate list. *Fix:* Use zip's `deflate-flate2-zlib-rs`, raise base64 to 0.23, and choose ureq's TLS features without webpki-roots. `Cargo.toml:14`, `crates/tilde-app/Cargo.toml:14` +2
- **CI-20** The `check` job has no time limit. The `server` job has timeout-minutes: 30; `check` has none, so a hung test or a stalled download runs until GitHub's default of six hours. *Fix:* Add `timeout-minutes: 20` to the job. `.github/workflows/ci.yml:14-16`
- **CI-21** When the pinned release does not exist, the fetch fails with a bare 404 that names neither the address nor the cause. *Fix:* On failure print the URL and 'has this release been published? scripts/publish-content-db.sh'. `scripts/fetch-content-db.sh:37-38`
- **CI-22** Two fetch-content-db.sh runs at once make one of them fail with a false checksum error. *Fix:* Download to a name made with mktemp in the same folder. `scripts/fetch-content-db.sh:34-47`
- **CI-23** 97 % of a full clone is four old copies of content.db that no commit uses any more. *Fix:* Either accept it and mention `git clone --filter=blob:none` in the README, or purge the path once with git filter-repo while there are no forks. `docs/WORD_DATABASE.md:16-18`, `git history: src-tauri/resources/content.db (blobs 91ac49b, 90333f4, 3ec1adb, 9e9bbe1)` · *already noted in the docs*
- **CI-24** 18 fully merged branches and a leftover `refs/claude-teleport` ref remain on GitHub. *Fix:* Turn on automatic deletion of head branches and delete the merged ones and the stray ref. `GitHub: branches claude/* (18)`, `GitHub: refs/claude-teleport/6873a06d97a96415`
- **CI-25** The ignore files have dead entries and miss what the project's own commands leave behind. *Fix:* Add the icon folders, `*.tsv.tmp`, and in .dockerignore `out`, `docs`, `tests` and `src-tauri/resources/content.db.*`; remove the dead entries and src-tauri/.gitignore. `.gitignore:5, 8`, `src-tauri/.gitignore:3-7` +2
- **CI-26** The flags on the language buttons show as the letters GB and ES in Chrome and Edge on Windows. *Fix:* Leave the flags out, or use a small inline SVG. `src/routes/settings/+page.svelte:196, 206`

## Tests

#### TEST-01 · Medium · The two contract tests check 28 of the 48 wire types, and only their field names

- **Where:** `crates/tilde-app/src/tests.rs:112-133, 135-259, 2711-2793`, `docs/ARCHITECTURE.md:155-161`
- **Problem:** types.rs and contract.ts are kept equal by hand. The tests that should catch drift never look at Profile, LevelInfo, Badge, WordCard, MatchPair, PhraseCard, MixedUp, RoundResult, RoundFeedback, PlacementItem, PlacementAnswer, PlacementResult, ConjRow, CardStateInfo, ImportReport, MinedSentence, SeriesPoint, Settings, TtsInfo or BackupInfo. For the ones they do look at, neither the type, nor null, nor the enum values are compared (SessionKind, UndoReason, BackupKind, promptLang). ARCHITECTURE.md reads as if drift in general were caught.
- **Effect:** A renamed Rust field reaches players as undefined or NaN. A renamed request field such as missedWordIds has #[serde(default)] and would be ignored without any error.
- **Shown by:** In a copy I renamed one wire field in each of 20 places in types.rs, among them reviewsDue, xpGained, missedWordIds, quality, glossEn, answerIndex and wordsMarkedKnown. npm check, npm test and both contract tests passed.
- **Fix:** Generate contract.ts from types.rs (ts-rs or specta) and fail CI on a difference. Or check the JSON of every command against the TypeScript types; a checker of about 100 lines with the compiler API did that here.

#### TEST-02 · Medium · None of the round components' key and focus handling is covered by a test

- **Where:** `tests/keys.test.ts`, `tests/sessionFlow.test.ts`, `src/lib/components/rounds/`, `src/routes/play/PlaySession.svelte`
- **Problem:** The tests cover sessionFlow.ts, keys.ts and grading.ts, but no test mounts a .svelte file, and there is no browser test. What each onKey does with them is untested: whether a round uses activates() or optionFromKey correctly, what Enter does on ✕, where the focus goes after a tile or a replay, whether audio stops between rounds. css.test.ts only reads component sources as text.
- **Effect:** Guards that exist in keys.ts were not applied in five rounds and nothing noticed. Every new round type copies the same handler by hand.
- **Shown by:** grep over tests/\*.ts: only css, badgeQueue and install mention svelte, and none mounts a component. The Ctrl+digit, Enter-on-✕, review-card, Build, dictation-focus and late-audio defects in this list all pass the 218 green tests.
- **Fix:** Add a small Playwright or vitest-browser suite that intercepts session_start with one crafted round per type and checks modifiers, repeat, Enter on ✕, focus after the answer and exactly one submit.

#### TEST-03 · Medium · No automated test ever opens a screen

- **Where:** `tests/`, `scripts/check.sh:28-31`, `.github/workflows/ci.yml:37-40`, `src/routes/`
- **Problem:** The frontend tests load modules of src/lib only. Nothing covers what lives in the route files: Home's redirect to placement, restore and reset in Ajustes, Explorar's history on a phone, the paging in Frases, the sidecar's keys. No check would notice a screen that throws when it is drawn.
- **Effect:** The dozen screens can break in ways that only a person playing will see.
- **Shown by:** No test imports or mentions src/routes. CI runs check, test and build with no browser. Most of the behaviour bugs in this list were found with short Playwright scripts against tilde-server.
- **Fix:** Add a small Playwright smoke run to CI: open each route with an empty and a seeded profile against tilde-server and fail on a pageerror or a missing h1; then the flows above.

#### TEST-04 · Medium · The server's tests pass with a password check that accepts any password of the right length

- **Where:** `crates/tilde-server/src/tests.rs:138-140`, `crates/tilde-server/src/main.rs:352-354`
- **Problem:** The only wrong password that is tried, `wrong`, has another length than the right one, so only the length comparison in `same()` is tested. A slip in the byte comparison would open the server to anyone who guesses the length, and all tests would stay green. No other test covers it: deploy/test.sh only checks that a request with no password gets 401.
- **Effect:** The one function that keeps strangers out can break without any check failing, and every push to master reaches the servers the same night.
- **Shown by:** cargo mutants on tilde-server, all 63 mutants run: `|` changed to `&` in `same` (the result is then always 0, so every password of equal length is accepted) is MISSED, as are `|` to `^` and `&&` to `||` in the same function.
- **Fix:** Add wrong passwords of the same length to the test: one that differs in the first byte, one in the last, and one with two differences that cancel out under xor.

#### TEST-05 · Medium · Most of what the backend reports to the screens is tested by nothing: 39 of 49 deliberate faults pass every tilde-app test

- **Where:** `crates/tilde-app/src/lib.rs:699-756, 1022-1075, 1156-1196`, `crates/tilde-app/src/session/score.rs:31-167`, `crates/tilde-app/src/session/placement.rs:109`
- **Problem:** Each fault was a one-line change to a rule. These can be broken without a red test: 11 badges can never be earned; Difícil and Fácil on a review card are graded as Bien; a missed round pays full XP and the combo adds nothing; the MCER thresholds are off by a factor of three; Inicio shows no level name, no progress to the next level and no badges; the phrase search finds nothing; a word card swaps repetitions and lapses and shows no strength; a subtitle line needs 60 % known words, not 35 %, to count as Spanish; the game mix is sorted backwards; Solo repaso has three cards; a missing voice is reported as present.
- **Effect:** These are the numbers a player sees every day, and a slip in any of them would ship.
- **Shown by:** All 39 were switched on together in a copy: the 261 tilde-app tests and the 4 smoke tests passed. The other ten faults were caught.
- **Fix:** Test the values themselves: one table of badge conditions at the limit and just below it, one profile with known answers whose profile_get, stats_get and word_detail are compared field by field, and one review card per grade.

#### TEST-06 · Low · Every app test has a 30-second wall-clock limit, and on a busy machine a healthy test fails with 'deadlock?'

with() gives a test 30 seconds of real time, including opening the word database, and reports a timeout as 'command did not return (deadlock?)'.  
**Fix:** Raise the limit to several minutes, since it only has to end a real hang, and say in the message that a slow machine can cause it.  
`crates/tilde-app/src/tests.rs:72-87`

#### TEST-07 · Low · All 25 frontend test files start with @ts-nocheck, so 'npm run check' covers none of them and fixtures can drift from contract.ts unnoticed

The files are inside the tsconfig but switched off, because @types/node is not installed.  
**Fix:** Add @types/node as a dev dependency, drop the header file by file, and build fixtures with 'satisfies Round', 'satisfies Story' and so on.  
`tests/sessionFlow.test.ts:1`, `tests/stories.test.ts:1` +2 · *already noted in the docs*

#### TEST-08 · Low · No test checks the argument names in api.ts or that a command exists in the desktop shell, though SERVER.md says a test fails

every_command_the_screens_call_is_answered passes null as the arguments, so nothing runs and wrong argument names go unnoticed.  
**Second check:** SERVER.md does not clearly promise a test for the desktop side: "a test fails if it is missing" refers to the line in the commands! table, and that is tested.  
**Fix:** Compare three lists in one test: the invoke calls in api.ts with their argument keys, the commands! table, and the Tauri functions with generate_handler!.  
`crates/tilde-server/src/tests.rs:78-93`, `src-tauri/src/lib.rs:352-394` +1

#### TEST-09 · Low · A lesson file that isn't listed in FILES is noticed by no test

Stories have the test every_file_is_in_the_list, which compares the folder with FILES.  
**Fix:** Add the same folder check for crates/tilde-app/lessons/.  
`crates/tilde-app/src/tests/lessons.rs:45-80`, `crates/tilde-app/src/lessons.rs:48`

#### TEST-10 · Low · The smoke test for speech checks nothing, and depends on the machine's engines and a shared /tmp folder

tts_fallback_is_safe runs Tts::discover on the system temp folder and throws the answer away.  
**Fix:** Use a private temporary folder and assert something, for example that the result is None or starts with 'UklGR'.  
`crates/tilde-app/tests/smoke.rs:111-116`

#### TEST-11 · Low · Most badge conditions and the game-mix cut have no test: disabling 13 of them leaves the app's tests passing

No test names ten-sessions, fifty-sessions, words-500, words-1000, minutes-60/300/900/1800, combo-25, conjugation-master, listener, sidecar-hour, return-trip or mined-50, and none checks what game_mix leaves out.  
**Second check:** The list has 14 badges, not 13, so the title should say 14. Three more can be disabled without any test noticing: words-200 (tests.rs:1667 only checks that it is NOT given), perfect-session (tests.rs:1921 only the negative) and first-mined (db.rs only inserts it as fixture data).  
**Fix:** Add one table-driven test that seeds events and round_log just below and at each threshold and calls session_finish, a return-trip test with story, abandoned and empty sessions, and a game_mix test with more than six types.  
`crates/tilde-app/src/lib.rs:690-747, 1177-1179, 1390`, `crates/tilde-app/src/session/score.rs:104-109`

#### TEST-12 · Low · Rules that keep a phrase question fair are not tested: four mutations of session/phrases.rs pass

`a_question_on_a_phrase_has_one_right_answer` checks only for ALIKE and shared gloss parts, and skips the options of verb phrases altogether.  
**Second check:** The test does not skip verb phrases altogether: when the options are meanings, theirs are checked too, and all options must read differently.  
**Fix:** Add a test that for every gap no other option's gloss is in the English sentence, that a verb phrase's options all come from verb phrases, and that the first rivals share the shape when enough do.  
`crates/tilde-app/src/session/phrases.rs:124-137, 184-194`, `crates/tilde-app/src/session/tests.rs:1387-1423`

#### TEST-13 · Low · Rules of the subtitle parser and the level tables that no test covers

Untested: dropping mostly-capitals lines (a decision recorded in STATUS.md), the '♫' mark, ASS '{\an8}' codes, the 220-byte and 12-second cuts, the 40-word limit, and every abbreviation but 'Sr.'.  
**Second check:** first-mined is named in a Rust test: the migration test in db.rs seeds it as a row and checks that it is kept.  
**Fix:** Add one table test for is_noise and tags, one for each cut, one asserting the CEFR and level boundaries (1000/1001, 499/500, 4500), and one that drives each badge's threshold.  
`crates/tilde-core/src/srt.rs:77-78, 240-248, 299-301 …`, `crates/tilde-core/src/lib.rs:8-16, 39-56` +1

#### TEST-14 · Low · No test runs api.ts, the only way every screen reaches the backend

httpInvoke and invoke have untested behaviour that everything depends on: the server's message is thrown as a string, a broken body or HTML with status 200, a refused connection, the 30 s timeout and the clearing of its timer.  
**Fix:** Move httpInvoke and the timeout wrapper into a module without runtime imports that takes fetch and the clock as arguments, and test the five cases.  
`src/lib/api.ts:49-78`, `docs/ARCHITECTURE.md:1041`

#### TEST-15 · Low · mic.ts and the wiring in Speak.svelte have no automated test

tests/recorder.test.ts drives the state machine with a pretend microphone.  
**Fix:** Move the open/hidden/dialog rules into recorder.ts behind a dependency, and add a node test for openMic with fake mediaDevices and MediaRecorder classes, as speaker.test.ts does for Audio.  
`src/lib/mic.ts:21-101`, `src/lib/components/rounds/Speak.svelte:135-176` +1

#### TEST-16 · Low · `load_tatoeba`, the difficulty level and parts of `pick` are untested: a loader that returns nothing passes every test

No test parses a line of the snapshot, so a wrong column order, a lost author or an empty result would go unnoticed until somebody reads the build.  
**Second check:** The pipeline's own tests miss it, but an empty result, swapped columns or lost authors would not go unnoticed after a rebuild: tilde-app's tests run on the new content.db and check every lesson sentence with its author, and an example for each of the top 2,000 words.  
**Fix:** Add a test for `load_tatoeba` with an owned, an unowned (\N) and a malformed row, make it fail on malformed rows, and add one ordering test each for `level`, coverage and the Wiktionary rule.  
`crates/tilde-pipeline/src/sentences.rs:36-53, 713-719, 776-778 …`, `crates/tilde-pipeline/src/phrases.rs:36-43, 159`

#### TEST-17 · Low · Health check, body limit, shutdown and start settings have no unit test

Nothing in tests.rs runs `healthcheck()`, `shutdown()`, `main()`, `env_path()` or `Ntfy::from_env()`, or a body near the 256 MB limit.  
**Fix:** Test `healthcheck` against a real listener with `127.0.0.1`, `0.0.0.0`, `[::]` and `localhost`, and with a 503.  
`crates/tilde-server/src/main.rs:402-424, 389, 426-445 …`, `crates/tilde-server/src/ntfy.rs:34-36`

#### TEST-18 · Low · The safety-relevant I/O of the pipeline has no test: registry saving, the database read-back, refresh, check, downloads and the per-million scaling

All tests still pass when: Registry::save does nothing; Registry::knows always says false (every word past the 12,000th would be dropped) or true; db::read_words returns nothing (no report …  
**Fix:** Add tests for save and load of a registry file, write then read_words, a snapshot/read round trip …  
`crates/tilde-pipeline/src/ids.rs:65, 97, 165-172`, `crates/tilde-pipeline/src/db.rs:108-128` +3

#### TEST-19 · Low · The risky paths of the updater have no test: an interruption, another address or data directory, two runs at once

deploy/test.sh covers a good update, one that breaks the progress, one that doesn't build and a busy port, always with the default settings, one run at a time, and no kill of the updater.  
**Fix:** Add steps to test.sh: `systemctl stop tilde-update` and a machine kill while `starts` waits, TILDE_ADDR=localhost:8080, TILDE_DATA_DIR elsewhere, and two overlapping runs of the breaking version.  
`deploy/test.sh:143-253`, `docs/STATUS.md:421-425`

#### TEST-20 · Low · No check looks at accessibility: axe finds problems on every session screen and nothing in the tests, check.sh or CI would show them

The 218 frontend tests exercise plain functions and app.css. No test renders a page, so names, roles, focus after a round, live regions and contrast are unchecked.  
**Second check:** Corrected title: "Nothing checks accessibility at run time: axe finds violations on every session screen, and no test, check.sh or CI step would show them".  
**Fix:** Add one Playwright + axe run (every route, every round type before and after an answer) to the checks, with a few assertions about focus and the live region, and list what was never checked in STATUS.md.  
`scripts/check.sh`, `package.json` +2

#### TEST-21 · Low · No test notices if Tilde counts days in UTC instead of where the player is

The zone-dependent helpers are tested with zones passed in by hand, but the public functions that the app calls (since, until, today, in_days, and words_by_day in stats_get) fix &Local themselves, and no test checks that.  
**Fix:** Add one test that runs in a process with TZ set to a zone far from UTC and checks that in_days(1), or a stats label, falls at 04:00 there.  
`crates/tilde-app/src/day.rs:40-58, 123-131`, `crates/tilde-app/src/lib.rs:1368` +2

#### TEST-22 · Low · Nothing tests the browser side of an update

Updates are automatic every night, and open pages depend on loadNewest, the 404 for old chunks and `no-store`. Only the headers and the 404 are tested.  
**Fix:** Let loadNewest take `check` and `reload` as arguments so that node --test can cover it, and add one Playwright check in CI that swaps two builds under an open page.  
`src/lib/newest.ts:9-11`, `src/routes/+layout.svelte:18-21` +2

#### TEST-23 · Low · One in four small code changes in src/lib goes unnoticed by the frontend tests, although line coverage reads 96 %

Of 1,514 one-token mutants 385 survive. Among them: UTF-16 big-endian files are never decoded in a test, the shuffle in deal.ts can do nothing at all, and the header of a recorded clip can be wrong in every field.  
**Fix:** Add tests for decode.ts line 10, for deal.ts (the order changes) and for the WAV header. sfx.ts can stay as it is.  
`tests/`, `src/lib/decode.ts:10` +4

#### Info: harmless today

- **TEST-24** One server test cannot pass on Windows because it deletes database files that are still open. *Fix:* Drop the site before damaging its files, or work on a copy of the data directory. `crates/tilde-server/src/tests.rs:290-325`
- **TEST-25** Tests that go 'a day later' by subtracting 86,400 seconds fail around clock changes in a DST zone. *Fix:* Shift by calendar days with a helper in day.rs, or run these tests with a fixed zone. `crates/tilde-app/src/session/ladder.rs:155-158`, `crates/tilde-app/src/tests/stories.rs:320-321` +2
- **TEST-26** day.rs is tested with a zone that orders a repeated hour the opposite way from chrono's Local. *Fix:* Make the test zone answer as chrono does, and pick the smaller timestamp of the two explicitly instead of using .earliest(). `crates/tilde-app/src/day.rs:26-30, 83-94`
- **TEST-27** svelte-check warnings, its accessibility rules included, never fail a check, and check.sh throws them away. *Fix:* Add --fail-on-warnings to the script. It passes on the current code. `package.json:11`, `scripts/check.sh:17-32`

## Code structure and leftovers

#### CODE-01 · Low · About twenty wire fields, one argument and two constants are never used

No screen reads LevelInfo.xpIntoLevel and xpForNext, Profile.wordsLearning, badgesCount and targetLang, RoundFeedback.correctAnswer (worked out for every answer) …  
**Also:** Fields on the wire that no screen reads, some always the same value; 19 contract fields plus every round's wordId are sent and maintained but never read by the UI; Wire fields and exports that nothing reads  
**Fix:** Remove them, or use them where that was the intention.  
`src/lib/contract.ts:14-15, 31, 40 …`, `crates/tilde-app/src/session/score.rs:42-56` +3

#### CODE-02 · Low · A new round or session kind falls through wildcard arms, and the doc's checklist omits those places

Each generator returns (Round, &'static str) with the type typed by hand beside the enum, kept in a vector parallel to rounds and grades.  
**Second check:** Labels and most NOT_ANSWERED slips don't pass silently: every_logged_round_type_has_a_label and a_round_is_answered_if_it_grades_something_and_only_then catch them.  
**Fix:** Derive the logged type from the variant (with 'phrase' as a method), drop the wildcard arms, type GAME_LABELS by a union, add an else branch in PlaySession, and complete the checklist.  
`crates/tilde-app/src/session/mod.rs:475, 235`, `crates/tilde-app/src/session/score.rs:11, 85` +7

#### CODE-03 · Low · Round components are copies of each other, and fixes reach only some of them

There is no shared typed-answer box, option grid, example line or 'Spanish with its English' block.  
**Fix:** Extract TypedAnswer, OptionGrid, Example and a bilingual text component, and build the rounds from those.  
`src/lib/components/rounds/Conjugation.svelte:84, 45`, `src/lib/components/rounds/Write.svelte:74` +7

#### CODE-04 · Low · Numbers the backend owns are written again in UI texts and other modules, with nothing tying them

Unlike the tense keys and noun endings, which a test compares with the Rust source, these copies are unguarded: 5 check questions (CHECK_ROUNDS), 10 lesson questions (LESSON_ROUNDS) …  
**Fix:** Send the numbers over the wire, as LessonInfo.questions already is, or extend the source-comparison tests to them.  
`src/lib/tenses.ts:119`, `src/routes/grammar/+page.svelte:17, 182` +12

#### CODE-05 · Low · promptLang says "en" for prompts that are Spanish definitions, so the UI has to guess

choice_round sends prompt_lang "en" whenever a meaning is the prompt, also under 'Español primero', where the prompt is a Spanish definition.  
**Fix:** Send what the prompt is (word or meaning) and its real language from meaning_lang(), and rename the .en fields to `meaning`.  
`crates/tilde-app/src/session/rounds.rs:53`, `src/lib/components/rounds/Choice.svelte:28` +2

#### Info: harmless today

- **CODE-06** Three code comments describe the wrong item or an old rule. The doc comment of key_words ('The words of text as a search compares them...') is stuck on top of that of the constant NOT_FOUND, and key_words has none. (Also: Several code comments no longer match the code or stand on the wrong item; Stale or misplaced comments and doc lines; The comment for `key_words` sits on the constant `NOT_FOUND`; The doc comment of key_words() sits on the NOT_FOUND constant; The doc comment of the test helper at_version is attached to in_memory; The comment on gradeForm translates 'habló' as 'they spoke'.) *Fix:* Move the two comments to their functions and update the third to 'easiest first, by the rarest word'. `crates/tilde-app/src/content.rs:699-702, 344-348`, `crates/tilde-app/src/db.rs:412-414`
- **CODE-07** Dead code and data that no check in the project reports. Unused import Round in api.ts. describe and tenseNamed are exported but used only in their own files. --color-night-600 is never used. (Also: Rust items that nothing in the app uses: constants, a query, a matcher, subtitle fields; Leftovers in the frontend that no check reports; `ContentDb::is_verb` and the index `idx_words_key` are used by nothing but their own tests; idx_words_key serves no query, though a test claims searches rely on it; phrases.key is unread; Unused code in tilde-core and fields sent to the page that nothing reads; Leftovers in the screens and in what is sent to them.) *Fix:* Remove them, or put the matcher and is_verb behind cfg(test). `src/lib/api.ts:14`, `src/lib/errors.svelte.ts:8` +8
- **CODE-08** Progress columns and values that are written, or never filled, and never read. (Also: Scheduler fields are written or sent but never read, and the card state calls a third straight miss 'review'; Dates that are stored or sent but never used: reviews.delta_s, a mined sentence's createdAt, a badge's earnedAt value; content.db has columns and meta rows that nothing reads.) *Fix:* Stop writing frontier_rank, mark kind_label #[serde(default)] and then drop it, and note the dead columns beside the migrations. `crates/tilde-app/src/db.rs:27`, `crates/tilde-app/src/lib.rs:120, 1154` +1
- **CODE-09** `ReadingIndex::can_read` says no to readable sentences near the end of the list (binary search over an unsorted array). *Fix:* Search only the first `sentences.len() - brought.len()` rows, and add a test that every id is found. `crates/tilde-app/src/reading.rs:380-385, 416-419`
- **CODE-10** The screens can't be run with hot reload against tilde-server. In a browser api.ts posts to /api/\* on its own address, but `npm run dev` has no server.proxy. *Fix:* Add server.proxy: { "/api": process.env.TILDE_SERVER ?? "http://127.0.0.1:8080" } and a line in SERVER.md. `vite.config.js:17-32`, `docs/SERVER.md`
- **CODE-11** `TenseSet` has room for exactly the eight tenses there are; a ninth would wrap around. *Fix:* Use `u16`, or add `const _: () = assert!(TENSES.len() <= 8);`. `crates/tilde-app/src/tenses.rs:54-74`, `docs/ARCHITECTURE.md ("Where common changes go")`
- **CODE-12** "Checked for again when the next session ends" is not true for the badges about one session. *Fix:* Put the badge writes in one transaction with the final event update, or say which badges are not checked again. `crates/tilde-app/src/lib.rs:670-672`, `docs/ARCHITECTURE.md:270-273`
- **CODE-13** gen_sidecar's query for due cards adds nothing: they are always the head of the other list. *Fix:* Drop the due query and the de-duplication. If due words should come first, take them before filling up from the rest. `crates/tilde-app/src/session/mod.rs:506-519`
- **CODE-14** Target-language plumbing is dead, yet settings_set rejects a call without targetLang. *Fix:* Drop targetLang from Settings and Profile together with the constant, or give it a serde default until it means something. `crates/tilde-core/src/types.rs:6, 817`, `crates/tilde-app/src/lib.rs:137, 209` +1 · *already noted in the docs*
- **CODE-15** Start-up steps and the poison-proof lock are copied between the two shells. *Fix:* Move the sequence into a function in tilde-app that returns the state and what to tell the player, and export .locked() or accessor methods. `src-tauri/src/lib.rs:299`, `crates/tilde-server/src/main.rs:368, 71, 281` +2
- **CODE-16** tilde-app/src/lib.rs mixes commands with statistics, mining, badge rules and undo; badge rules sit in four functions. *Fix:* Move stats, mining and badges into modules, define a badge as one record with its condition, and share the two count queries. `crates/tilde-app/src/lib.rs:635, 1315, 1122 …`, `crates/tilde-app/src/session/score.rs:111, 167, 125` +1
- **CODE-17** The app and the pipeline split sentences into words by different rules where a digit touches a letter. *Fix:* Put one Spanish tokenizer in tilde-core, with offsets, and use it in both crates. `crates/tilde-app/src/reading.rs:19`, `crates/tilde-pipeline/src/sentences.rs:58` +1
- **CODE-18** One name for two things, and mixed naming styles in the API wrapper. KNOWN_ALREADY is the grade 4 in sessionFlow.ts and ten days of stability in ladder.rs, while the backend writes the grade as a bare Some(4). *Fix:* Rename one of each pair, give the grade a constant in Rust, and pick one pattern for api.ts. `src/lib/sessionFlow.ts:86`, `crates/tilde-app/src/session/ladder.rs:20` +6
- **CODE-19** The 500 XP per level is written in three places, although ARCHITECTURE.md says the levels live in tilde-core only. *Fix:* Have level_for_xp also return the XP into the level and the XP needed for the next, and use it everywhere. `crates/tilde-core/src/lib.rs:53`, `crates/tilde-app/src/lib.rs:195` +1

## Documentation

#### DOC-01 · Medium · SERVER.md's way back to an older version leaves a Tilde that looks healthy and can save nothing if the restored file belongs to root

- **Where:** `docs/SERVER.md:193-197, 43`
- **Problem:** The manual rollback says to stop Tilde, put the zip's `user.db` in place of `tilde_user.db` and delete the -wal/-shm files. The steps are done as root, but Tilde runs as the user `tilde`, and ownership is never mentioned. If the file is extracted and moved into place, it is owned by root. Tilde then starts, /healthz answers ok, and every save fails. The section also doesn't say how to open the zip: `unzip` is not in the apt line and a plain debian:trixie has neither unzip nor python3.
- **Effect:** Somebody who is already recovering from a bad update ends up with a server that passes its health check but loses every answer until they find the ownership problem.
- **Shown by:** Ran tilde-server as `nobody` with a root-owned 0644 tilde_user.db in a data dir it owns: it started, /healthz returned {"ok":true}, and word_mark_known returned 422 "No se pudo guardar tu progreso: attempt to write a readonly database".
- **Same root, also seen as:** SERVER.md's steps for going back to an older Tilde leave out the file's owner and a tool to open the zip; SERVER.md's way back to an older version can leave a progress file that Tilde may not write
- **Fix:** Give exact commands: install unzip, stop tilde, extract user.db, `install -o tilde -g tilde -m 600 user.db /var/lib/tilde/tilde_user.db`, remove -wal and -shm, start tilde.
- *open pull request 23 says it fixes this*

#### DOC-02 · Low · Three numbers in STATUS.md describe the word database before the 2026-12-30 rebuild

"17 words flagged vulgar among the 3,000 commonest" is 8 now. "68 of the 3,000 commonest are left" (under 15 in 100 examples showing the gloss) is 33 now.  
**Also:** Statements about the curation are out of date in STATUS and in the header of glosses.tsv; STATUS says no gloss ends in "…", but two do  
**Fix:** Recompute the figures, date them, and add rows for eleno and enchufado in glosses.tsv.  
`docs/STATUS.md:302-303, 329-330, 337-338`

#### DOC-03 · Low · The HTTP side of tilde-server is only partly documented

SERVER.md describes `POST /api/<command>` as the way a browser talks to the server.  
**Fix:** Add a short table of endpoints and rules, and `docker exec tilde tilde-server test-message` to the ntfy section.  
`docs/SERVER.md:270-276`, `crates/tilde-server/src/main.rs:17-19, 216-221, 386-389`

#### DOC-04 · Low · The comment on due_after says what was forgotten comes back the same day; that is true only for words that were hardly learned

due_after documents 'What was forgotten comes back after some hours, on the same day if there is time', and ARCHITECTURE says a card 'that was missed' is due after that many hours.  
**Second check:** The comment on due_after (deck.rs:90-94) is wrong for almost every lapse, as reported. ARCHITECTURE.md:582-585 is not wrong: it says 'A card that FSRS wants back within half a day, one that was missed, is due after that many hours', which is conditional on FSRS asking for under half a day and matches the code.  
**Fix:** Correct the comment and ARCHITECTURE, or cap the first interval after a lapse at one day if same-day or next-day relearning is what is wanted.  
`crates/tilde-app/src/deck.rs:90-94, 379-381`, `docs/ARCHITECTURE.md:582-585`

#### DOC-05 · Low · STATUS.md says nothing more needs saving to train FSRS on the player's own data, but marking and resetting words is not recorded

The decision to postpone optimising says 'Nothing needs saving for it that isn't saved already.'  
**Second check:** The STATUS sentence is wrong and the events are not logged, but 'the missing facts cannot be recovered later' goes too far.  
**Fix:** Log these events now (a row in reviews with a special grade, or a small table with word, time and kind) and correct the statement.  
`docs/STATUS.md:169-175`, `crates/tilde-app/src/deck.rs:241-254, 246-248` +1

#### DOC-06 · Low · ARCHITECTURE.md still opens with "Tilde is a desktop app with no server" and says nothing goes over the network

The first section says that Tilde has no server, that the UI and the Rust side talk only through Tauri commands, and that ntfy messages are the one exception to nothing going over the network.  
**Fix:** Open with the two shells, desktop and web, and limit the no-network statement to the desktop app.  
`docs/ARCHITECTURE.md:9-15`

#### DOC-07 · Low · ARCHITECTURE.md's ladder table says a word on `Hear` is "also" asked in the new ways, but reading the word and picking its meaning stops there

The rows build on each other with "also", which says that `Meet`'s round goes on. In the code Game::Read belongs to the lowest rung only; on `Hear` and above a session never deals it.  
**Second check:** In Quick, Standard and Deep sessions a word on `Hear` or above is no longer asked by reading it and picking its meaning, so 'also' in the table is wrong.  
**Fix:** Drop "also" from the Hear row, or say that reading the word is asked on Meet only.  
`docs/ARCHITECTURE.md:390-395`, `crates/tilde-app/src/session/ladder.rs:57-65`

#### DOC-08 · Low · The browser version tells players to mount a volume for backups, and SERVER.md never says how

Ajustes says "Para guardarla en otro sitio, monta ahí un volumen", and a comment in the server names &lt;data>/backups.  
**Fix:** Add the two ways: a mount point on /var/lib/tilde/backups owned by `tilde`, and `-v ...:/data/backups`.  
`src/routes/settings/+page.svelte:311`, `docs/SERVER.md:185-200` +1

#### DOC-09 · Low · ARCHITECTURE.md's how-to table sends the curator to exclude.txt or inflections.txt for words already in the list, which deletes them and hides players' cards

Either file alone removes a shipped word from content.db, although the same document says no word ever leaves the list.  
**Fix:** Point words that have shipped to uncounted.txt, keep exclude.txt for words that never did, and stop the build when a word with a shipped id would leave.  
`docs/ARCHITECTURE.md:1103, 1105, 905-912`, `crates/tilde-pipeline/curation/uncounted.txt:1-9`

#### Info: harmless today

- **DOC-10** ARCHITECTURE.md says a normal session has one or two dictations; it has at most one. (Also: ARCHITECTURE is wrong on match rounds in quick sessions and on dictations in normal ones.) *Fix:* Write "once at most, or twice in a deep one", as for speaking. `docs/ARCHITECTURE.md:558-561`
- **DOC-11** Two stale facts: ci.yml gives the old size of the word database, and the repository map leaves out the lessons folder. *Fix:* Correct the number and add the two rows. `.github/workflows/ci.yml:43`, `docs/ARCHITECTURE.md:44-65`
- **DOC-12** CONTENT_DB_REPO is read by three scripts and documented nowhere, and the pin does not record which repository it belongs to. *Fix:* Document it in the three headers and in SERVER.md's paragraph about following another repository, or store the repository in the pin. `scripts/fetch-content-db.sh:11-18`, `scripts/publish-content-db.sh:15` +1
- **DOC-13** 'Known' is described as 'expected to be remembered three weeks from now', but it is measured at the last answer and never fades. *Fix:* Correct the comment and ARCHITECTURE ('three weeks after the last answer'), or compute retrievability at the present moment. `crates/tilde-app/src/deck.rs:10-14`, `docs/ARCHITECTURE.md:440-442`
- **DOC-14** Docs and a comment still say that a word's card shows its first example, and describe an older order. *Fix:* Rewrite check 2 to read all readable examples of the common words, and correct the comment in content.rs. `docs/STATUS.md:347-349`, `crates/tilde-app/src/content.rs:344-347` +2
- **DOC-15** STATUS.md says two lists tell which nouns have a wrong article, but the list mixes them with nouns that are right. *Fix:* Split the group into two, with a comment each, or name the wrong ones in STATUS.md. `docs/STATUS.md:309-314`, `crates/tilde-app/src/session/articles.rs:23-27`
- **DOC-16** "Every round" is said to get four options from one builder, but fill-in-the-gap rounds have their own and may show three. *Fix:* Limit the statement to choice, listening, phrase and placement rounds, and name cloze and grammar as exceptions. `docs/ARCHITECTURE.md:519-524`, `docs/STATUS.md:25` +2
- **DOC-17** The documents tie automatic backups to sessions only; finishing a story writes one too. *Fix:* Say "after every session or story". `docs/ARCHITECTURE.md:724`, `docs/SERVER.md:187-188` +3
- **DOC-18** `tests/` means three different folders in ARCHITECTURE.md. The map gives `tests/` as the frontend tests. Later `tests/lessons.rs`, `tests/progression.rs` and `tests/stories.rs` are in crates/tilde-app/src/tests/, while crates/tilde-app/tests/ also exists and holds only smoke.rs. *Fix:* Write the full path the first time each is named. `docs/ARCHITECTURE.md:68, 474, 513 …`
- **DOC-19** STATUS.md's recipe for a virtual screen uses a fixed display and never checks that it started. *Fix:* Let Xvfb choose with -displayfd and stop if it isn't running. `docs/STATUS.md:352-363`
- **DOC-20** The docs give TZ the wrong job: Ajustes shows backup times in the browser's zone, and the Dockerfile leaves out reviews. *Fix:* Correct both texts, or show the file name beside the time in Ajustes. `docs/SERVER.md:249`, `Dockerfile:48-49` +1
- **DOC-21** ARCHITECTURE says whatever counts days asks day.rs, but the tricky-words window counts 60 times 24 hours. *Fix:* Use the start of the day 60 days ago from day.rs, or name the exception in the document. `docs/ARCHITECTURE.md:580-586`, `crates/tilde-app/src/session/tricky.rs:20-21, 64-67`

## Licences, credits and privacy

#### LIC-01 · Medium · The word database drops the authors of 64,419 Tatoeba translations and gives 1,094 phrase examples no source at all, while the app and docs say every author is named

- **Where:** `crates/tilde-pipeline/src/sentences.rs:40`, `crates/tilde-pipeline/src/phrases.rs:17, 174`, `crates/tilde-pipeline/src/db.rs:69, 208`, `crates/tilde-pipeline/src/main.rs:44-45` +3
- **Problem:** Each Tatoeba pair is two works, a Spanish sentence and an English one, usually by different people and both CC BY 2.0 FR. The source snapshot has both numbers and both authors, but load_tatoeba matches `[id, es, author, _, en, _]` and throws the English number and author away. The `phrases` table stores example_es/example_en with no source, number or author. The lesson file also names only the Spanish writer. The in-app credits ('the database names the author of each') and CONTENT_LICENSE.md ('names the author and number of each') are therefore wrong.
- **Effect:** The published content.db (a public release asset, 68 downloads) redistributes tens of thousands of CC BY texts without the attribution the licence asks for, and states the opposite.
- **Shown by:** Joined content.db with the pinned tatoeba-es-en.tsv.gz. Of 73,213 pairs, 64,419 have an English sentence by a different, named author who appears nowhere in that row, and another 3,370 are unowned.
- **Second check:** Small number fixes: there are 1,973 distinct English authors, 1,632 of them credited nowhere (the reviewer counted the unowned marker \N as an author). 626 phrase examples are in no row of `sentences` (628 if only its Tatoeba rows count).
- **Fix:** Keep the English number and author (for example en_reference and en_author in `sentences`) and add source, reference and author columns to `phrases`. Show or list them, and until then correct the two sentences that claim every author is named.

#### LIC-02 · Low · The desktop installer ships content.db without its licence notice, so the TUBELEX BSD text is missing

`bundle.resources` lists only resources/content.db. CONTENT_LICENSE.md, which holds the TUBELEX copyright notice, conditions and disclaimer that BSD-3-Clause requires with a redistribution, is left out.  
**Also:** No package carries third-party notices, and the desktop one ships the word database without its licence file; The installed package carries no licence texts, though it contains the CC BY-SA word database; The .deb carries no license or attribution file, and its menu entry has no category  
**Fix:** Add resources/CONTENT_LICENSE.md and LICENSE to `bundle.resources` (and set the bundle's licence and copyright fields), attach CONTENT_LICENSE.md to each content-db release, and show the full text in Créditos.  
`src-tauri/tauri.conf.json:50`, `src-tauri/resources/CONTENT_LICENSE.md:22-56` +1

#### LIC-03 · Low · The microphone stays on behind a hidden page if the page is hidden while the microphone is still opening

onVisibility cancels only when the state is 'recording'. If the player taps Grabar and switches tab or app while the state is still 'asking' (a slow or Bluetooth microphone, a permission prompt), nothing is cancelled.  
**Second check:** The defect is real, but two details are wrong. (1) A permission prompt does not lead to it in Chromium.  
**Fix:** Cancel in the 'asking' state as well, or check document.hidden in start() after `deps.open()` settles.  
`src/lib/components/rounds/Speak.svelte:167-171`, `src/lib/recorder.ts:92-117`

#### LIC-04 · Low · The CC BY 2.0 FR licence is named everywhere and linked nowhere, and the in-app credits have no links at all

CC BY 2.0 asks for a copy of the licence or its address with every copy of the work. README, CONTENT_LICENSE.md and the credits stored in the database all say 'CC BY 2.0 FR' with no address.  
**Second check:** The missing CC BY 2.0 FR address is real in all three places. 'A player cannot follow it to the sources' is overstated: the paragraph spells out github.com/hermitdave/FrequencyWords, github.com/naist-nlp/tubelex, en. and es.wiktionary.org, tatoeba.org and the by-sa/4.0 address, and nothing in the app disables text selection.  
**Fix:** Add https://creativecommons.org/licenses/by/2.0/fr/ in all three places, and show the credits as a list with a working link for each source and licence.  
`crates/tilde-pipeline/src/main.rs:38-48`, `src-tauri/resources/CONTENT_LICENSE.md:13` +2

#### LIC-05 · Low · The speech parts' licences are never mentioned: Piper's download contains GPLv3 espeak-ng, and the voice was finetuned from one with its own licence terms

README lists the voice as 'Piper with the es_ES-davefx-medium voice' with no licence, unlike every other source.  
**Fix:** State the licences of Piper, espeak-ng and the voice in README and Créditos, have setup-tts.sh install the MODEL_CARD and licence texts, and read the Lessac terms and record the decision in STATUS.md.  
`scripts/setup-tts.sh:1-12`, `Dockerfile:33-44, 56` +2

#### LIC-06 · Low · Nothing says what Tilde stores about the player or how to remove it on uninstall

Removing the desktop package leaves ~/.local/share/com.tazwinator.tilde (progress, backups, audio, WebKit data), ~/.local/share/tilde/tts and any chosen backup folder.  
**Second check:** The title overclaims. What is stored is described: ARCHITECTURE.md has a table of everything in tilde_user.db, and SERVER.md ('What is where', 'Your progress') names /etc/tilde.env with the password and /var/lib/tilde.  
**Fix:** Add a short section, 'What Tilde keeps and how to remove it', to README and SERVER.md.  
`README.md`, `docs/SERVER.md:63-78`

#### LIC-07 · Low · Sentence credits appear only under six word examples in Explorar: sessions, phrase examples and Wiktionary examples show none

README says 'Explorar names the author of each'. Only the first six examples of a word carry a name.  
**Second check:** The facts and numbers hold, but the impact is overstated. Ajustes > Créditos names Tatoeba and Wiktionary contributors as the source of all example sentences, and a lesson page lists the authors of its questions, so sentences are not shown 'without credit and without a way to find it'.  
**Fix:** Send source and author with every round that shows a sentence and show them discreetly after the answer.  
`src/routes/explore/+page.svelte:172-180, 327`, `crates/tilde-app/src/content.rs:348-361` +2

#### LIC-08 · Low · No third-party software notices exist for the 300-odd Rust crates and the JavaScript that every build contains

MIT, BSD, Apache-2.0, Unicode-3.0 and MPL-2.0 all ask that notices (for MPL also where to get the source) travel with binaries.  
**Second check:** The defect is real, but the counts and part of the list are too high. About 250 packages end up in the desktop app and about 126 third-party ones in the server, not 300-odd. cssparser, selectors and dtoa-short (MPL-2.0) are used only at compile time and are not in any binary.  
**Fix:** Generate a THIRD_PARTY notice file (cargo-about or cargo-deny for Rust, a Vite licence plugin for JavaScript), ship it in all three packagings and link it from Ajustes.  
`Dockerfile:55-57`, `deploy/build:19-22` +3

#### LIC-09 · Low · CC BY and CC BY-SA material sits in folders and crates labelled MIT, and README and CONTENT_LICENSE.md disagree about which

README's licence section names one exception to MIT, content.db, and elsewhere says only definiciones.tsv is CC BY-SA.  
**Second check:** The claim that stories, docs and icons are 'not covered' is wrong: LICENSE covers 'this software and associated documentation files', so Tilde's own docs, stories and icons fall under MIT even though README's sentence says 'code'.  
**Fix:** Add a short table of folder and licence to README and LICENSE (or adopt REUSE/SPDX headers), put the licence line in each curation, lesson and story file, and make README agree with CONTENT_LICENSE.md.  
`README.md:186-191`, `LICENSE` +5

#### LIC-10 · Low · 'Reiniciar progreso' says it deletes everything, but imported text stays in the database file, in a permanent backup and as spoken audio, and nothing in the app can remove it

The reset runs DELETE on each table with neither secure_delete nor VACUUM, so the deleted text stays readable in tilde_user.db.  
**Fix:** Set PRAGMA secure_delete=ON or VACUUM after a reset, empty audio_cache/, and add 'Eliminar' for a backup and for an imported file.  
`crates/tilde-app/src/lib.rs:1484-1500`, `crates/tilde-app/src/backup.rs:3-8` +2

#### Info: harmless today

- **LIC-11** The owner's personal e-mail address is in the public git history. 66 commits made by tools on the owner's behalf (30 September to 11 November 2026) and all 19 merge commits made on GitHub carry a personal address. *Fix:* Turn on «Keep my email addresses private» (and «Block command line pushes that expose my email») in GitHub's e-mail settings. `git history: 85 of 147 commits (author field)`
- **LIC-12** publish-sources.sh leaves out the TUBELEX copyright line that the current release page has. *Fix:* Put the copyright line in the script's notes. `scripts/publish-sources.sh:41-43`
- **LIC-13** The published source snapshots redistribute about 28,000 book and press quotations as 'CC BY-SA 4.0', which STATUS.md itself calls in copyright. *Fix:* Drop examples that have a `ref` or type 'quotation' in spanish_entries, since the build does not use them, or say in the release notes that quotations remain their authors'. `crates/tilde-pipeline/src/sources.rs:319-360`, `scripts/publish-sources.sh:41-43` +2
- **LIC-14** The older published word database credits no Tatoeba author or sentence number. *Fix:* Add a line to that release's notes saying it is superseded and lacks authors, or remove the asset if old commits no longer need to build. `release content-db-c49f992f8158`, `git history: src-tauri/resources/content.db up to e7ea3f8`
- **LIC-15** Settings recommends Dropbox for the backups without saying that they are unencrypted and what they contain. *Fix:* Add one sentence there: the copy is not encrypted and includes your answers and imported sentences. `src/routes/settings/+page.svelte:314-316`, `crates/tilde-app/src/backup.rs:211-225`
- **LIC-16** Subtitle import keeps a film's dialogue for good, with no word about copyright, though the project avoids the same text itself. *Fix:* Add one line to the import card and the backup docs saying that imported lines are for personal use and are included in backups. `crates/tilde-app/src/lib.rs:1121-1180`, `src/routes/sentences/+page.svelte:91-99` +1
- **LIC-17** README and the app do not say that lessons, stories and curated definitions were made with an AI model; they say 'by hand' or 'del Wikcionario'. *Fix:* Say it plainly in README and beside the stories and lessons, and change the Ajustes text to 'del Wikcionario y de Tilde'. `README.md:174-180`, `src-tauri/resources/CONTENT_LICENSE.md:15-18` +2
- **LIC-18** README makes an uncited research claim against 'Duolingo-style apps'. It names a competitor and says research 'suggests' its approach is 'exactly the wrong emotional climate for learning (stress blocks acquisition)', and calls Tilde's ideas 'evidence-based'. *Fix:* Cite the research, or describe Tilde's own approach without naming another product. `README.md:12-17`
- **LIC-19** 'Tilde' is also the name of an established language-technology company. *Fix:* Search the EUIPO and UKIPO registers before any wider release and note the result in STATUS.md. `README.md:1`, `src-tauri/tauri.conf.json:3-5` +1
- **LIC-20** The source-data release passes on TUBELEX's word counts without the BSD conditions. *Fix:* Upload CONTENT_LICENSE.md with the files in publish-sources.sh. `scripts/publish-sources.sh:41-43`

## What was run, and what held up

- **Baseline:** `npm run check` (0 errors, 0 warnings), 218 frontend tests, 412 Rust tests, clippy with `-D warnings` and the web build all pass on the reviewed commit. The project's own `deploy/test.sh` passes as well in a throwaway Debian 13 container, with a server built beforehand.
- **Tests:** they run 93 % of the Rust lines and 96 % of the lines in `src/lib/*.ts`. Not run at all: every `.svelte` file, the desktop shell and `main.rs` of the pipeline. The frontend tests pass in four time zones and two locales, the Rust ones fail only around a clock change, and 33 repeats of the tests most likely to vary all passed. Running a line is not checking it, though: see Tests.
- **Progress survives crashes:** 25 `kill -9` during play lost none of 386 acknowledged answers. Random commands from 4 and 6 parallel clients, resets and restores included, gave no crash, no deadlock and no database damage. A damaged progress file is set aside and recovered as documented, except in the cases listed.
- **Double requests:** answers, finishes and placements sent twice at the same moment are counted once. A second server on the same folder is refused.
- **Fuzzing:** 8,666 altered backups, 1.97 million random subtitle inputs and 6,200 lines through the speech engine's text step: no crash apart from those listed.
- **Speed (release build, 1,500 words, four cores):** start 0.05 s, first session about 1 s, later sessions 0.07 to 0.2 s, every other command under 25 ms; with a ten-year history a deep session takes 0.3 s and Estadísticas 33 ms. Memory about 110 MB. No problem found here.
- **Contract:** all 41 commands, their arguments and their types agree today between the interface, the desktop shell and the server.
- **Downloads:** every pinned checksum (word database, five source snapshots, Piper and voice) matches.
- **Docker:** the image builds, runs as an ordinary user, speaks and stops cleanly.
- **Web requests from other sites:** ordinary cross-site requests are blocked. Framing and DNS rebinding are not (see Security).

## What could not be checked

- macOS and Windows: nothing was built or run there. Findings about them come from the code and the downloaded packages.
- Real phones, Safari, a real screen reader and a Raspberry Pi. Phones were emulated in Chromium; some screens were also tried in Firefox and WebKitGTK.
- A real Proxmox container, a real HTTPS proxy, real network or synced folders. These were imitated.
- Sound was judged from the files and events, not by ear.
- No native speaker took part. Judgements on naturalness and usage are the reviewers' own.
- The word data was not read entry by entry: 13,633 words and 73,889 sentences were scanned by script, with the commonest words, flagged entries and samples read. Expect more isolated errors among the rarer words.
- Licence findings state facts, not legal advice.
