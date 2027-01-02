//! Shared serde types used across the Tauri app, pipeline and (mirrored in TS)
//! by the frontend. Everything is camelCase on the wire.

use serde::{Deserialize, Serialize};

pub const TARGET_LANG: &str = "es";

/// A text and its English.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Bilingual {
    pub es: String,
    pub en: String,
}

impl Bilingual {
    pub fn new(es: &str, en: &str) -> Bilingual {
        Bilingual { es: es.into(), en: en.into() }
    }
}

// ---------------------------------------------------------------------------
// Profile / gamification
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    pub xp: i64,
    pub level: i32,
    pub level_name: Bilingual,
    pub level_progress: f32,
    pub words_known: i64,
    pub words_learning: i64,
    pub minutes_total: i64,
    /// All the words that are due, and texts of the player's own.
    pub reviews_due: i64,
    /// How many reviews a session of each kind would go over right now, by the
    /// session kind ("quick", "standard", "deep", "review_only",
    /// "articles_phrases", "adults"). What Home shows: how much is waiting in
    /// all is nothing that one session has to do.
    pub reviews_by_kind: std::collections::BTreeMap<String, i64>,
    /// New words each kind of session would introduce right now, keyed by
    /// the session kind ("quick", "standard", "deep", "review_only",
    /// "adults").
    pub new_words_by_kind: std::collections::BTreeMap<String, i64>,
    /// Articles and set phrases to go over again: they have review dates of
    /// their own, which `reviews_due` doesn't count.
    pub articles_phrases_due: i64,
    /// Words the player keeps missing, as many as a session goes over.
    pub tricky_words: i64,
    /// What there is to go over again in the sessions for adults. No other
    /// number counts it.
    pub adults_due: i64,
    pub days_since_last_session: i64,
    pub sessions_total: i64,
    pub badges_count: i64,
    pub definition_lang: String,
    pub tts_available: bool,
    pub target_lang: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LevelInfo {
    pub level: i32,
    pub name: Bilingual,
    pub xp_into_level: i64,
    pub xp_for_next: i64,
    /// What reaching it brings. The first level brings nothing, and neither
    /// do those after the last gift.
    pub gift: Option<Gift>,
}

/// What a new level brings: an expression that people use in Spain.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Gift {
    pub level: i32,
    pub es: String,
    pub en: String,
    /// Word for word, in English, where that says something else.
    pub literal: Option<String>,
    /// When it is said.
    pub when: Bilingual,
    pub example: Bilingual,
    /// Who wrote the example on Tatoeba.
    pub author: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Badge {
    pub id: String,
    pub name: Bilingual,
    pub description: Bilingual,
    pub earned_at: Option<i64>,
}

