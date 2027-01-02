// Wire contract mirroring crates/tilde-core/src/types.rs (serde camelCase).

/** A text and its English. */
export interface Bilingual {
  es: string;
  en: string;
}

export type SessionKind = "quick" | "standard" | "deep" | "sidecar" | "review_only" | "articles_phrases" | "tricky_words" | "speaking" | "adults";

export interface LevelInfo {
  level: number;
  name: Bilingual;
  xpIntoLevel: number;
  xpForNext: number;
  /** what reaching it brings; the first level and those after the last gift bring nothing */
  gift: Gift | null;
}

/** What a new level brings: an expression that people use in Spain. */
export interface Gift {
  level: number;
  es: string;
  en: string;
  /** word for word, in English, where that says something else */
  literal: string | null;
  /** when it is said */
  when: Bilingual;
  example: Bilingual;
  /** who wrote the example on Tatoeba */
  author: string | null;
}

export interface Badge {
  id: string;
  name: Bilingual;
  description: Bilingual;
  earnedAt: number | null;
}

export interface Profile {
  xp: number;
  level: number;
  levelName: Bilingual;
  levelProgress: number;
  wordsKnown: number;
  wordsLearning: number;
  minutesTotal: number;
  reviewsDue: number; // all that is waiting
  reviewsByKind: Record<string, number>; // per session kind: how many of those it would go over
  newWordsByKind: Record<string, number>; // per session kind: how many new words it would introduce
  articlesPhrasesDue: number; // articles and set phrases to go over again; not in reviewsDue
  trickyWords: number; // words the player keeps missing, as many as a session goes over
  adultsDue: number; // what to go over again in the sessions for adults; no other number counts it
  daysSinceLastSession: number;
  sessionsTotal: number;
  badgesCount: number;
  definitionLang: string;
  ttsAvailable: boolean;
  targetLang: string;
}

export interface WordCard {
  wordId: number;
  lemma: string;
  pos: string | null;
  /** how common it is: 1 is the commonest word of all */
  rank: number;
  glossEn: string | null;
  glossEs: string | null;
  /** a noun's article as it is learned with it: "el", "la", "el/la", "los", "las" */
  article: string | null;
  /** "m", "f" or "mf"; not always what the article says ("el agua" is feminine) */
  gender: string | null;
  /** how it is said in Spain, "/ˈkasa/" */
  ipa: string | null;
}

export interface MatchPair {
  wordId: number;
  es: string;
  en: string;
}

/** A set phrase in a round, with what it means. */
export interface PhraseCard {
  es: string;
  en: string;
}

/** The word that another one is mistaken for. */
export interface MixedUp {
  word: WordCard;
  exampleEs: string | null;
  exampleEn: string | null;
}

/** `own`: the player heard it somewhere and typed it in ("Mis palabras").
 * `phrase`, where there can be a word instead: what the round asks about, a
 * set phrase or a text of the player's own. A choice about neither, with 0
 * for its `wordId`, is about the sentence in it: what does it say? */
export type Round =
  | ({ type: "new_word"; id: number; word: WordCard; own: boolean; topic: Bilingual | null; adultNote: AdultNote | null; exampleEs: string | null; exampleEn: string | null; audioBase64: string | null })
  | ({ type: "new_phrase"; id: number; phrase: PhraseCard; own: boolean; exampleEs: string | null; exampleEn: string | null; audioBase64: string | null })
  | ({ type: "tricky_word"; id: number; word: WordCard; exampleEs: string | null; exampleEn: string | null; synonyms: string[]; mixedUp: MixedUp | null; audioBase64: string | null })
  | ({ type: "choice"; id: number; wordId: number; prompt: string; promptLang: "es" | "en"; options: string[]; answerIndex: number; audioBase64: string | null; grammar: GrammarNote | null; phrase: PhraseCard | null })
  | ({ type: "article"; id: number; wordId: number; noun: string; gloss: string; article: string; gender: string; ending: string | null; exception: boolean; audioBase64: string | null })
  | ({ type: "match"; id: number; pairs: MatchPair[] })
  | ({ type: "listen"; id: number; wordId: number; es: string; en: string | null; audioBase64: string | null; options: string[]; answerIndex: number })
  | ({ type: "listen_type"; id: number; wordId: number; sentenceEs: string; sentenceEn: string | null; form: string; audioBase64: string | null; answer: string })
  | ({ type: "build"; id: number; wordId: number; sentenceEs: string; sentenceEn: string; tiles: string[]; answer: string; phrase: PhraseCard | null })
  | ({ type: "cloze"; id: number; wordId: number; sentenceEs: string; sentenceEn: string; options: string[]; answerIndex: number; grammar: GrammarNote | null; phrase: PhraseCard | null })
  | ({ type: "write"; id: number; wordId: number; meaning: string; sentenceEs: string | null; sentenceEn: string | null; answer: string; hint: string; audioBase64: string | null; phrase: PhraseCard | null })
  | ({ type: "conjugation"; id: number; wordId: number; verb: string; verbEn: string | null; tense: string; person: string; answer: string; hint: string; twins: string[] })
  | ({ type: "speak"; id: number; wordId: number; sentenceEs: string; sentenceEn: string | null; audioBase64: string | null })
  | ({ type: "review_card"; id: number; wordId: number; es: string; en: string; article: string | null; gender: string | null; exampleEs: string | null; exampleEn: string | null; audioBase64: string | null; phrase: PhraseCard | null; adultNote: AdultNote | null });

