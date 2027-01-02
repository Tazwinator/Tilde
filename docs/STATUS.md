# Where Tilde stands, and what is left

This file is for picking the work up again: what was decided and why, what was
never checked in the real app, what is known to be imperfect, and how to go
about the usual jobs. How the code works is in
[ARCHITECTURE.md](ARCHITECTURE.md); this file does not repeat it. What it used
to say about the first review, of November 2026, is in
[the archive](archive/2026-11-first-review.md).

The features planned in December 2026 are built. Of the grammar lessons and the mini
stories only the first of each is written: the plan has seven more lessons, and
two stories for each of the three levels.

## Decisions, and the reason for each

These were judgement calls. Change them if you disagree, but know why they
are as they are.

- **Placement is cautious.** Each miss takes a right answer away, and with the
  third it is over. A word wrongly taken as known isn't taught until it comes
  up to be checked; one wrongly left costs a tap on "Ya me la sé". Until
  January 2027 everybody was asked the same ten words, five of which can be
  read by anybody who speaks English, so somebody with 300 words was mostly
  taken to know 1,800. A simulated player with 300 is now taken to know about
  100, one with 1,000 about 400, one with 2,500 about 1,000 and one with 6,000
  about 3,000. Low, but few of those are wrong, and the quiz can be taken again
  from Ajustes: words they have answered about stay as they are.
- **Words taken as known are checked, a few a day.** They used to be due all
  on one day, half a year later, and until then nobody asked about them. The
  rarest come first: those are the ones that the quiz is most often wrong about.
- **New words wait for reviews.** They used to come at the same pace whatever
  was waiting, and what waited came by date, the oldest first. So after some
  months a session had room only for old reviews, and a word taught today
  wasn't asked about again for weeks. Now fewer new words come when there is
  much to go over, and what is nearest to being forgotten goes first. In the
  simulated year (`tests/year.rs`), before and after:

  | Player | Words waiting | A new word is asked again within a week of play |
  | --- | --- | --- |
  | One normal session a day, after eleven months | 178 to 253, and rising → 25 to 45, and steady | none of 90 → all |
  | The same with one answer in three wrong, after a year | about 650 → about 90 | (few new words by then) |
  | Placed at 1,794 words, on day 180 | 1,891 → about 60 | none of 60 → all |
  | Half an hour a day, in the second month | 71 to 249 → 44 to 100 | all → nine in ten |

  It has a price. A simulated learner who really forgets meets about 1,000
  words in a year of one session a day, not 1,100, and remembers 860 of them a
  month later, not 915. In return each word is kept up with, and nobody opens
  Tilde to a wall. Slowing down sooner cost more words and gained little;
  later, and it piled up again. Half an hour a day still brings 30 to 40 new
  words a day, as it did before.
- **A word is asked again when 87 in 100 would still be remembered, not 90.**
  That is a little later, so there is room for new words. The same learner,
  after a year of one session a day:

  | Aim | Words met | Remembered a month later | Most words waiting |
  | --- | --- | --- | --- |
  | 90 in 100 | 900 | 785 | 61 |
  | 87 in 100 | 1,020 | 860 | 48 |
  | 80 in 100 | 1,100 | 845 | 16 |

  At 80 every fifth answer is a miss, which is no fun.
- **A miss undoes "I know this one" at once**, on the same day too. FSRS alone
  takes that for a slip and would leave the word alone for a month.
- **Whoever plays on gets something new.** After three questions about a word
  on one day it has a rest, and the games go on with what hasn't been seen for
  longest. When the reviews are played off, new words are back.
- **"Ya me la sé" still gets one check.** The word is filed as known at
  once, but the quiz round already planned for it in that session still
  comes. A right answer keeps it known; a wrong one lowers it.
- **Known words are practised too.** Games draw on the whole deck, words
  from placement included, and a miss lowers the word's strength.
- **Inicio says what a session has in it, not what is waiting.** Each card used
  to show all the reviews there were, in red, so three minutes seemed to hold
  1,306. After a while away it promises nothing either: it says that the words
  that need it most come first.
- **A miss may be Tilde's fault.** Another word can be right too, a voice
  can swallow a syllable, a finger can slip. So every round waits after a
  miss, and "No ha sido culpa mía" is believed without asking why. Saying
  why is a favour: it lists the question in Ajustes, to be looked into.
- **The screens stay in Spanish, and the English is a tap away.** There is no
  switch to an English Tilde: reading the buttons is practice, and with a
  switch nobody would go back. In a session "EN" goes off again with every
  question, so that the Spanish is read first each time; in the placement
  quiz it stays on, because whoever needs it there is only starting. The
  buttons that start the quiz always show theirs.