// ---------------------------------------------------------------------------
// Sessions & rounds
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum SessionKind {
    Quick,
    Standard,
    Deep,
    Sidecar,
    ReviewOnly,
    /// El or la, and set phrases.
    ArticlesPhrases,
    /// Sentences to say aloud, and nothing else.
    Speaking,
    /// The words the player keeps missing.
    TrickyWords,
    /// The words and the sentences that are only for adults.
    Adults,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordCard {
    pub word_id: i64,
    pub lemma: String,
    pub pos: Option<String>,
    /// How common it is: 1 is the commonest word of all.
    pub rank: i64,
    pub gloss_en: Option<String>,
    pub gloss_es: Option<String>,
    /// A noun's article as it is learned with it ("el", "la", "el/la",
    /// "los", "las"); none for the other parts of speech.
    pub article: Option<String>,
    /// "m", "f" or "mf". Not always what the article says: "el agua" is
    /// feminine.
    pub gender: Option<String>,
    /// How it is said in Spain, "/ˈkasa/".
    pub ipa: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
// `rename_all` only renames the variant tags; the fields inside each variant
// need `rename_all_fields` to come out camelCase like everything else.
#[serde(tag = "type", rename_all = "snake_case", rename_all_fields = "camelCase")]
pub enum Round {
    /// Intro card shown the first time a new word is encountered.
    NewWord {
        id: i64,
        word: WordCard,
        /// The player heard it somewhere and typed it in.
        own: bool,
        /// The topic that brought it, if one did: "🏠 En casa".
        topic: Option<Bilingual>,
        /// For a word that is only for adults.
        adult_note: Option<AdultNote>,
        example_es: Option<String>,
        example_en: Option<String>,
        audio_base64: Option<String>,
    },
    /// Intro card shown the first time a set phrase comes up, or something
    /// the player typed in that the dictionary doesn't have.
    NewPhrase {
        id: i64,
        phrase: PhraseCard,
        own: bool,
        example_es: Option<String>,
        example_en: Option<String>,
        audio_base64: Option<String>,
    },
    /// The card of a word that the player keeps missing, shown again. With
    /// `mixed_up`, next to the word they keep taking it for.
    TrickyWord {
        id: i64,
        word: WordCard,
        example_es: Option<String>,
        example_en: Option<String>,
        /// Words the player has met that mean the same.
        synonyms: Vec<String>,
        mixed_up: Option<Box<MixedUp>>,
        audio_base64: Option<String>,
    },
    /// Multiple-choice: translate a word (either direction).
    Choice {
        id: i64,
        word_id: i64,
        prompt: String,
        prompt_lang: String,
        options: Vec<String>,
        answer_index: i32,
        audio_base64: Option<String>,
        /// Set when the question is about grammar and not about the word:
        /// `word_id` is 0 then.
        grammar: Option<GrammarNote>,
        /// The set phrase it asks about, if it isn't about a word. The word
        /// is then one of the phrase's.
        phrase: Option<PhraseCard>,
    },
    /// "El" or "la" for a noun whose meaning is known.
    Article {
        id: i64,
        word_id: i64,
        noun: String,
        /// Its meaning, always shown: "la frente" and "el frente" are two.
        gloss: String,
        /// "el" or "la": what the player picks.
        article: String,
        /// "m" or "f": "el agua" is feminine.
        gender: String,
        /// How it ends, if that says something about its gender ("ción").
        ending: Option<String>,
        /// The ending says the other gender: "la mano", "el problema".
        exception: bool,
        /// The noun with its article.
        audio_base64: Option<String>,
    },
    /// Match several ES words to EN glosses.
    Match {
        id: i64,
        pairs: Vec<MatchPair>,
    },
    /// Hear a word, pick the matching text.
    Listen {
        id: i64,
        word_id: i64,
        /// The Spanish the audio says, for speaking it when no audio came
        /// with the round (options may be meanings, not the word itself).
        es: String,
        /// What it means, for whoever wants to know once it is answered.
        en: Option<String>,
        audio_base64: Option<String>,
        options: Vec<String>,
        answer_index: i32,
    },
    /// Hear a sentence, type what you hear (lenient grading).
    ListenType {
        id: i64,
        word_id: i64,
        sentence_es: String,
        /// What it says, for whoever wants to know once it is answered.
        sentence_en: Option<String>,
        /// The word being practised as the sentence has it ("comió"), in
        /// lowercase. The word is graded by whether this was written, the
        /// round by the whole sentence.
        form: String,
        audio_base64: Option<String>,
        answer: String,
    },
    /// Rebuild a Spanish sentence from shuffled tiles.
    Build {
        id: i64,
        word_id: i64,
        sentence_es: String,
        sentence_en: String,
        tiles: Vec<String>,
        answer: String,
        /// Set when it is a phrase of the player's own, and not a sentence
        /// for a word: `word_id` is 0 then.
        phrase: Option<PhraseCard>,
    },
    /// Fill in the missing word in a sentence.
    Cloze {
        id: i64,
        word_id: i64,
        sentence_es: String,
        sentence_en: String,
        options: Vec<String>,
        answer_index: i32,
        /// As in `Choice`.
        grammar: Option<GrammarNote>,
        phrase: Option<PhraseCard>,
    },
    /// Write the word for a meaning, with nothing to pick it from.
    Write {
        id: i64,
        word_id: i64,
        /// In English, or the Spanish definition, as in `Choice`.
        meaning: String,
        /// A sentence with a gap for the word, and what it says in English:
        /// both or neither.
        sentence_es: Option<String>,
        sentence_en: Option<String>,
        /// The word as the dictionary has it.
        answer: String,
        hint: String,
        /// The word, for when it has been answered.
        audio_base64: Option<String>,
        /// As in `Build`.
        phrase: Option<PhraseCard>,
    },
    /// Conjugate a verb: "tú ___ (hablar, presente)".
    Conjugation {
        id: i64,
        word_id: i64,
        verb: String,
        verb_en: Option<String>,
        tense: String,
        person: String,
        answer: String,
        hint: String,
        /// The verb's other forms that differ from the answer in their
        /// accents only ("hablo" for "habló"). To write one of these is to
        /// give another form; any other slip with an accent is a slip.
        twins: Vec<String>,
    },
    /// Say a sentence aloud, then hear it from Tilde and from oneself. The
    /// recording never leaves the page, so there is nothing to grade.
    Speak {
        id: i64,
        word_id: i64,
        sentence_es: String,
        sentence_en: Option<String>,
        audio_base64: Option<String>,
    },
    /// Classic FSRS flashcard for due reviews.
    ReviewCard {
        id: i64,
        word_id: i64,
        es: String,
        en: String,
        /// `es`'s, as in `WordCard`.
        article: Option<String>,
        gender: Option<String>,
        example_es: Option<String>,
        example_en: Option<String>,
        audio_base64: Option<String>,
        /// As in `Build`.
        phrase: Option<PhraseCard>,
        /// As in `NewWord`.
        adult_note: Option<AdultNote>,
    },
}

/// What to know about a word that is only for adults before saying it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct AdultNote {
    /// How strong it is, from 1 to 3. 0 is no swear word at all ("orgasmo");
    /// a slur has none.
    pub strength: Option<u8>,
    /// Who says it, and how it sounds.
    pub text: Bilingual,
    /// Of a slur, the people it hurts.
    pub against: Option<Bilingual>,
}

/// What a question about grammar is about.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GrammarNote {
    /// What the answer is a review of: a key in `items`.
    pub point: String,
    /// Why the right answer is right, for whoever missed it.
    pub why: Bilingual,
}