/** What to know about a word that is only for adults before saying it. */
export interface AdultNote {
  /** how strong it is, from 1 to 3; 0 is no swear word at all, and a slur has none */
  strength: number | null;
  /** who says it, and how it sounds */
  text: Bilingual;
  /** of a slur, the people it hurts */
  against: Bilingual | null;
}

/** What a question about grammar is about. */
export interface GrammarNote {
  point: string;
  /** why the right answer is right, for whoever missed it */
  why: Bilingual;
}

export interface RoundResult {
  roundIndex: number;
  correct: boolean;
  durationMs: number;
  /**
   * review_card rounds: the FSRS grade, 1..4. new_word and new_phrase
   * rounds: 4 says the player knows it already ("Ya me la sé"); any other
   * value, or none, introduces it.
   */
  quality?: number | null;
  missedWordIds?: number[]; // match rounds: pairs the player got wrong at least once
  /** what the player answered, as text */
  given?: string | null;
  /** listen_type rounds: whether the word being practised was written right,
   * whatever became of the rest of the sentence */
  wordCorrect?: boolean | null;
}

/** What happened, when a miss wasn't the player's fault: their answer is
 * right too, the audio couldn't be heard, or it was a slip of the finger. */
export type UndoReason = "also_right" | "not_heard" | "slip";

/** A question the player found unfair. */
export interface Disputed {
  id: number;
  /** Unix seconds */
  at: number;
  reason: string;
  roundType: string;
  /** the round as it was asked, without its audio; it may be from an older
   * Tilde, so any of its fields can be missing */
  question: Record<string, unknown>;
  given: string | null;
}

export interface RoundFeedback {
  correctAnswer: string | null;
  xpGained: number;
  combo: number;
  levelUp: LevelInfo | null;
  newBadges: Badge[];
}

export interface SessionStart {
  sessionId: number;
  kind: SessionKind;
  rounds: Round[];
}

export interface SessionSummary {
  xp: number;
  rounds: number;
  correct: number;
  minutes: number;
  newWords: string[]; // and the new set phrases
  accuracy: number;
  levelUp: LevelInfo | null;
  newBadges: Badge[];
  bestCombo: number;
  /** sentences said aloud; they are no answers, and not among the rounds */
  spoken: number;
  /** how it went, if the session was the check of a tense */
  tenseCheck: TenseCheck | null;
  /** the lesson the session was the practice of, if it was finished */
  lesson: LessonDone | null;
  /** words that were right on an earlier day, and now for the first time on a later one */
  stuck: string[];
  /** the situations the player now has the words for, thanks to those */
  situations: Bilingual[];
}

/** What the player can do by now, as far as their answers show it. */
export interface Progress {
  /** words whose last answer was right */
  right: number;
  /** those of them that have stuck: right on one day and again on a later one, with no miss since */
  stuck: number;
  /** how many have stuck for a week, a month and so on; none for a time no word has lasted */
  lasted: Lasted[];
  /** the last words answered right that haven't had another day yet */
  fresh: string[];
  /** sentences the player can read now, those with the newest words first */
  sentences: ReadNow[];
  /** every situation, in the order in which a beginner meets their words */
  situations: Situation[];
  /** how many gifts the levels reached so far have brought */
  gifts: number;
  /** the level that brings the next one; null after the last */
  nextGift: number | null;
  /** who wrote the sentences of the situations, on Tatoeba */
  authors: string[];
}

/** So many words have been right for at least so many days. */
export interface Lasted {
  days: number;
  words: number;
}

/** A sentence the player can read now, though they may never have seen it. */
export interface ReadNow {
  es: string;
  en: string;
  /** the word that opened it up; null if they knew all its words before Tilde */
  word: string | null;
  /** how many days ago they were first asked for that word */
  metDaysAgo: number | null;
}

