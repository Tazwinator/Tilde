# Tilde ~

[![CI](https://github.com/Tazwinator/Tilde/actions/workflows/ci.yml/badge.svg)](https://github.com/Tazwinator/Tilde/actions/workflows/ci.yml)

A playful, zero-pressure Spanish trainer for Linux. Built to be picked up
whenever you feel like it — for three minutes or twenty — with no streaks,
no daily goals and no guilt mechanics. Absence costs nothing; progress is
yours forever.

## Why another language app?

Duolingo-style apps lean on streak anxiety and drill-heavy exercises, which
research on second-language acquisition suggests is exactly the wrong
emotional climate for learning (stress blocks acquisition). Tilde is built
on two evidence-based ideas:

- **Spaced repetition (FSRS)** — the modern Anki algorithm. It is
  mathematically gap-tolerant: come back after three weeks and it quietly
  reschedules. What you are nearest to forgetting comes first, and new words
  slow down while there is a lot to go over, so it never piles up.
- **Positive, cumulative gamification** — XP, levels, badges and combos are
  earned once and never lost. No leaderboards, no daily quests, no debt.

## Features

- **Seven game modes** feeding one smart review deck: word matching,
  multiple choice, listening drills, sentence building, cloze deletion,
  writing the word and a full Castilian **verb conjugation trainer** (incl.
  vosotros), drilled from Wiktionary's conjugation tables.
- **English when you ask for it** — the screens are in Spanish, because
  reading them is practice too. Tap "EN" and the English stands under it:
  under the buttons, the questions, the settings and what went wrong.
- **Words in order of use** — new words come commonest first, with a noun
  or an adjective among every three. Each is shown on a card before it is
  ever asked, and "Ya me la sé" on the card files it as known.
- **Nothing before its time** — sentences have only words you have met, in
  verb tenses you have open, and grow as you do. You recognise a word first,
  then hear it, then write with it, and multiple choice fades as it sticks.
  The tenses open one by one in "Gramática": with five questions if you know
  it already, or because you say so.
- **Grammar lessons** — half a screen of simple Spanish with the English a
  tap away, then ten questions, and a wrong answer says why. What a lesson
  taught comes back in your sessions days later. One so far: *ser* or
  *estar*.
- **El or la, and set phrases** — the article of nouns you know, most of all
  the ones that break the rule (*la mano*, *el problema*), and phrases such as
  *darse cuenta*, once you have met the words in them. A few come up in every
  session, and they have one of their own.
- **Your own words** — jot down what you hear, the way it sounds to you.
  Tilde finds the word in "apetese" or "murselago", and one that you know
  only in English. A whole sentence, or a word that no dictionary has, is
  kept with the meaning you give it. What you add comes up in your next
  sessions, before anything else that is new.
- **Topics** — home, food, family, gossip and ten more. Turn on as many as
  you like and their words come up sooner; you say whether that is a little,
  half or most of what is new. Take words out, put others in, or make a topic
  of your own. Turn them all off and the commonest words come first, as
  before. What you have learned is never touched.
- **Tricky words** — up to ten words you keep missing, shown again and then
  asked in two ways. If you take one word for another, you see the two side
  by side.
- **Swear words** — sessions of their own ("Tacos y palabrotas") for the
  words that are only for adults, and for rude sentences. Every word comes
  with how strong it is and what it is used for. Slurs are explained, with who
  they hurt, and not practised. None of it comes up anywhere else.
- **Mini stories** — short stories written with the first words you learn.
  Each says how many of its words you know. Tap a word for its meaning, or
  to add it to your words; see any sentence in English; have it read aloud;
  and answer three questions at the end. The first one is there, more follow.
- **Missions** ("Vida real") — small things to say to somebody in real life,
  from "¡Qué rico!" at the table to asking the way. Hear one, practise it,
  say it when you feel like it, and keep a diary of what you said. Skip,
  change or ignore any of them: nothing runs out and nothing is lost.
- **Party pieces** — a toast, a joke, a very short scary story or a text of
  your own, rehearsed line by line with less and less help until you can
  perform it.
- **Placement quiz** — up to eighteen questions, from easy to hard, to mark
  the commonest words as known if you know them already. It stops at the
  third one you don't know. "No lo sé" beats guessing, and you can skip the
  quiz and start from zero, or take it again later from Ajustes.
- **Sidecar mode** ("Modo secundario") — a dimmed quiz on the words you
  have already met, designed to run next to a film or series and to be
  answered without looking for the mouse.
- **Sentence mining** — drop in a subtitle file (`.srt`, `.vtt` or plain
  text) from a show you watch; Tilde extracts sentences, matches them to
  the dictionary and can add the words to your deck.
- **Word explorer** — 13,600 frequency-ranked words (lemmas, so *tengo* and
  *tiene* count towards *tener*) with English glosses, Spanish definitions,
  gender, pronunciation, synonyms, example sentences, set phrases and
  conjugation tables. A search finds a word by any of its forms, typed with
  or without accents, and a phrase by its words.
- **Offline text-to-speech** — a real Castilian neural voice (Piper), with
  every word and sentence speakable, and two slower paces (🐢) for when it
  goes too fast. Without Piper, or if it stops working, Tilde uses `espeak-ng`
  when it's installed.
- **Hear yourself next to it** — say a sentence aloud, then hear Tilde and
  yourself, one after the other, and see which words Tilde understood. No
  marks: what it didn't understand may be its own fault, and it says so. It
  listens on your own server, and nothing is recorded to disk. In a browser
  only, and over HTTPS.
- **Kind about mistakes** — a miss waits until you have read the answer, and
  "No ha sido culpa mía" takes it back when it wasn't your fault.
- **Progress you can feel** — Home starts with a sentence you can read now,
  the everyday situations you have the words for, and the words that have
  stuck: right on two different days, with no miss since. Each level brings
  an expression people use in Spain.
- **Stats without shame** — weekly minutes, XP, vocabulary growth curves.
- **Backup / restore** — one zip file, fully under your control. Tilde also
  writes one after every session, and before a new version changes the
  progress file. If that file is ever damaged, Tilde sets it aside and
  recovers the newest backup by itself.

Everything is **offline**: the dictionary, sentence corpus and TTS engine
are all local. Your progress lives in a local SQLite database.

## Building

Prerequisites: Rust, Node.js, `webkit2gtk-4.1` (see
[Tauri prerequisites](https://tauri.app/start/prerequisites/)).

```sh
# 0. Fetch the word database (62 MB, pinned and checksum-verified)
./scripts/fetch-content-db.sh

# 1. Install the TTS voice (optional but recommended; Linux x86_64/arm,
#    macOS). Downloads are pinned and checksum-verified.
./scripts/setup-tts.sh

# 2. Run in dev mode (hot reload + webview inspector). Only one Tilde runs
#    at a time: close an installed one first.
npm install
npm run tauri dev

# 3. Or build a release binary / installer
npm run tauri build
```

The word database (`src-tauri/resources/content.db`) is not in git. Each
version is an asset of a GitHub release, and
`src-tauri/resources/content.db.pin` names the one a commit is written for,
with its sha256. `./scripts/fetch-content-db.sh` downloads it, and does
nothing when the file in place already matches: run it again after a pull
that changes the pin. Rebuild the database after changing the content
pipeline or its curation files, or when its sources have enough that is new:
[docs/WORD_DATABASE.md](docs/WORD_DATABASE.md) has a check to make every
couple of weeks.

```sh
# a trial build: writes only the file you name
cargo run --release -p tilde-pipeline -- --out /tmp/content.db

# the real one: rewrites content.db and curation/word_ids.tsv
cargo run --release -p tilde-pipeline

# then publish it as a release asset and point the pin at it
./scripts/publish-content-db.sh
```

The first build downloads 150 MB of open data into `data/`: saved copies on
a release of their own, which `crates/tilde-pipeline/sources.tsv` names, so
that a build can be repeated whatever becomes of the sites they came from.
Each build ends with a report of what it changed against the database it
replaces: read it before publishing. A word's id is what a player's
progress hangs on, so `curation/word_ids.tsv` (the id of every word ever in
the list) is committed together with the pin of the database it was
written for.

Hand-made corrections to the data live in `crates/tilde-pipeline/curation/`,
one file for each kind: English glosses and parts of speech
(`glosses.tsv`), reviewed Spanish definitions (`definiciones.tsv`), forms
that are or are not words of their own (`lemmas.txt`, `inflections.txt`),
which spelling to teach (`spellings.tsv`), words whose count is really
another word's (`uncounted.txt`), names and other junk to keep out
(`exclude.txt`), genders (`genders.tsv`), the 18+ and regional flags
(`registers.tsv`, `not_regional.txt`), sentences, phrases and synonyms to leave
out (`bad_sentences.txt`, `bad_phrases.txt`, `bad_synonyms.tsv`), words that
make a sentence one for the 18+ sessions or for none (`unfit.tsv`) and English
forms for telling which word an example shows (`english_forms.tsv`). Each file starts with a comment that says
how to write a line.

Tests: `cargo test --workspace` and `npm test`; `npm run check` checks the
Svelte and TypeScript types. `npm run test:browser` plays Tilde in a real
browser (once `npx playwright install chromium` has fetched one).
`scripts/check.sh` runs all four, plus a build of the UI, `cargo clippy` and
a `rustfmt` check of the pipeline crate (the only crate formatted with it):
run it before pushing. CI runs the same on every pull request and on
`master`, and installs Tilde as a server in a bare Debian machine, which is
`scripts/check.sh --server`.

To run Tilde in a browser from a home server, which then keeps itself up to
date, see [docs/SERVER.md](docs/SERVER.md). From there a phone can install it
as an app.

How the pieces fit together (the app, its two databases, sessions, speech,
backups and the content pipeline) is described in
[docs/ARCHITECTURE.md](docs/ARCHITECTURE.md).
What was decided along the way and why, what has never been checked in the
real app and what is known to be imperfect is in
[docs/STATUS.md](docs/STATUS.md).

## Data sources & attribution

- Word counts: [FrequencyWords](https://github.com/hermitdave/FrequencyWords)
  by Hermit Dave, from OpenSubtitles 2018 (CC BY-SA 4.0), and
  [TUBELEX](https://github.com/naist-nlp/tubelex) by Adam Nohejl and others,
  from YouTube subtitles (BSD 3-Clause)
- Lemmas, English glosses, inflections, conjugation tables, genders,
  pronunciations, synonyms, set phrases and a few example sentences:
  [Wiktionary](https://en.wiktionary.org/) contributors, via
  [kaikki.org](https://kaikki.org/) (CC BY-SA 4.0). The glosses of about
  1,700 words are written by hand (`curation/glosses.tsv`).
- Spanish definitions: [Wikcionario](https://es.wiktionary.org/)
  contributors, via [kaikki.org](https://kaikki.org/) (CC BY-SA 4.0). Those
  of the 3,000 or so commonest words are reviewed in
  `curation/definiciones.tsv`, itself shared under CC BY-SA 4.0: many are
  Wikcionario's wording, the others were written for Tilde.
- Example sentences: [Tatoeba](https://tatoeba.org/) contributors
  (CC BY 2.0 FR). Explorar names the author of each.
- TTS: [Piper](https://github.com/rhasspy/piper) with the
  `es_ES-davefx-medium` voice
- Speech recognition: the Spanish community model of
  [Kroko ASR](https://huggingface.co/Banafo/Kroko-ASR) by Banafo (CC BY-SA),
  run by [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (Apache 2.0)
  with [ONNX Runtime](https://github.com/microsoft/onnxruntime) (MIT).
  `scripts/setup-hearing.sh` downloads them from their makers; Tilde doesn't
  include or change them.

## License

The code in this repository is released under the [MIT License](LICENSE).
The word database built from the data above (`src-tauri/resources/content.db`)
is shared under [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/);
see [its notice](src-tauri/resources/CONTENT_LICENSE.md).

## Other languages

Tilde teaches Castilian Spanish only. The content schema has a `lang`
column, but nothing reads it yet, and most of the rest is built around
Spanish:

- the pipeline maps Wiktionary's Spanish conjugation tables onto the app's
  tenses, and flags Latin-American and rude words;
- the subtitle tokenizer, its stopword list and the answer checking (ñ as
  its own letter, accent slips) are Spanish-specific;
- the interface is written in Spanish, and the voice is Castilian.

Another language would need its own pipeline run and those parts
generalised: doable, but more than a configuration change.