/// A set phrase in a round, with what it means.
#[derive(Debug, Clone, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "camelCase")]
pub struct PhraseCard {
    pub es: String,
    pub en: String,
}

/// The word that another one is mistaken for.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MixedUp {
    pub word: WordCard,
    pub example_es: Option<String>,
    pub example_en: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MatchPair {
    pub word_id: i64,
    pub es: String,
    pub en: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundResult {
    pub round_index: usize,
    pub correct: bool,
    pub duration_ms: i64,
    /// For ReviewCard rounds: FSRS grade 1=Again 2=Hard 3=Good 4=Easy.
    /// For NewWord and NewPhrase rounds: 4 says the player knows it already.
    #[serde(default)]
    pub quality: Option<i32>,
    /// For Match rounds: the pairs the player got wrong at least once. The
    /// rest are graded as known.
    #[serde(default)]
    pub missed_word_ids: Vec<i64>,
    /// What the player answered, as text: kept with the review, and with the
    /// question if they say that it was unfair.
    #[serde(default)]
    pub given: Option<String>,
    /// For ListenType rounds: whether the word being practised was written
    /// right, whatever became of the rest of the sentence. None says no more
    /// than `correct` does.
    #[serde(default)]
    pub word_correct: Option<bool>,
}

/// What the player says happened, when a miss wasn't their fault.
#[derive(Debug, Clone, Copy, Serialize, Deserialize, PartialEq, Eq)]
#[serde(rename_all = "snake_case")]
pub enum UndoReason {
    /// Their answer is right as well.
    AlsoRight,
    /// The audio couldn't be heard or understood.
    NotHeard,
    /// A slip of the finger. It says nothing about the question.
    Slip,
}

/// A question the player found unfair, for Settings to list.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Disputed {
    pub id: i64,
    /// Unix seconds.
    pub at: i64,
    pub reason: String,
    pub round_type: String,
    /// The round as it was asked, without its audio. Not a `Round`: it may
    /// be from a version whose rounds had other fields.
    pub question: serde_json::Value,
    pub given: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct RoundFeedback {
    pub correct_answer: Option<String>,
    pub xp_gained: i32,
    pub combo: i32,
    pub level_up: Option<LevelInfo>,
    pub new_badges: Vec<Badge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionStart {
    pub session_id: i64,
    pub kind: SessionKind,
    pub rounds: Vec<Round>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SessionSummary {
    pub xp: i64,
    pub rounds: i64,
    pub correct: i64,
    pub minutes: f64,
    /// The new words, and the new set phrases.
    pub new_words: Vec<String>,
    pub accuracy: f32,
    pub level_up: Option<LevelInfo>,
    pub new_badges: Vec<Badge>,
    pub best_combo: i32,
    /// Sentences said aloud. They are no answers, and count in neither
    /// `rounds` nor `correct`.
    pub spoken: i64,
    /// How it went, if the session was the check of a tense.
    pub tense_check: Option<TenseCheck>,
    /// The lesson the session was the practice of, if it was finished.
    pub lesson: Option<LessonDone>,
    /// The words that were right on an earlier day, and now for the first
    /// time on a later one: they have stuck.
    pub stuck: Vec<String>,
    /// The situations the player now has the words for, thanks to those.
    pub situations: Vec<Bilingual>,
}

// ---------------------------------------------------------------------------
// Progress
// ---------------------------------------------------------------------------

/// What the player can do by now, as far as their answers show it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Progress {
    /// Words whose last answer was right.
    pub right: i64,
    /// Those of them that have stuck: right on one day and again on a later
    /// one, with no miss since.
    pub stuck: i64,
    /// How many have stuck for a week, a month and so on, the shortest time
    /// first. A time that no word has lasted is left out.
    pub lasted: Vec<Lasted>,
    /// The last words answered right that haven't had another day yet.
    pub fresh: Vec<String>,
    /// Sentences the player can read now, those with the newest words first.
    pub sentences: Vec<ReadNow>,
    /// Every situation there is, in the order in which a beginner meets their
    /// words.
    pub situations: Vec<Situation>,
    /// How many gifts the levels reached so far have brought.
    pub gifts: i64,
    /// The level that brings the next one; `None` after the last.
    pub next_gift: Option<i32>,
    /// Who wrote the sentences of the situations, on Tatoeba.
    pub authors: Vec<String>,
}

/// So many words have been right for at least so many days.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lasted {
    pub days: i64,
    pub words: i64,
}

/// A sentence the player can read now, though they may never have seen it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ReadNow {
    pub es: String,
    pub en: String,
    /// The word that opened it up. `None` if it is made of words they knew
    /// before Tilde.
    pub word: Option<String>,
    /// How many days ago they were first asked for that word.
    pub met_days_ago: Option<i64>,
}