/** Something one says in everyday life, and how many of its words the player has. */
export interface Situation {
  id: string;
  /** what it is, as it goes on after "tienes las palabras para" */
  title: Bilingual;
  sentences: Bilingual[];
  words: SituationWord[];
  /** the key of the verb tense it takes, if that isn't open */
  closedTense: string | null;
  /** the player has all its words, and its tense */
  mine: boolean;
  /** when the last of its words stuck, in Unix seconds; null if they had them before Tilde */
  since: number | null;
}

export interface SituationWord {
  wordId: number;
  lemma: string;
  state: WordState;
}

/** What is known of a word: right on two days with no miss since; said to be
 * known, by the player or the placement quiz; right, but only on one day yet;
 * never asked, or missed the last time. */
export type WordState = "stuck" | "assumed" | "fresh" | "missing";

/** A word that has stuck, and for how many days. */
export interface StuckWord {
  wordId: number;
  lemma: string;
  days: number;
}

/** The verb tenses, in the order they open. */
export interface TenseList {
  /** how many words the player has met */
  wordsMet: number;
  tenses: TenseInfo[];
}

export interface TenseInfo {
  /** see TENSE_TEXTS in tenses.ts */
  key: string;
  open: boolean;
  /** about how many words to have met before opening it */
  words: number;
}

export interface TenseCheck {
  key: string;
  passed: boolean;
}

/** A lesson in the list of them, which is in the order to take them in. */
export interface LessonInfo {
  id: string;
  title: Bilingual;
  finished: boolean;
  /** how many questions it asks */
  questions: number;
  /** how many of those the player could read now: they have met every word */
  readable: number;
  /** the key of the tense it opens */
  opens: string | null;
}

/** A lesson to read. */
export interface LessonText {
  id: string;
  title: Bilingual;
  parts: LessonPart[];
  questions: number;
  /** who wrote the sentences of its questions, on Tatoeba */
  authors: string[];
}

/** A paragraph and its examples. What is between asterisks stands out. */
export interface LessonPart {
  text: Bilingual;
  examples: Bilingual[];
}

export interface LessonDone {
  id: string;
  /** the key of the tense that it opened just now */
  opened: string | null;
}

/** A story, as the list of them has it. */
export interface StoryInfo {
  id: string;
  title: Bilingual;
  /** what it is about, in a line or two */
  about: Bilingual;
  /** it is written for a player who has met about this many words */
  level: number;
  /** how long it is, in words */
  words: number;
  /** the share of those words that the player has met, 0 to 1; names are among them */
  known: number;
  /** the tenses it uses that aren't open, by their keys in tenses.ts */
  closedTenses: string[];
  /** it is an easy read by now; advice, as any story can be opened */
  ready: boolean;
  /** when the player last got to its end, in Unix seconds */
  finishedAt: number | null;
}

export interface Story {
  info: StoryInfo;
  /** the text: the sentences of each paragraph */
  paragraphs: StorySentence[][];
  /** every word that can be tapped, once */
  words: WordHit[];
  questions: StoryQuestion[];
  audioAvailable: boolean;
}

export interface StorySentence {
  es: string;
  en: string;
  /** `es`, cut up */
  pieces: StoryPiece[];
}

/** A word, or what stands between two of them. */
export interface StoryPiece {
  text: string;
  /** null for a name, a space or a comma */
  wordId: number | null;
  /** what it means here, where that isn't what the dictionary says, with the
   * words that mean it together ("buenas noches") */
  note: Bilingual | null;
}

export interface StoryQuestion {
  question: Bilingual;
  options: Bilingual[];
  answerIndex: number;
  /** the sentence of the story that answers it */
  because: Bilingual;
}

/** What finishing a story earned. */
export interface StoryDone {
  xp: number;
  levelUp: LevelInfo | null;
}

/** Where a mission is said. */
export type Place = "casa" | "mesa" | "fuera" | "aprender" | "solo";

/** How it went, in the player's own opinion. */
export type How = "well" | "so_so" | "hard";

/** A small thing to say in real life. */
export interface MissionInfo {
  id: string;
  place: Place;
  /** a good time for it is once the player has met about this many words */
  level: number;
  /** they have. Advice: any mission can be picked */
  ready: boolean;
  when: Bilingual;
  say: Bilingual;
  /** what the other person may answer; nothing for one said to oneself */
  hear: Bilingual[];
  /** what one can say then */
  then: Bilingual | null;
  /** when the player last said it, in unix seconds */
  saidAt: number | null;
}

/** Something the player has said in real life. */
export interface Said {
  id: number;
  at: number; // unix seconds
  say: Bilingual;
  how: How;
  note: string | null;
}