- **An undo keeps the XP and the time**, because a level reached with them
  has been shown already. It leaves the accuracy as if the round had never
  been asked: not a miss, and not a right answer either.
- **A slower voice stays on; it is not one slow replay.** Who can't follow the
  voice yet can't follow it in the next round either. It stays as slow as it
  was made, wherever that was, until the player has had enough of it. There
  are two slower paces, on one button: 50% is the easiest to follow, and 30%
  is the step back up to how people speak.
- **A sentence in another order isn't held against its word.** All the words
  were on the screen, and Spanish order is often free. It is still a miss
  for the session.
- **A missing accent is forgiven in a verb form**, unless it makes another
  form of that verb: *hablo* for *habló* is a different answer, *comio* for
  *comió* is a slip.
- **An "n" for an "ñ" is a slip, shown and not counted as a miss** (the
  player's choice, 2026-12-31). Until January 2027 "manana" was wrong, on
  keyboards that have no "ñ" and with nothing on the screen to write one. Now
  there are buttons for it, and on a keyboard `n'` does it, as `a'` does "á".
  The word is shown as it is spelled, and the round waits until that has been
  read. "ano" is a word of its own too, but nobody who is asked for "year"
  means it. Only a verb form that turns into another one (*enseno* for
  *enseñó*) is still a miss.
- **An apostrophe writes the accent, not a dead key or Alt.** No Spanish word
  has one, it is under a finger on English keyboards, and it comes after the
  letter, so nobody has to know beforehand that one is needed.
- **"No lo sé" is on every question that is typed or built.** It used to take
  nonsense to get past a word one didn't know, which on a phone meant typing
  it. It is a miss like any other.
- **Back asks, once something has been answered.** On a phone it is a gesture
  at the edge of the screen, where thumbs are, and it ended a session, a quiz
  or a story's questions without a word. Before the first answer there is
  nothing to lose, and nothing is asked.
- **One migration for several features.** `items` and `finished` came before
  anything used them, because each change to the progress file is one that
  an older Tilde can't open. The verb tenses are the first to use both.
- **New words are not strictly by frequency.** One that has a sentence the
  player can read goes before the commoner ones that have none yet, and
  every third is a noun or an adjective. A simulated month showed why: of
  the first 42 sentences, 37 had a word never met, and the first 24 words
  had no noun among them.
- **Sentences have no unknown word at all**, not even one that could be
  guessed. It costs little: with 100 words met and only the present open,
  96 in 100 of them have a sentence that can be read. The limit on length
  is about what is there: with few words met, most sentences that can be
  read are shorter than it allows.
- **Nothing is locked for good.** The number of words a tense waits for is
  advice. "Abrir de todos modos" opens any of them, and it can be closed
  again.
- **A check of a tense forgives one miss of five**, and asks about the
  commonest verbs, which are the irregular ones. It grades nothing: it is a
  test, not practice.
- **A verb form says nothing about the verb.** Conjugation rounds used to
  move the verb's own card. Now each tense has review dates, and the verb is
  practised like any other word.
- **A grammar lesson is finished by playing it to the end**, not by a score.
  Its points come back until they stick, so a bad start costs nothing; the
  summary then offers to read it again.
- **The questions of a lesson are Tatoeba's sentences, never our own**, so
  each one was written by somebody else, and Tilde can tell who can read it.
  The explanations are our own. No native speaker has read them: they were
  compared with two published grammars, and a second Claude answered every
  question without the key. What it disputed was taken out.
- **"Permanent or temporary" is not in the lesson on *ser* and *estar*.** It
  is the rule most courses give, and it fails at once (*está muerto*, *es
  joven*). The lesson says "qué es" and "cómo está" instead.
- **An article never counts against its word**, nor a set phrase against
  the words in it. Each has review dates of its own.
- **"Reiniciar" is for the word and its article, not for its phrases.** A
  phrase such as *otra vez* was learned on its own and keeps its dates when
  the player starts over with *vez*. The answers so far stay in the history.
- **El or la leans on the nouns that need it.** Three in four nouns take
  the article their ending says, and are asked about now and then so that
  the exceptions stay exceptions. *La mano* and *el problema* come up twelve
  times as readily, *la noche* six.
- **A set phrase waits for a sentence, not only for its words.** Of 1,331 in
  the normal lessons, somebody with the 100 commonest words, and the tenses
  open as advised, can have 32; with 300 words 201, with 500 335 and with 2,000
  893.
- **A few in every session, never many:** one question in a quick session,
  two in a normal one, four in a deep one, in place of games. Whoever wants
  more has a session of their own for it.
- **A tricky word is asked in two ways the day it is shown again**, although
  a word that has slipped is otherwise only read on that day. Its card has
  just been on the screen, and one way alone is easily learned by heart.
- **Home says only what the answers show.** A word counts as stuck when it was
  right on two different days, with no miss since, and not when FSRS expects
  it to be remembered. The first day says so ("Otro día veremos cuáles se te
  han quedado") instead of a number that looks good.
- **"Ya tienes las palabras para…", not "ya sabes…".** Having the words is what
  the answers show. Saying them to a waiter is another matter, and nobody has
  tested that.
- **Nothing on Home is missing, late or lost.** What isn't there yet is named
  one at a time, the nearest first, and as far as it has got. There is no
  number of situations to reach, no date, and no zero.
- **The levels bring expressions, not trophies.** An idiom that people use in
  Spain is worth something outside Tilde. They are never taken back, and a
  player without one is told of the next in half a line.
- **The sentences of the situations are Tatoeba's**, like those of the
  lessons, and so are most of the examples of the gifts. That is why some
  ask odd things: there was no better one with so few words. What explains
  a gift is our own, kept to the 2,500 commonest words, and read by a second
  Claude. No native speaker has read it.
- **There is no level from A1 to C2 anywhere.** Those say what somebody can do
  in a language, and Tilde only knew how many words they had met. The words
  had one each as well, by how common they are, which no list agrees with. Now
  a word's card says how common it is, and Estadísticas how many words are
  known (the player's choice, 2026-12-31). The levels with an expression from
  Spain are for XP, and stay.
- **A story is ready at 95 known words in 100**, names among them. Fewer,
  and it is a puzzle more than a read. It is advice: any story can be opened.
- **Reading a story grades no word.** It gives XP (20, and 10 for each
  question answered right at once) and counts as time. Who follows a story
  may still not know a given word in it, and who looked one up may.
- **A wrong answer about a story costs nothing but its XP.** It shows the
  sentence that answers the question, and the player picks again. So there is
  no "No ha sido culpa mía" here: there is no mark to take back.
- **Stories are written by Claude.** A second Claude reads each one for
  Spanish that nobody in Spain would say, and LanguageTool checks it, by hand:
  it needs Java, which the checks don't. No native speaker has read them.
- **A mission is never accepted, late or failed.** One is on the page, and it
  is said, changed or left there. A promise would be one more thing to feel
  bad about. So nothing counts days, and Inicio brings one up only now and
  then: not for three days after something was said, nor for a week after
  "Ahora no".
- **How it went changes nothing but the diary.** "Me ha costado" earns the
  same 40 XP as "Muy bien": saying it to somebody is what counts, and a
  player who is paid for a good answer learns to give that answer.
- **Tilde believes the player.** It can't know whether a mission was said or a
  toast was given, and asking for proof would spoil both. The XP can be had
  for nothing by whoever wants it so.
- **The missions are for anybody.** They take nothing for granted about who
  there is to talk to: the places can be switched on and off, and "A solas"
  needs nobody at all. None says "he" or "she" of anybody.
- **The player's own piece is not corrected**, and the editor says so: a wrong
  "right" would be learned by heart. It suggests asking somebody who speaks
  Spanish, which is practice as well.
- **The missions and party pieces are Claude's**, but for the tongue twister
  and the toast with gestures, which everybody knows. LanguageTool found no
  mistake. Nobody else has read them yet, neither a second reader nor a
  native speaker.
- **A sentence said aloud gets no marks.** The player hears both voices, one
  after the other, and is the judge. So it moves no review date either. That
  Tilde can say which words it understood changes nothing about that: it was
  tried with a learner's twenty sentences, and of the words it missed about
  half were its own fault or nobody could tell whose. So it is told as
  "may be my fault", and a word it did understand can still have had an *rr*
  that wasn't one.
- **Kroko understands, not Whisper.** On whole sentences it was nearly as
  good as the largest one, a good deal faster and smaller, and it writes
  nothing for silence, where Whisper made sentences up. It is for whole sentences: of single words
  it got one in seven wrong, so Tilde doesn't listen to those.
- **Saying comes last on the ladder**, once a word is expected to last ten
  days: reading aloud a word one has hardly heard practises a mistake.
  "Hablar" on Inicio is for whoever wants it sooner.
- **Recordings are not kept**, not even for the length of a session. They go
  from the browser to your own server and nowhere else, to be listened to,
  and never touch its disk.
- **One "Ahora no puedo hablar" is for the whole session.** Whoever is on a
  bus is still on it three rounds later.
- **On a phone the nav is a bar at the bottom, and a session has none.** The
  bar would take a tenth of the screen, and a thumb that lands on it would
  end the session without asking.
- **A day starts at 04:00, and reviews count days by the calendar.** Practice
  on Monday at 20:00 and Tuesday at 19:00 is a day apart to FSRS, though it
  is 23 hours. Until 2026-12-30 it counted as the same day, and the word got
  no credit for the night. Not midnight, so that a late session is one day;
  Anki has the same hour. A word is due from the start of its day, or
  practising a little earlier each day would find nothing to review. Cards
  from before keep the date they had until their next answer.
- **Multiple choice fades, and isn't gone.** It is a kind start for a new
  word, but a right pick among four says little about knowing one, and FSRS
  took it for as much as any answer. A simulated learner played the real app
  in each of eight ways, under several guesses about how memory works. After
  four months with what is built, Tilde thinks 3.6 points too well of a
  word, not 5.5, and 304 words are remembered a month after the last
  session, not 298 (of 363), for 4 % more time. Should picking teach as much
  as recalling, as many are remembered either way. After eight months the
  ways differ by a word or two in a hundred, the better estimate stays, and
  more words wait for review at one session a day (124 of 723, not 73).
  Without multiple choice a session took 15 % longer and a quarter of the
  first answers were misses, for no more words. The learner is made up: it
  can't say whether writing a word teaches how to write it, which is a
  reason of its own.
- **A right pick still counts in full.** Graded as "hard", it made Tilde's
  estimate about exact. But FSRS then takes the words for difficult ones, and
  after four months over a hundred were waiting for review, not eleven, for
  two more remembered. "Hard" only for words that have stuck changed next to
  nothing, since they are seldom picked now.
- **The word to write is the one in the dictionary**, never a form of it.
  Forms are for the conjugation rounds, and one round should ask one thing.
- **FSRS runs on its standard settings, for now.** It has 21 numbers for how
  memory fades, worked out from many other learners, and can work out the
  player's own from `reviews`. That takes several hundred reviews to be worth
  anything, so it was put off until there are that many (the player's choice,
  2026-12-30). Every answer is saved for it. "Ya me la sé" and "Reiniciar"
  aren't, and the words they were used on will have to be left out. It needs
  days counted as `day.rs` does.
- **What the player typed in goes before frequency.** Somebody said it to
  them, so they have a use for it, and they may hear it again tomorrow. It
  doesn't get every place for a new word, or a long list would hold up the
  words that sentences are made of.
- **A topic changes the order of new words and nothing else.** Any number can
  be on, or none, and none is the start. So there is nothing to lose by
  trying one, and no wrong choice to undo.
- **Topics never get every place.** Three in four at most: the commonest words
  are what sentences are made of, and a word whose sentences can't be read is
  learned from a card alone.
- **The lists of the topics are written by hand**, and checked against the
  dictionary by a test. The dictionary has no subject labels worth using.
  Words so common that they come soon anyway (*decir*, *poner*) are left out
  of a topic, or it would start with nothing of its own.
- **No word is blocked, and rude ones keep to their own sessions.** Whoever
  learns Spanish will hear them, and wants to know how strong they are before
  repeating one. The sessions for adults have the rude words and the rude
  sentences, and nothing of theirs is anywhere else, Home's numbers included.
  There is no switch: the card is one among others, and ignoring it is enough.
- **Slurs are explained and not practised.** They are in films and in the
  street, so the player should understand them and know who they hurt. Nobody
  needs to be able to say one, so none is ever written, spoken or shown in a
  sentence.
- **Nothing asks for more words.** An empty list says that there is no hurry.
  There is no goal, no count of days, and the one badge is for the first
  word. Something can be on the list without a meaning for as long as they
  like, and taking it off never costs what was learned.
- **The player's meaning is believed.** A text of theirs is taught as they
  wrote it, mistakes included. Tilde offers what the dictionary has, and
  can't know what was meant.
- **What sounds alike is offered, never chosen.** Tilde can't hear what they
  heard: "caza" and "casa" are one to a learner. They pick.
- **Frases gave its place in the nav to "Mis palabras"**, and is a link on
  that page. Both are for words that come from outside Tilde, and nine
  links are the most that fit at 940x620.
- **"Known" takes time.** A word counts as known at state 2 with stability
  of 21 days or more, so Inicio can say "0 palabras" after a first session.
  Badges count words answered at least once instead.
- **The first-session badge needs one answered question.** A session of
  intro cards alone is saved and backed up, but earns no badge.
- **A cloze may have two grammatical answers.** The English translation is
  shown with the gap and settles which one is meant.
- **Sentence mining maps each written form to one word.** A card for every
  word a form could be would teach *crear* to someone whose film said
  *creo*. The cost: "Vino ayer" is filed under wine, "ven aquí" under *ver*.
- **Spanish definitions are stored as text**, not as a sense number,
  because the Wikcionario download changes every week. About two in five
  of the reviewed ones were written for Tilde.
- **An example "shows" a word only when the English has every word of one
  sense of its gloss.** Looser matching confirmed wrong readings.
- **No automatic recovery after a deliberate restore or reset.** If the
  newest backup is the one made before a restore or a reset, a damaged
  progress file is set aside and the player starts fresh and is told to
  restore by hand. Recovering would undo what they had just chosen.
- **A backup folder that two computers share holds two progresses, and they
  are never put together.** Each computer deletes and recovers only its own
  backups; restoring the other's is a choice, in Ajustes, and replaces what
  is here. Putting the two together would mean deciding, for each word, which
  of two histories is true.
- **Backups from before January 2027 in a chosen folder are left alone.** They
  don't say which computer made them, so nothing tidies them up either. They
  are zips of a few hundred KB, and can be deleted by hand.
- **When the chosen backup folder can't be reached, Tilde doesn't wait or ask:**
  the backup goes to its own folder and Ajustes says so. It doesn't make the
  folder anew, because that is how backups end up in the empty place where a
  drive should be.
- **Answers that can't be sent wait as long as it takes, and nobody is stopped
  from playing.** The price is one case where an answer is lost: Tilde
  restarts, by an update for example, before it arrives. The session is only
  in its memory, and an answer means nothing without the question. The screen
  says how many were lost.
- **Mostly-capitals subtitle lines are dropped** as captions and signs.
- **Not built:** a floating always-on-top window for Modo secundario; a
  Windows CI job (Windows is not a target yet); deleting, searching or
  word-by-word display of mined sentences in Frases; a streak counter.
- **The word database is a release asset, not a file in git.** A full
  rebuild added about 18 MB (compressed) to the history, which had made a
  54 MB clone. Git LFS was the other choice; GitHub's free LFS quota
  is 10 GiB of bandwidth a month and every CI checkout of a 44 MB file
  counts against it, while release downloads are free. A small pin file
  (`src-tauri/resources/content.db.pin`, release name and sha256) is what
  is committed instead, so a commit still says exactly which database it
  was tested with. `scripts/fetch-content-db.sh` gets it,
  `scripts/publish-content-db.sh` publishes a rebuild. Old versions stay
  in the history of commits before the move.
- **The checks run twice:** locally before a push, and on GitHub for every
  pull request and for `master`. GitHub's runners are free for a public
  repository; if this one goes private, they use up a monthly allowance.
- **The word database is looked at every couple of weeks**, to see whether
  its sources have enough that is new for a rebuild:
  [WORD_DATABASE.md](WORD_DATABASE.md).
- **The source data is saved too**, on a release of its own: what a build
  reads is pinned in `crates/tilde-pipeline/sources.tsv`. The sites replace
  their files in place, and the Spanish Wiktionary file the pipeline used to
  read is marked for removal, so it now starts from the raw one that covers
  every language.
- **A word is ranked by films and YouTube together.** Films alone teach
  *sheriff* and *coartada* early and *gestión* late. The mean is geometric,
  so a word has to be common in both.
- **No word leaves the list.** One that is no longer among the 12,000
  commonest stays, further back: 1,600 or so do. Somebody may have a card. One
  that was a word by mistake (*nuestras*, *fué*) becomes part of the right one,
  and so does what the player knows of it.
- **Nothing rests on one reader's word** (the player's wish, 2027-01-02). One
  Claude had written the corrections and read them over, and a native speaker
  then found a wrong word in one 18+ session. So every meaning written
  by hand needs a source, and two readers who don't know of each other read
  everything a player sees, with mistakes hidden among it to tell whether they
  were awake. They are Claudes too, of two kinds; no native speaker has read it
  all. [WORD_CHECK.md](WORD_CHECK.md) has how it is done and what came out.
- **A sentence goes when one reader objects**, though the other finds it right. About
  half of those objections are a matter of ear. There are more sentences than
  anybody will see, and a beginner can't tell a strange one from a good one. The
  price: some of the rarer words have no example.
- **Castilian first, the rest is named.** Where Spain and America say it
  differently, the card has what Spain says, and adds "(in Latin America)"
  only when a learner will hear that too (*plata*).
- **Everyday words of Spain are taught, however seldom films have them.**
  Nobody in a dubbed film goes to an *estanco* or has *torrijas*.
  `curation/wanted.txt` has them, behind the 12,000: they come early only to
  whoever picks a topic or types them in.
- **What was mended is a promise to the build, not a note to a person.** The
  sources change every week, and nobody reads 13,000 words each time.
- **A meaning is chosen by the translations.** Where hundreds of sentences
  translate *sapo* as "toad", the dictionary's first sense, a telltale, does
  not come first.
- **The easiest examples come first**, by the rarest word in them, because
  a new word's card is met by someone who knows only the words before it.
- **Rude words are taught, in the 18+ sessions.** Only adults use Tilde, so no
  word is left out. Mild ones (*culo*, *teta*, *capullo*, *imbécil*) are in
  the normal lessons; swearing, sex and slurs are marked.
- **What an example may not say.** Death, crime, war, religion, drugs, being
  gay, politics and swearing are all fine, some in the 18+ sessions only.
  What goes is only horrific: rape, abuse, suicide, gore, hate. A dark or
  offensive joke may stay, for the 18+ sessions. Two things may not, however
  funny: sex with a child anywhere near it, and a call to violence against
  people that means it. English may swear only where the Spanish does.
  `curation/unfit.tsv` has the words that say so; its `keep` lines are
  sentences somebody read.
- **Left out of the database, and why:**
  - OpenSubtitles sentences: nobody can say under what licence they are.
  - Tatoeba's recordings: nearly all are for non-commercial use only. So is
    ELELex, a list of words by CEFR level.
  - wordfreq: its author asks that it not be used in projects made with
    generative AI.
  - The newer OpenSubtitles counts (2024): they would swap 305 of 12,000
    words, and YouTube's say more.
  - Wiktionary's quotations from books: often long, old, and in copyright.
  - Global Voices, translated news: it would give about 800 rare words an
    example, but a hard one, and each article wants a credit of its own.

## Never checked in the real app

- **Piper's voice.** Only espeak-ng was heard; the path is the same.
- **Windows and macOS.** Everything was built and run on Linux.
- **A real phone.** The phone screens were checked in Chromium made to act as
  one (320 to 412 px wide, upright and on its side, with the space an iPhone
  keeps for itself), and in WebKit on Linux at 360 px. Neither shows the
  on-screen keyboard: the tests only make sure that question, box and letters
  fit in the 400 px or so that it leaves of a small phone.
- **Back on a real Android phone.** Chrome there tells an open dialog of Back
  by a way of its own (`CloseWatcher`), which was only tried on Linux.
- **A real microphone.** Speaking was tried in Chromium, with a sound file in
  place of one, as well as refused, missing and silent. Safari and Firefox
  have not been tried, nor has a phone, where the browser decides how loud
  things play after recording.
- **What Tilde understands of anybody else.** It was tried with one learner,
  recorded on a phone, and with computer voices.
- **The installed app, on a phone.** It was installed and opened in Chromium
  on Linux. An iPhone's rule for sound was imitated in Chromium: every round
  is silent without `speaker.ts`, and speaks with it. For a real iPhone are
  left how the app asks for the password, the sound after a while in the
  background, and the status bar.

## Known to be imperfect

- 66 of the 5,000 commonest words have no usable example. None of them is
  among the first 2,000: the build would stop.
- One sentence in twenty-one can be read by nobody, however much they know: it
  has a word the dictionary lacks. They are never shown in a session.
- Which of two tenses a form is (*hablamos*) is read off the English, so a
  loose translation can let a past through as a present.
- *vestir* and *ver* share *visto*, *ser* and *ir* share *fue*: a sentence
  whose English shows neither is an example of both. The app shows such
  examples last.
- Typing "ESTÁ" in Explorar lists *esta* before *estar*.
- In "Español primero", two definitions can both sound right when one is
  generic (*que* is "Nexo gramatical para unir una oración con otra").
- The two readers of the word data overlook something too: about four in a
  hundred of the mistakes hidden among the words got past both. They also share
  what Claude believes of Spanish. A native speaker who plays finds
  what they can't: that goes before anything they say.
- "Preguntas dudosas" stays on the player's machine: nobody hears of a
  question until it is copied from there.
- `round_log.session_id` restarts with the app, so it does not identify a
  session across runs. Nothing reads it.

## Finding data problems

The word data is where most remaining problems are. These checks found
nearly all of the ones fixed at the end, and are worth running after any
rebuild (python with `sqlite3`, on `src-tauri/resources/content.db`).

1. **Glosses that miss the everyday word.** For each teachable word with
   six or more rows in `sentence_links`, the share with `quality = 0`.
   Under 15 in 100 means the English translations rarely use the gloss:
   read those glosses. 28 of the 3,000 commonest are left, most of them
   function words and words bound to a phrase.
2. **The first example of each common word.** It is the one on the card
   when the word is taught: `ORDER BY l.quality, l.sentence_id LIMIT 1`
   over sentences of 15 to 140 characters. Read the first few hundred.
3. **Teachable words with neither a Spanish definition nor an example**
   among the commonest 6,000: mostly English, names and fragments for
   `curation/exclude.txt`.
4. **Glosses ending in "…".** The pipeline could not shorten them to a
   meaning; each wants a row in `curation/glosses.tsv`. There are none now.
5. **Sentences that are out of place.** `curation/unfit.tsv` finds them by a
   word; one without such a word is found by reading. New ones are read before
   they get in ([WORD_CHECK.md](WORD_CHECK.md)). Look over those for the 18+
   sessions yourself: `SELECT es, en FROM sentences WHERE register IS NOT NULL`.
6. **The build report**, which lists what entered and left the list, which
   glosses changed among the 5,000 commonest, and which meanings and
   definitions read oddly.

Whatever they find, mend it and add a row to `curation/promises.tsv`: then
no later build can bring it back. Which curation file fixes which kind of problem is the table at the end of
ARCHITECTURE.md. Try a change with `cargo run --release -p tilde-pipeline
-- --out /tmp/content.db` (a trial build, about a minute, touches
nothing) before the real build.

## Testing the real app without a screen

The app runs under a virtual display, driven with `xdotool` and looked at
through screenshots. This is how the live checks were done.

```sh
npm run build
cargo build -p tilde --features tauri/custom-protocol   # the UI is embedded
W=/tmp/tilde-test; mkdir -p $W/home
Xvfb :91 -screen 0 1280x860x24 & echo $! > $W/xvfb.pid
( cd src-tauri && HOME=$W/home DISPLAY=:91 WEBKIT_DISABLE_DMABUF_RENDERER=1 \
  WEBKIT_DISABLE_COMPOSITING_MODE=1 LIBGL_ALWAYS_SOFTWARE=1 \
  exec ../target/debug/tilde > $W/app.log 2>&1 ) & echo $! > $W/app.pid
DISPLAY=:91 import -window root $W/shot.png      # a screenshot
DISPLAY=:91 xdotool mousemove 100 247 click 1    # a click (Explorar)
DISPLAY=:91 xdotool type --delay 80 'tenia'      # typing
```

- The app finds `resources/content.db` relative to the directory it is
  started in, hence the `cd src-tauri`.
- `HOME` gives the run its own profile. Progress is then in
  `$W/home/.local/share/com.tazwinator.tilde/tilde_user.db`, backups in
  `backups/` beside it.
- A fresh profile opens on the placement quiz. Keys 1 to 4 pick options.
- Stop it with `kill $(cat $W/app.pid)`, never by name.
- Sound: start `pulseaudio -D -n --exit-idle-time=-1 --load="module-null-sink
  sink_name=out" --load=module-native-protocol-unix` with `XDG_RUNTIME_DIR`
  set (and the same for the app), and record what the app plays with
  `parecord -d out.monitor --file-format=wav clip.wav`. Playing a cached
  wav from `audio_cache/` through the same sink with `paplay` gives a
  reference to compare a recording against.
- The GTK file picker's Ctrl+L box completes paths as you type: give the
  file a path no other file starts like.

## Running it somewhere other than a desktop

Tilde also runs as a web app: `tilde-server` (`crates/tilde-server`) serves
the screens and the same commands over HTTP, and `deploy/` runs it in a
Debian container (LXC) of its own and updates it every night to the newest
version on `master` that passed GitHub's checks. How to set it up, its
settings and its limits are in [SERVER.md](SERVER.md). What is different in a browser: no
folder picker or "show in folder" in Ajustes (backups are downloaded and
uploaded instead), and one shared profile behind a password.

Decisions, and the reason for each:

- **Tilde runs directly under systemd**, not in Podman inside the LXC
  container, which is what this was first built for. The LXC container
  already keeps it apart from everything else, Proxmox backs up all of it at
  once, and Podman inside would need more from Proxmox than its defaults.
- **The server builds each version**, rather than GitHub building it and the
  server downloading it: no dependence on build minutes or a registry, and
  only the clone's remote changes when the repository moves to a Forgejo.
  The word database is the exception: a download from GitHub's releases,
  wherever the repository is.
- **Only versions that passed the checks are installed** (the player's
  choice, 2026-12-31). Two pull requests can each pass and break each other,
  and going back only catches a version that doesn't start. The updater asks
  GitHub, or a Forgejo, for the last good run on `master`. A branch that the
  checks move would do for both, but GitHub can refuse to let a workflow move
  one past a change to a workflow, and whoever can push one could point it at
  anything.
- **A server never goes back by itself to an older version** that did pass:
  the progress may be in a form that it can't read.
- **`master` is protected on GitHub**, by the ruleset "Protect master" since
  2026-12-31: changes only through pull requests, both jobs of `ci.yml` have
  to pass, no force push, and no exceptions. So neither a slip nor a key that
  can only push reaches the server. Whoever has the player's login itself
  could still switch the rule off: that is what the second factor is for.
- **What systemd hides from Tilde is everything, and then a list of what it
  needs**, and not a list of what to hide, which would miss something. The
  price: a feature that reads or writes somewhere new has to be let in, in
  `deploy/tilde.service`. If a version forgets that and doesn't start, the
  update goes back to the one before.
- **The build gets a copy of the code and gives back `out/`.** It runs code
  from every npm and Rust package, so nothing that root runs, or fetches
  updates by, is where that code can write.
- **Updates at night**, because sessions in progress are in memory and a
  restart cuts them off.
- **Messages to the player's phone are for what they need to know**: an
  update that failed or arrived, and trouble with the progress file or its
  backups. No reminders, words to review or weekly summaries, because Tilde
  promises no guilt mechanics. The ones about updates are silent, as they
  come at night, unless Tilde is down. In simple Spanish with the English
  under it, because something is wrong and has to be understood.
- **Known holes in the packages are looked for every week**, and not in
  `scripts/check.sh`: the answer changes while the code doesn't, and would
  stop work that has nothing to do with it. An issue says what was found. What
  can't be updated is let through by name, with the reason, in `deny.toml` and
  `scripts/check-advisories.sh`. Nothing proposes updates that are merely
  newer: every merge is a new version on somebody's server.
- **The updater sends its messages itself**, with curl from a script, and
  not through `tilde-server`, which may be what doesn't start.
- **The manifest and the icons are outside the password.** With them behind
  it, Chromium finds no manifest and offers no app.
- **An iPhone's status bar is left as it comes.** `black-translucent` would
  let the page reach up behind it, but
  [WebKit has open bugs](https://bugs.webkit.org/show_bug.cgi?id=313800) that
  leave a strip of the screen empty.
- **`index.html` is `no-store`**, not `no-cache`: after going back to an
  older version, a check by date would answer "not modified" and leave the
  browser on pieces that are gone.

Checked: placement, sessions, export as a download, an update and a rollback
with pages open, in Chromium; and `deploy/test.sh`. In a real Proxmox
container: the install, a nightly update, and opening it through a reverse
proxy with HTTPS. Not checked there: a rollback, which only the test's own
machine (a Podman one) has done. The box that systemd puts Tilde in starts
there too, and was tried in full in an unprivileged container without
AppArmor, which Proxmox adds.

### Moving to a Forgejo

Planned, for Tilde's own repository. What is ready was tried on a Forgejo 15
with small workflows of the same names, not with Tilde's own.

Ready: the updater finds the last version that passed there, in a private
repository too, and the weekly check for known holes keeps its issue there.

To do, in this order:

1. **A runner** with the label `ubuntu-24.04`. The job `server` starts a
   machine of its own, so it needs root and Podman or Docker. Without a runner
   that can do both jobs, no version ever passes.
2. **The workflows.** A Forgejo runs those in `.github/workflows` as long as
   there is no `.forgejo/workflows`. But it looks for actions without an
   address (`dtolnay/rust-toolchain`) on data.forgejo.org, and GitHub takes
   none with one. If one isn't there, copy the workflows to
   `.forgejo/workflows` and write `https://github.com/…` before it. `ci.yml`
   has to keep its name.
3. **The same rule for `master`** (Settings, Branches): no pushes, for
   administrators neither, and the checks `CI / check (pull_request)` and
   `CI / server (pull_request)` have to pass.
4. **The server's clone** gets the new address
   ([SERVER.md](SERVER.md#what-an-update-does)), and its firewall has to let
   it get there. The next update says in its log whether it found a version.

The word database and the sources stay on GitHub's releases until
`scripts/fetch-content-db.sh` and the two `publish-` scripts, which use `gh`,
say otherwise.