/// Something one says in everyday life, the sentences that do for it, and
/// how many of their words the player has.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Situation {
    pub id: String,
    /// What it is, as it goes on after "you have the words to".
    pub title: Bilingual,
    pub sentences: Vec<Bilingual>,
    pub words: Vec<SituationWord>,
    /// The key of the verb tense it takes, if that isn't open.
    pub closed_tense: Option<String>,
    /// The player has all its words, and its tense.
    pub mine: bool,
    /// When the last of its words stuck, in Unix seconds. `None` if it isn't
    /// the player's, or was before they started.
    pub since: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SituationWord {
    pub word_id: i64,
    pub lemma: String,
    pub state: WordState,
}

/// What is known of a word a situation takes.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub enum WordState {
    /// The answers show it: right on two days, with no miss since.
    Stuck,
    /// The player said so, or the placement quiz made it likely.
    Assumed,
    /// Right the last time, but not on a later day yet.
    Fresh,
    /// Never asked, or missed the last time.
    Missing,
}

/// A word that has stuck, and for how many days.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StuckWord {
    pub word_id: i64,
    pub lemma: String,
    pub days: i64,
}

// ---------------------------------------------------------------------------
// Tenses
// ---------------------------------------------------------------------------

/// The verb tenses, in the order they open.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TenseList {
    /// How many words the player has met.
    pub words_met: i64,
    pub tenses: Vec<TenseInfo>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TenseInfo {
    pub key: String,
    pub open: bool,
    /// About how many words to have met before opening it.
    pub words: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TenseCheck {
    pub key: String,
    pub passed: bool,
}

// ---------------------------------------------------------------------------
// Grammar lessons
// ---------------------------------------------------------------------------

/// A lesson in the list of them, which is in the order to take them in.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonInfo {
    pub id: String,
    pub title: Bilingual,
    pub finished: bool,
    /// How many questions it asks.
    pub questions: i64,
    /// How many of those the player could read now: they have met every word.
    pub readable: i64,
    /// The key of the tense it opens.
    pub opens: Option<String>,
}