export interface Missions {
  missions: MissionInfo[];
  /** the one to show, by id; null when none is left, or no place is wanted */
  now: string | null;
  /** Home may bring it up today */
  propose: boolean;
  placesOff: Place[];
  said: Said[]; // newest first
  audioAvailable: boolean;
}

/** Something short to learn by heart and perform. */
export interface Piece {
  id: string;
  /** one of the player's own may have no English */
  title: Bilingual;
  about: Bilingual | null;
  lines: PieceLine[];
  /** the player wrote it */
  own: boolean;
  /** it is about whoever says it: to be changed first */
  yours: boolean;
  rehearsals: number;
  /** with how little of the text at best: see `Help` in life.ts */
  leastHelp: number | null;
  /** when it was last performed in front of somebody, in unix seconds */
  performedAt: number | null;
}

export interface PieceLine {
  say: Bilingual;
  /** what to do while saying it */
  act: Bilingual | null;
}

/** What a mission said, a rehearsal or a performance earned. */
export interface LifeDone {
  xp: number;
  levelUp: LevelInfo | null;
  newBadges: Badge[];
}

export interface PlacementItem {
  wordId: number;
  lemma: string;
  options: string[];
  answerIndex: number;
}

/** Easiest question first. It is over after the last, or as soon as this many have been missed. */
export interface PlacementQuiz {
  items: PlacementItem[];
  stopAfterMisses: number;
}

export interface PlacementAnswer {
  wordId: number;
  correct: boolean;
}

export interface PlacementResult {
  frontierRank: number;
  /** the words that are taken as known because of it */
  wordsMarkedKnown: number;
  /** those that an earlier quiz took as known and that are new again */
  wordsNewAgain: number;
}

export interface WordHit {
  wordId: number;
  lemma: string;
  pos: string | null;
  /** how common it is: 1 is the commonest word of all */
  rank: number;
  glossEn: string | null;
  glossEs: string | null;
  /** these three as in WordCard */
  article: string | null;
  gender: string | null;
  ipa: string | null;
  known: boolean;
  /** the player has a card for the word, known or still being learned */
  inDeck: boolean;
  /** it is among the words the player typed in ("Mis palabras") */
  own: boolean;
  /** it is only for adults: it comes up in their sessions, and in no other */
  adult: boolean;
}

/** Something the player heard and typed in: a word of the dictionary, or a
 * text of their own. */
export interface OwnWord {
  id: number;
  /** as they typed it */
  es: string;
  /** what they say it means; null for a word of the dictionary, which knows,
   * and for a text whose meaning they have still to find out */
  en: string | null;
  word: WordHit | null;
  state: OwnState;
  /** it is only for adults, and comes up in their sessions */
  adult: boolean;
  /** Unix seconds */
  addedAt: number;
}

/** "waiting": it comes up as something new in one of the next sessions. */
export type OwnState = "no_meaning" | "waiting" | "learning" | "known";

/** What Tilde makes of something the player has heard. */
export interface OwnLookup {
  /** what was typed, tidied up: what is kept, if it is kept as it is */
  text: string;
  /** the dictionary's words it may be, the likeliest first */
  words: WordHit[];
  /** those are what was typed, or its translation; otherwise they only start
   * or sound like it */
  exact: boolean;
  /** the set phrases it is, or is in */
  phrases: Phrase[];
  /** of a text of several words, the words the player has no card for */
  parts: WordHit[];
  /** what it says in English, if a sentence that Tilde has says just that */
  meaning: string | null;
}

/** How many of the new words are from the player's topics: one, two or three
 * in four. */
export type TopicShare = "little" | "half" | "most";

/** The topics to pick from, and what is picked. */
export interface Topics {
  topics: TopicInfo[];
  share: TopicShare;
}

export interface TopicInfo {
  key: string;
  /** an emoji */
  icon: string;
  title: Bilingual;
  /** the player made it */
  own: boolean;
  on: boolean;
  /** how many words it has, and how many of those they have met */
  total: number;
  met: number;
}

/** A topic and its words, the commonest first. */
export interface TopicDetail {
  topic: TopicInfo;
  words: WordHit[];
  /** the words that the player took out of it */
  leftOut: WordHit[];
}

/** What came of adding something. */
export interface OwnAdded {
  word: OwnWord;
  newBadges: Badge[];
}

export interface ConjRow {
  tense: string;
  person: string;
  form: string;
}

export interface ExSentence {
  id: number;
  es: string;
  en: string | null;
  mined: boolean;
  /** whose it is ("ana, luis · Tatoeba"), to be shown with it */
  credit: string | null;
}

