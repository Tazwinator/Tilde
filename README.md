# Tilde ~

[![CI](https://github.com/Tazwinator/Tilde/actions/workflows/ci.yml/badge.svg)](https://github.com/Tazwinator/Tilde/actions/workflows/ci.yml)

Learn the Spanish of Spain whenever you feel like it, for three minutes or for
half an hour. Tilde has no streaks, no daily goals and nothing to catch up on.
It runs on your own computer or home server, and once it is installed it needs
no internet.

![Three screens of Tilde on a phone: the card of a new word, "ocurrir", with its meaning and a sentence; a sentence to build from tiles; and the home screen, with a sentence the player can read by now and what they have the words for](docs/pictures/screens.webp)

- **What you learn should stay.** Tilde keeps track of every word you meet and
  asks again just before you would forget it.
- **No pressure.** People who are more anxious about a language tend to
  [do worse in it](https://experts.nau.edu/en/publications/second-language-anxiety-and-achievement/).
  So a month away is never held against you, nobody scolds you for a mistake,
  and your level and badges are yours to keep.
- **Your Spanish, not a course's.** Add the words you hear, choose the topics
  you care about, skip what you know.

## How Tilde picks what to ask

Two things work together. [FSRS](https://github.com/open-spaced-repetition) is
an open algorithm for remembering things,
[the one that Anki offers too](https://docs.ankiweb.net/faqs/what-spaced-repetition-algorithm).
It knows **when** a word should come back. Tilde decides the rest: **which**
words fit into this session, and **how hard** to ask.

<img src="docs/pictures/loop.svg" width="720" alt="A loop of four steps: FSRS guesses when each word is about to slip your mind, Tilde picks which words to ask, Tilde picks how hard to ask, and your answer goes back to FSRS">

### When: just before you forget

<img src="docs/pictures/memory.svg" width="720" alt="How sure FSRS is that you know a word. It sinks from 100% and the word is asked when it gets to 87%, after 3 days, then 21, then 106, then 434. Never asked again, it sinks to about 50% in five months">

For every word FSRS keeps how long your memory of it should last, and how hard
the word is for you. From those two it works out how sure it can be, today, that
you still know it. At 87% the word is due.

Get it right and it is left alone for longer: 3 days, then 21, then 106. Miss
it and it is back within days, and more often from then on. Nothing else
happens when you stay away: FSRS carries on from what you still remember.

### Which: the nearest to forgotten first

A session has only so many questions. They go first to the words that you are
nearest to forgetting, and not to those that have waited longest. So a word you
missed on Monday comes before one you have known for months.

New words take the room that is left. The more there is to go over, the fewer
of them come, so the pile doesn't outgrow you:

<img src="docs/pictures/new-words.svg" width="720" alt="New words in a normal session of 18 questions: 3 while up to 35 words wait, 2 while 36 to 53 wait, 1 while 54 to 89 wait, and none from 90 on">

The words you met today count as waiting too, as they will soon be back. Play
on and the pile shrinks, and new words return the same evening. Nor do you get
the same ten words all evening: after three questions in a day a word rests
until tomorrow, unless you missed it.

What comes next is the commonest word you haven't met. Words that you added
yourself go before it, and so do some from your topics.

### How hard: a ladder for each word

<img src="docs/pictures/ladder.svg" width="720" alt="Four steps. A new word: read it and pick its meaning. A day later: hear it, find it, put it in a gap. Once it should last 4 days: write it and build sentences with it. Once it should last 10 days: say it aloud in a sentence. Answers to pick from go from all, to 40 in 100, to 15 in 100">

A new word is only to be recognised. As it sticks you have to hear it, write it
and say it, with fewer and fewer answers to pick from. The sentences grow with
you: they have only words you have met, in verb tenses you have opened.

The exact rules are in
[ARCHITECTURE.md](docs/ARCHITECTURE.md#what-gets-taught-and-when), and the
reasons for them in [STATUS.md](docs/STATUS.md#decisions-and-the-reason-for-each).
The tests play a year as one pretend learner, and a hundred days as another who
gets one answer in three wrong. They fail if, breaks aside, more words wait than
a week of play can go over.

## What is in it

**To practise**

- **Sessions** of 3, 6 or 12 minutes: match, choose, listen, fill gaps, build
  sentences, write, take dictation.
- **Verbs** in eight tenses, *vosotros* included. You open the tenses one by
  one, when you want to.
- **El or la, set phrases, and the words you keep missing** have sessions of
  their own.
- **Speaking**: say a sentence, hear yourself next to Tilde, and see which words
  it understood. In the browser version only.
- **Grammar lessons and mini stories**, in simple Spanish. One of each so far.
- **Swear words**, in sessions of their own for adults: how strong each one is
  and when people say it. They come up nowhere else.
- **Modo secundario**: a quiet quiz to keep beside a film.

**To make it yours**

- **Mis palabras**: jot down what you heard, the way it sounded. Tilde finds
  *murciélago* in "murselago".
- **Topics**: home, food, family, gossip and ten more, or your own.
- **Subtitles**: give Tilde the subtitles of a film (`.srt`, `.vtt` or plain
  text) and learn its words.
- **Vida real**: small things to say to somebody, from "¡Qué rico!" to asking
  the way, and a toast, a joke or a story to learn by heart.

**All around**

- **Everything on the screen is in Spanish**, with the English one tap away.
- **A miss waits** until you have read the answer, and "No ha sido culpa mía"
  takes it back when it wasn't your fault.
- **Home shows what you can do by now**: a sentence you can read, and the
  situations you have the words for.
- **A dictionary** of 13,300 words with meanings, examples, pronunciation and
  conjugations.
- **A Castilian voice**, with two slower speeds.
- **Backups** after every session, in one zip file that is yours.

If you know some Spanish already, a short quiz at the start finds out which
words to skip.

## Installing it

### On a home server, for your browser and phone

This is the whole of Tilde, speaking included. It runs on any Debian 13 machine,
such as a container on Proxmox, keeps itself up to date, and can be installed on
a phone as an app. Follow [docs/SERVER.md](docs/SERVER.md).

### On a Linux desktop

You need Rust 1.89 or newer, Node.js 22, `webkit2gtk-4.1` with the other
[packages Tauri asks for](https://tauri.app/start/prerequisites/), GStreamer's
"good" plugins for the sound, and `xdg-utils` to build an AppImage. Windows and
macOS have never been tried.

```sh
./scripts/fetch-content-db.sh   # the word database, 62 MB
./scripts/setup-tts.sh          # the voice; without it Tilde uses espeak-ng, if it is there
npm ci
npm run tauri build             # the installers end up in target/release/bundle/
```

To try it without installing, and to work on it, there is `npm run tauri dev`.
Close an installed Tilde first: only one runs at a time.

## Working on it

Read "Conventions" and "Where common changes go" in
[ARCHITECTURE.md](docs/ARCHITECTURE.md#conventions) first. Then, before every
push:

```sh
npx playwright install chromium   # once, for the tests in a real browser
scripts/check.sh                  # every check CI makes; with --server if deploy/ changed
```

Run `scripts/fetch-content-db.sh` again after a pull that changes
`content.db.pin`. A wrong meaning or a bad sentence is mended with
[a line in a list](docs/ARCHITECTURE.md#where-common-changes-go) and a new build
of the word database.

| | |
| --- | --- |
| [ARCHITECTURE.md](docs/ARCHITECTURE.md) | How the pieces fit together, and the rules they keep |
| [STATUS.md](docs/STATUS.md) | What was decided and why, what was never checked, what is known to be imperfect |
| [SERVER.md](docs/SERVER.md) | Running Tilde on a server |
| [WORD_DATABASE.md](docs/WORD_DATABASE.md) | Where the words come from, and how to rebuild the database |
| [WORD_CHECK.md](docs/WORD_CHECK.md) | Who says that the words are right, and how a changed one is checked |
| [archive/](docs/archive/README.md) | Notes that are out of date and still good to look things up in |

Tilde teaches Castilian Spanish only. Another language would take a word
database of its own, and changes wherever Spanish is built in: the verb tenses,
the checking of answers, the voice and the screens.

## Where the words and voices come from

- Word counts: [FrequencyWords](https://github.com/hermitdave/FrequencyWords)
  by Hermit Dave, from OpenSubtitles 2018 (CC BY-SA 4.0), and
  [TUBELEX](https://github.com/naist-nlp/tubelex) by Adam Nohejl and others,
  from YouTube subtitles (BSD 3-Clause)
- Lemmas, English glosses, inflections, conjugation tables, genders,
  pronunciations, synonyms, set phrases and a few example sentences:
  [Wiktionary](https://en.wiktionary.org/) contributors, via
  [kaikki.org](https://kaikki.org/) (CC BY-SA 4.0)
- Spanish definitions: [Wikcionario](https://es.wiktionary.org/)
  contributors, via [kaikki.org](https://kaikki.org/) (CC BY-SA 4.0)
- Example sentences: [Tatoeba](https://tatoeba.org/) contributors
  ([CC BY 2.0 FR](https://creativecommons.org/licenses/by/2.0/fr/)). Explorar names the authors of each.
- Voice: [Piper](https://github.com/rhasspy/piper) with the
  `es_ES-davefx-medium` voice
- Speech recognition: the Spanish community model of
  [Kroko ASR](https://huggingface.co/Banafo/Kroko-ASR) by Banafo (CC BY-SA),
  run by [sherpa-onnx](https://github.com/k2-fsa/sherpa-onnx) (Apache 2.0)
  with [ONNX Runtime](https://github.com/microsoft/onnxruntime) (MIT).
  `scripts/setup-hearing.sh` downloads them from their makers; Tilde doesn't
  include or change them.

Many glosses and definitions were shortened, and close to half of the glosses
and many of the definitions were written or reworded for Tilde.

## Licence

| | |
| --- | --- |
| The code, its documentation and everything not named below | [MIT](LICENSE) |
| The word database, `src-tauri/resources/content.db` | [CC BY-SA 4.0](https://creativecommons.org/licenses/by-sa/4.0/), with [its notice](src-tauri/resources/CONTENT_LICENSE.md) |
| The glosses and definitions it is built with, `glosses.tsv` and `definiciones.tsv` in `crates/tilde-pipeline/curation/` | CC BY-SA 4.0 |