/// A lesson to read.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonText {
    pub id: String,
    pub title: Bilingual,
    pub parts: Vec<LessonPart>,
    pub questions: i64,
    /// Who wrote the sentences of its questions, on Tatoeba.
    pub authors: Vec<String>,
}

/// A paragraph and its examples. What is between asterisks stands out.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonPart {
    pub text: Bilingual,
    pub examples: Vec<Bilingual>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LessonDone {
    pub id: String,
    /// The key of the tense that it opened just now.
    pub opened: Option<String>,
}

// ---------------------------------------------------------------------------
// Stories
// ---------------------------------------------------------------------------

/// A story, as the list of them has it.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryInfo {
    pub id: String,
    pub title: Bilingual,
    /// What it is about, in a line or two.
    pub about: Bilingual,
    /// It is written for a player who has met about this many words.
    pub level: i64,
    /// How long it is, in words.
    pub words: i64,
    /// The share of those words that the player has met, 0 to 1. Names are
    /// among them: there is nothing to know about "Luis".
    pub known: f64,
    /// The tenses it uses that the player doesn't have open.
    pub closed_tenses: Vec<String>,
    /// It is an easy read by now. Advice: any story can be opened.
    pub ready: bool,
    /// When the player last got to its end, in Unix seconds.
    pub finished_at: Option<i64>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Story {
    pub info: StoryInfo,
    /// The text: the sentences of each paragraph.
    pub paragraphs: Vec<Vec<StorySentence>>,
    /// Every word that can be tapped, once.
    pub words: Vec<WordHit>,
    pub questions: Vec<StoryQuestion>,
    pub audio_available: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StorySentence {
    pub es: String,
    pub en: String,
    /// `es`, cut up.
    pub pieces: Vec<StoryPiece>,
}

/// A word, or what stands between two of them.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryPiece {
    pub text: String,
    /// None for a name, a space or a comma.
    pub word_id: Option<i64>,
    /// What it means here, where that isn't what the dictionary says, with
    /// the words that mean it together ("buenas noches").
    pub note: Option<Bilingual>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryQuestion {
    pub question: Bilingual,
    pub options: Vec<Bilingual>,
    pub answer_index: i32,
    /// The sentence of the story that answers it.
    pub because: Bilingual,
}

/// What finishing a story earned.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StoryDone {
    pub xp: i64,
    pub level_up: Option<LevelInfo>,
}

// ---------------------------------------------------------------------------
// Spanish in real life
// ---------------------------------------------------------------------------