export interface CardStateInfo {
  state: string;
  dueInDays: number;
  reps: number;
  lapses: number;
  strength: number;
}

export interface WordDetail {
  word: WordHit;
  /** as on the word's card in a session */
  adultNote: AdultNote | null;
  audioAvailable: boolean;
  card: CardStateInfo | null;
  conjugations: ConjRow[] | null;
  sentences: ExSentence[];
  synonyms: SynonymGroup[];
  phrases: Phrase[];
}

/** The words that share one meaning of a word. */
export interface SynonymGroup {
  /** in English, one part of the word's gloss: "to happen" */
  meaning: string;
  words: WordLink[];
}

export interface WordLink {
  wordId: number;
  lemma: string;
}

/** A set phrase: several words with a meaning of their own. */
export interface Phrase {
  id: number;
  es: string;
  glossEn: string;
  exampleEs: string | null;
  exampleEn: string | null;
  /** whose example it is */
  credit: string | null;
}

export interface ImportReport {
  fileTitle: string;
  sentencesFound: number;
  /** enough of it in words Tilde knows to be mined, new or not */
  sentencesRecognised: number;
  sentencesAdded: number;
  wordsMatched: number;
  topWords: WordHit[];
}

export interface MinedSentence {
  id: number;
  es: string;
  en: string | null;
  source: string;
  createdAt: number;
  inDeck: boolean;
}

/** One page of the mined sentences, newest first. */
export interface SentencePage {
  sentences: MinedSentence[];
  /** how many sentences there are in all, not just on this page */
  total: number;
}

export interface SeriesPoint {
  label: string;
  value: number;
}

export interface StatsData {
  minutesPerWeek: SeriesPoint[];
  xpPerWeek: SeriesPoint[];
  /** one point per day played; `label` is the local date, `YYYY-MM-DD` */
  cumulativeWords: SeriesPoint[];
  /** `null` until a round has been graded: "no answers yet" is not 0% */
  accuracyAllTime: number | null;
  gameMix: SeriesPoint[];
}

/** how fast Tilde speaks: at 100, 70 or 50% of its normal pace */
export type Pace = "normal" | "slow" | "slower";

export interface Settings {
  definitionLang: string; // "en" | "es"
  sessionLength: string; // "quick" | "standard" | "deep"
  soundEnabled: boolean;
  /** whether ordinary sessions may ask for a sentence said aloud */
  speakingEnabled: boolean;
  /** whether Home brings up a mission now and then */
  missionsEnabled: boolean;
  /** how fast Tilde speaks, everywhere */
  speechPace: Pace;
  targetLang: string;
}

export interface TtsInfo {
  engine: string;
  voice: string;
}

/** A word of a sentence the player has said aloud. Not a mark: the
 * recogniser gets words wrong too. */
export interface SaidWord {
  /** as it stands in the sentence, with its punctuation */
  text: string;
  understood: boolean;
  /** what was heard in its place, if that was the same every time */
  instead: string | null;
}

export type BackupKind = "manual" | "auto" | "before-reset" | "before-restore" | "before-update";

export interface BackupInfo {
  path: string;
  name: string;
  kind: BackupKind;
  createdAt: number; // unix seconds
  sizeBytes: number;
  /** the computer whose progress it holds. Until January 2027 a backup didn't
   * say, and in a folder that others may use it is "unknown". */
  from: "this" | "other" | "unknown";
  /** what the other computer is called, if the backup says */
  computer: string | null;
  /** how many words are in it, if it says */
  words: number | null;
  /** a copy of damaged progress, kept before a restore: it can't be restored */
  damaged: boolean;
}

/** A backup that could not be written, for Settings to show. */
export interface BackupProblem {
  message: string;
  at: number; // unix seconds
  /** only the chosen folder wouldn't take it: the backup is in Tilde's own */
  elsewhere: boolean;
}

export interface BackupFolder {
  dir: string;
  isDefault: boolean;
  backups: BackupInfo[]; // newest first, those in Tilde's own folder too
  /** set while the latest automatic backup into this folder has failed */
  lastError: BackupProblem | null;
  /** why Tilde can't get at the folder that was chosen, if it can't */
  unreachable: string | null;
}

/** Something happened to the progress file while Tilde was closed. */
export interface Notice {
  /** what Tilde found in place of the progress */
  what: "damaged" | "missing";
  at: number; // unix seconds
  /** where the damaged file is kept */
  aside: string | null;
  /** when the backup was made that took its place (unix seconds). null if none
   * did, and the player starts with nothing. */
  recovered: number | null;
  /** there are backups to choose from in Settings */
  others: boolean;
}
