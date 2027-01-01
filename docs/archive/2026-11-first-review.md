# The first review, November 2026

*Out of date. Moved here from [STATUS.md](../STATUS.md) in January 2027, as it was
written. What was decided then and still holds is there.*

A full review of the app turned up 41 confirmed problems. All of them were fixed
by 2026-11-11, at commit `e7ea3f8`.

## What the round of fixes covered

| Area | What changed |
|---|---|
| Word ids | A word keeps its id in every build (`curation/word_ids.tsv`), so a player's cards stay on their words when the word list changes |
| What gets taught, and when | New words in order of frequency (by now with a few exceptions, below); no quizzing of words never shown; a placement quiz; "Ya me la sé"; one definition of "known" |
| Rounds | One option builder for every multiple-choice round; cloze blanks the linked token and shows the translation; match and build rounds graded fairly |
| English glosses, flags, junk | Rules for Peninsular senses, cognates, pointer senses; 18+ and Latin-American flags; names, English and stray forms out of the list |
| Spanish definitions | Everyday sense first; the 3,000 commonest words reviewed by hand in `curation/definiciones.tsv` |
| Example sentences | Linked to the word they show, with the token and whether the English shows the meaning; *vos* sentences dropped |
| Play screens | One session controller (`sessionFlow.ts`), keyboard play, badges, summary |
| Other screens | Search by form and without accents, stats, Frases, settings |
| Storage and safety | Transactions, automatic backups, recovery from a damaged progress file, one running instance |
| Subtitles | `.srt`, `.vtt` and plain text; cue clean-up; sentences rejoined across cues |

## How it was verified

- At `e7ea3f8` a clean checkout passes `cargo test --workspace` (150 app,
  4 smoke, 28 core and 87 pipeline tests), `cargo clippy --workspace
  --all-targets -- -D warnings`, `cargo fmt -p tilde-pipeline --check`,
  `npm run check` and `npm test` (124).
- Three testers played the built app from fresh profiles: first run and
  learning; rounds in "Español primero" and Explorar; Frases, statistics,
  settings, backups, Modo secundario and a 940x620 window. What they found
  and was real is fixed (commits `524b3a6` to `e7ea3f8`).

## Checked in the real app on 2026-12-19

With a virtual sound card (PulseAudio null sink) recorded during play, and
each clip compared against the engine's own rendering of every candidate
word (espeak-ng: Piper's voice could not be downloaded there).

- **Sound.** New-word cards, review cards, listening and dictation rounds
  play the clip of their own word or sentence (correlation 0.94 to 1.00
  with it, under 0.7 with any other). Space and Ctrl+Space replay it.
  This turned up one bug, fixed: espeak-ng says nothing for a one-letter
  word ("a", "y", "o") given without a closing newline, so a listening
  round on "a" was silent, and the silent clip was cached.
- **Verb conjugation** (forced on in a throwaway build to meet one), **match
  pairs** (a wrong pair shakes, a right one stays green), **grading a
  review card** ("Otra vez" lowers stability and adds a lapse, "Fácil" puts
  it 17 days out) all behave.
- **Keyboard alone** worked for build-a-sentence and match pairs only with
  Tab, the first tile nine Tabs away. Both have keys of their own now,
  printed on the tiles.