/// A small thing to say in real life.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MissionInfo {
    pub id: String,
    /// "casa" | "mesa" | "fuera" | "aprender" | "solo"
    pub place: String,
    /// It is a good time for it once the player has met about this many words.
    pub level: i64,
    /// They have. Advice: any mission can be picked.
    pub ready: bool,
    pub when: Bilingual,
    pub say: Bilingual,
    /// What the other person may answer. Nothing for one said to oneself.
    pub hear: Vec<Bilingual>,
    /// What one can say then.
    pub then: Option<Bilingual>,
    /// When the player last said it, in Unix seconds.
    pub said_at: Option<i64>,
}

/// Something the player has said in real life.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Said {
    pub id: i64,
    /// Unix seconds.
    pub at: i64,
    pub say: Bilingual,
    /// "well" | "so_so" | "hard"
    pub how: String,
    /// What the player wrote down about it.
    pub note: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Missions {
    pub missions: Vec<MissionInfo>,
    /// The one to show. None left is `None`, and so is no place wanted.
    pub now: Option<String>,
    /// Home may bring it up today.
    pub propose: bool,
    /// The places the player doesn't want missions for.
    pub places_off: Vec<String>,
    /// Newest first.
    pub said: Vec<Said>,
    pub audio_available: bool,
}

/// Something short to learn by heart and perform.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Piece {
    pub id: String,
    /// One of the player's own may have no English.
    pub title: Bilingual,
    pub about: Option<Bilingual>,
    pub lines: Vec<PieceLine>,
    /// The player wrote it.
    pub own: bool,
    /// It is about whoever says it: to be changed first.
    pub yours: bool,
    /// How often the player went through it from the first line to the last.
    pub rehearsals: i64,
    /// With how little of the text on the screen, at best: 0 is all of it,
    /// 1 the first letters, 2 nothing.
    pub least_help: Option<i64>,
    /// When it was last performed in front of somebody, in Unix seconds.
    pub performed_at: Option<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PieceLine {
    pub say: Bilingual,
    /// What to do while saying it.
    pub act: Option<Bilingual>,
}

/// What a mission said, a rehearsal or a performance earned.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct LifeDone {
    pub xp: i64,
    pub level_up: Option<LevelInfo>,
    pub new_badges: Vec<Badge>,
}

// ---------------------------------------------------------------------------
// Placement
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacementItem {
    pub word_id: i64,
    pub lemma: String,
    pub options: Vec<String>,
    pub answer_index: i32,
}

/// The placement quiz, easiest question first. It is over after the last one,
/// or as soon as this many have been missed.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacementQuiz {
    pub items: Vec<PlacementItem>,
    pub stop_after_misses: i32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacementAnswer {
    pub word_id: i64,
    pub correct: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct PlacementResult {
    pub frontier_rank: i64,
    /// The words that are taken as known because of it.
    pub words_marked_known: i64,
    /// Those that an earlier quiz took as known and that are new again.
    #[serde(default)]
    pub words_new_again: i64,
}

// ---------------------------------------------------------------------------
// Words, sentences, mining, stats
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordHit {
    pub word_id: i64,
    pub lemma: String,
    pub pos: Option<String>,
    pub rank: i64,
    pub gloss_en: Option<String>,
    pub gloss_es: Option<String>,
    /// As in `WordCard`.
    pub article: Option<String>,
    pub gender: Option<String>,
    pub ipa: Option<String>,
    pub known: bool,
    /// The player has a card for the word, known or still being learned.
    pub in_deck: bool,
    /// It is among the words the player typed in ("Mis palabras").
    pub own: bool,
    /// It is only for adults: it comes up in their sessions, and in no other.
    pub adult: bool,
}

/// Something the player heard and typed in: a word of the dictionary, or a
/// text of their own.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnWord {
    pub id: i64,
    /// As they typed it.
    pub es: String,
    /// What they say it means. None for a word of the dictionary, which knows,
    /// and for a text whose meaning they have still to find out.
    pub en: Option<String>,
    pub word: Option<WordHit>,
    pub state: OwnState,
    /// It is only for adults, and comes up in their sessions.
    pub adult: bool,
    pub added_at: i64,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum OwnState {
    /// Nobody has said what it means, so there is nothing to ask.
    NoMeaning,
    /// It comes up as something new in one of the next sessions.
    Waiting,
    Learning,
    Known,
}

/// What Tilde makes of something the player has heard.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnLookup {
    /// What was typed, tidied up: what is kept, if it is kept as it is.
    pub text: String,
    /// The dictionary's words it may be, the likeliest first.
    pub words: Vec<WordHit>,
    /// Those are what was typed, or its translation. Otherwise they only
    /// start or sound like it.
    pub exact: bool,
    /// The set phrases it is, or is in.
    pub phrases: Vec<Phrase>,
    /// Of a text of several words, the words the player has no card for.
    pub parts: Vec<WordHit>,
    /// What it says in English, if a sentence that Tilde has says just that.
    pub meaning: Option<String>,
}

/// How many of the new words are from the topics that the player has on.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum TopicShare {
    Little,
    #[default]
    Half,
    Most,
}

/// The topics to pick from, and what is picked.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Topics {
    pub topics: Vec<TopicInfo>,
    pub share: TopicShare,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicInfo {
    pub key: String,
    /// An emoji.
    pub icon: String,
    pub title: Bilingual,
    /// The player made it.
    pub own: bool,
    pub on: bool,
    /// How many words it has, and how many of those they have met.
    pub total: usize,
    pub met: usize,
}

/// A topic and its words, the commonest first.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TopicDetail {
    pub topic: TopicInfo,
    pub words: Vec<WordHit>,
    /// The words that the player took out of it.
    pub left_out: Vec<WordHit>,
}

/// What came of adding something.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct OwnAdded {
    pub word: OwnWord,
    pub new_badges: Vec<Badge>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ConjRow {
    pub tense: String,
    pub person: String,
    pub form: String,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordDetail {
    pub word: WordHit,
    /// As on the word's card in a session.
    pub adult_note: Option<AdultNote>,
    pub audio_available: bool,
    pub card: Option<CardStateInfo>,
    pub conjugations: Option<Vec<ConjRow>>,
    pub sentences: Vec<ExSentence>,
    pub synonyms: Vec<SynonymGroup>,
    pub phrases: Vec<Phrase>,
}

/// The words that share one meaning of a word.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SynonymGroup {
    /// In English, one part of the word's gloss: "to happen".
    pub meaning: String,
    pub words: Vec<WordLink>,
}

/// A word named on another's card, to open its own from there.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct WordLink {
    pub word_id: i64,
    pub lemma: String,
}

/// A set phrase: several words with a meaning of their own.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Phrase {
    pub id: i64,
    pub es: String,
    pub gloss_en: String,
    pub example_es: Option<String>,
    pub example_en: Option<String>,
    /// Whose example it is, to be shown with it.
    pub credit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ExSentence {
    pub id: i64,
    pub es: String,
    pub en: Option<String>,
    pub mined: bool,
    /// Whose it is, to be shown with it.
    pub credit: Option<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct CardStateInfo {
    pub state: String,
    pub due_in_days: f64,
    pub reps: i64,
    pub lapses: i64,
    pub strength: f32,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportReport {
    pub file_title: String,
    pub sentences_found: i64,
    /// Sentences with enough words Tilde knows to be mined, whether new or
    /// already mined: none in a file that has sentences means it is not
    /// Spanish subtitles or text at all, rather than nothing new.
    pub sentences_recognised: i64,
    pub sentences_added: i64,
    pub words_matched: i64,
    pub top_words: Vec<WordHit>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MinedSentence {
    pub id: i64,
    pub es: String,
    pub en: Option<String>,
    pub source: String,
    pub created_at: i64,
    pub in_deck: bool,
}

/// One page of the mined sentences, newest first.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SentencePage {
    pub sentences: Vec<MinedSentence>,
    /// How many sentences there are in all, not just on this page.
    pub total: i64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SeriesPoint {
    pub label: String,
    pub value: f64,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct StatsData {
    pub minutes_per_week: Vec<SeriesPoint>,
    pub xp_per_week: Vec<SeriesPoint>,
    /// One point per day played; `label` is the local date, `YYYY-MM-DD`.
    pub cumulative_words: Vec<SeriesPoint>,
    /// `None` until a round has been graded: "no answers yet" is not 0%.
    pub accuracy_all_time: Option<f32>,
    pub game_mix: Vec<SeriesPoint>,
}

/// For a page of an older Tilde that is still open and doesn't send the field.
fn yes() -> bool {
    true
}

/// How fast Tilde speaks.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Pace {
    #[default]
    Normal,
    /// 30% slower
    Slow,
    /// 50% slower
    Slower,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    pub definition_lang: String,
    pub session_length: String,
    pub sound_enabled: bool,
    /// Whether ordinary sessions may ask for a sentence said aloud.
    #[serde(default = "yes")]
    pub speaking_enabled: bool,
    /// Whether Home brings up a mission now and then.
    #[serde(default = "yes")]
    pub missions_enabled: bool,
    /// How fast Tilde speaks, everywhere. The normal pace for a page of an
    /// older Tilde that is still open and doesn't send it.
    #[serde(default)]
    pub speech_pace: Pace,
    pub target_lang: String,
}

// ---------------------------------------------------------------------------
// TTS
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct TtsInfo {
    pub engine: String,
    pub voice: String,
}

/// A word of a sentence the player has said aloud. Not a mark: the
/// recogniser gets words wrong too.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct SaidWord {
    /// As it stands in the sentence, with its punctuation.
    pub text: String,
    pub understood: bool,
    /// What was heard in its place, if that was the same every time.
    pub instead: Option<String>,
}

// ---------------------------------------------------------------------------
// Backups
// ---------------------------------------------------------------------------

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupInfo {
    pub path: String,
    pub name: String,
    /// "manual" | "auto" | "before-reset" | "before-restore" | "before-update"
    pub kind: String,
    /// Unix seconds.
    pub created_at: i64,
    pub size_bytes: i64,
    /// The computer whose progress it holds: "this" | "other" | "unknown".
    /// Until January 2027 a backup didn't say.
    pub from: String,
    /// What the other computer is called, if the backup says.
    pub computer: Option<String>,
    /// How many words are in it, if it says.
    pub words: Option<i64>,
    /// A copy of damaged progress, kept before a restore. It can't be restored.
    pub damaged: bool,
}

/// A backup that could not be written, for Settings to show.
#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupProblem {
    pub message: String,
    /// Unix seconds.
    pub at: i64,
    /// Only the folder the player chose wouldn't take it: the backup is in
    /// Tilde's own.
    pub elsewhere: bool,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct BackupFolder {
    pub dir: String,
    pub is_default: bool,
    /// Newest first. Those in Tilde's own folder too, if another was chosen.
    pub backups: Vec<BackupInfo>,
    /// Set while the latest automatic backup into this folder has failed.
    pub last_error: Option<BackupProblem>,
    /// Why Tilde can't get at the folder that was chosen, if it can't.
    pub unreachable: Option<String>,
}

/// Something happened to the progress file while Tilde was closed, and the
/// player has to be told.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Notice {
    /// "damaged" | "missing": what Tilde found in place of the progress.
    pub what: String,
    /// When it was found, in Unix seconds.
    pub at: i64,
    /// Where the damaged file is kept.
    pub aside: Option<String>,
    /// When the backup was made that took its place, in Unix seconds. None
    /// if none did, and the player starts with nothing.
    pub recovered: Option<i64>,
    /// There are backups to choose from in Settings.
    pub others: bool,
}
