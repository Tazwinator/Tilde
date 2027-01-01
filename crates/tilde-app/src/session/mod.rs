//! Session generation, scoring and gamification.

pub mod adults;
pub mod articles;
mod conjugation;
mod grammar;
mod ladder;
mod options;
mod own;
pub mod phrases;
mod placement;
mod rounds;
mod score;
pub mod teach;
pub mod tricky;
#[cfg(test)]
mod tests;

pub use conjugation::check_passed;
pub use grammar::{lesson, Reads, LESSON_ROUNDS};
pub use ladder::{Ladder, Rung};
pub use placement::{placement_quiz, placement_result, spread_out, take_as_known};
pub use score::{answered_sql, award_badge, correct_answer_of, find_badge, is_answered, level_info, level_up, score_round, session_summary, ScoreOutcome};

use crate::content::{ContentDb, Example};
use crate::deck;
use crate::lessons::{self, Lesson};
use crate::own::Mine;
use crate::reading::{Candidate, Reader, ReadingIndex};
use crate::tenses::{self, Tense};
use crate::topics;
use crate::tts::Tts;
use ladder::Game;
use options::{gloss_in, gloss_of, options_for, Shown};
use rounds::{choice_round, dictation_round, game_round, match_chunks, speak_round};
use rusqlite::Connection;
use std::cell::{Cell, OnceCell, RefCell};
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use teach::{Next, NextWords};
use tilde_core::types::{MatchPair, Pace, Round, RoundFeedback, SessionKind, WordCard};

pub fn to_hit(w: &WordCard, known: bool, in_deck: bool, own: bool, adult: bool) -> tilde_core::types::WordHit {
    tilde_core::types::WordHit {
        word_id: w.word_id,
        lemma: w.lemma.clone(),
        pos: w.pos.clone(),
        rank: w.rank,
        gloss_en: w.gloss_en.clone(),
        gloss_es: w.gloss_es.clone(),
        article: w.article.clone(),
        gender: w.gender.clone(),
        ipa: w.ipa.clone(),
        known,
        in_deck,
        own,
        adult,
    }
}

/// The most one round adds to the time played. Long enough for a slow
/// dictation; short enough that a window left open on a round adds two
/// minutes, not the hour it sat there.
pub const ROUND_MS_CAP: i64 = 120_000;

/// A session nobody has answered for this long was abandoned (the window was
/// closed on it, the page reloaded) and is dropped when the next one starts.
/// Counted from the last answer, not the start, so a long session still
/// being played is never taken for one.
pub const STALE_S: f64 = 6.0 * 3600.0;

/// What an answer to a round is a review of.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Grades {
    /// The round is shown, or done for its own sake: there is no grade.
    Nothing,
    /// One word, or one thing learned apart from words.
    One(deck::Subject),
    /// Each pair of a match round, on its own.
    Pairs,
}

impl Grades {
    /// What the rounds of an ordinary session are about.
    pub fn of(round: &Round) -> Grades {
        match round {
            Round::NewWord { .. } | Round::NewPhrase { .. } | Round::TrickyWord { .. } | Round::Speak { .. } => Grades::Nothing,
            Round::Match { .. } => Grades::Pairs,
            // what the question is about, and none of its words
            Round::Choice { grammar: Some(note), .. } | Round::Cloze { grammar: Some(note), .. } => {
                Grades::One(deck::Subject::Item { kind: lessons::POINT, key: note.point.clone() })
            }
            // the phrase, not the words in it
            Round::Choice { phrase: Some(phrase), .. }
            | Round::Cloze { phrase: Some(phrase), .. }
            | Round::Build { phrase: Some(phrase), .. }
            | Round::Write { phrase: Some(phrase), .. }
            | Round::ReviewCard { phrase: Some(phrase), .. } => Grades::One(phrases::subject(&phrase.es)),
            // a whole sentence, asked about for the fun of it
            Round::Choice { word_id: 0, .. } => Grades::Nothing,
            // the gender, not the word
            Round::Article { word_id, .. } => Grades::One(articles::subject(*word_id)),
            Round::Choice { word_id, .. }
            | Round::Listen { word_id, .. }
            | Round::ListenType { word_id, .. }
            | Round::Build { word_id, .. }
            | Round::Cloze { word_id, .. }
            | Round::Write { word_id, .. }
            | Round::ReviewCard { word_id, .. } => Grades::One(deck::Subject::Word(*word_id)),
            // the tense, not the verb: see `conjugation`
            Round::Conjugation { tense, .. } => match tenses::by_shown(tense) {
                Some(tense) => Grades::One(deck::Subject::Item { kind: tenses::KIND, key: tense.key.into() }),
                None => Grades::Nothing,
            },
        }
    }
}

/// A miss that can still be taken back: the last round answered, until the
/// next one is or the session ends. So no grade that came after it is ever
/// overwritten.
pub struct Miss {
    pub index: usize,
    /// The session before the round.
    pub before: SessionMark,
    /// The reviews it wrote.
    pub graded: Vec<deck::Graded>,
    /// Its row in `round_log`.
    pub log_id: i64,
    /// Whether the round counted as right all the same: a match round
    /// forgives one slip, but the word that was missed is graded.
    pub round_correct: bool,
    /// What the player answered.
    pub given: Option<String>,
    pub undone: bool,
    /// The question is already in the list of unfair ones.
    pub disputed: bool,
}

pub struct Session {
    pub kind: SessionKind,
    /// The tense this session is the check of ("Ya me lo sé"), if it is one.
    pub check: Option<&'static Tense>,
    /// The lesson this session is the practice of, if it is one.
    pub lesson: Option<&'static Lesson>,
    /// Which progress it was made from (`AppState::replaced`).
    pub progress: u64,
    pub rounds: Vec<Round>,
    pub round_types: Vec<&'static str>,
    /// What each round grades, by its index.
    pub grades: Vec<Grades>,
    pub combo: i32,
    pub best_combo: i32,
    pub xp: i64,
    pub new_words: Vec<String>,
    /// Time spent on the rounds answered so far: the session's length. The
    /// rounds report it, so time away from the window is not play.
    pub active_ms: i64,
    /// When it started, in Unix seconds.
    pub started: i64,
    /// When the session started or a round of it was last answered.
    pub last_active: f64,
    /// Answers given and how many were right. An intro card is shown, not
    /// answered, and counts in neither.
    pub correct: i64,
    pub total_graded: i64,
    /// This session's row in `events`, created on the first answer.
    pub event_id: Option<i64>,
    /// The rounds already graded, by their index, and what the player was told.
    pub answered: HashMap<usize, RoundFeedback>,
    /// The last round answered, if it was a miss.
    pub last_miss: Option<Miss>,
}

/// Everything grading a round changes in a `Session`, as it was before the
/// round. If the round can't be saved, `rewind` puts it back, so the session
/// in memory never counts an answer the database doesn't have. A field that
/// grading changes must be added here too.
pub struct SessionMark {
    combo: i32,
    best_combo: i32,
    xp: i64,
    active_ms: i64,
    correct: i64,
    total_graded: i64,
    new_words: usize,
    event_id: Option<i64>,
}

impl Session {
    pub fn mark(&self) -> SessionMark {
        SessionMark {
            combo: self.combo,
            best_combo: self.best_combo,
            xp: self.xp,
            active_ms: self.active_ms,
            correct: self.correct,
            total_graded: self.total_graded,
            new_words: self.new_words.len(),
            event_id: self.event_id,
        }
    }

    pub fn rewind(&mut self, mark: SessionMark) {
        self.combo = mark.combo;
        self.best_combo = mark.best_combo;
        self.xp = mark.xp;
        self.active_ms = mark.active_ms;
        self.correct = mark.correct;
        self.total_graded = mark.total_graded;
        self.new_words.truncate(mark.new_words);
        self.event_id = mark.event_id;
    }

    /// Counts a round as if it had never been asked. The XP and the time
    /// spent stay: a miss gives a little XP too, and what it was enough for
    /// (a new level) has been shown.
    pub fn forget_answer(&mut self, before: &SessionMark) {
        self.combo = before.combo;
        self.best_combo = before.best_combo;
        self.correct = before.correct;
        self.total_graded = before.total_graded;
    }

    /// How many sentences the player has said aloud. One they skipped was
    /// never sent.
    pub fn spoken(&self) -> i64 {
        self.answered.keys().filter(|i| self.round_types[**i] == "speak").count() as i64
    }
}

pub fn round_count(kind: SessionKind) -> usize {
    match kind {
        SessionKind::Quick => 10,
        SessionKind::Standard => 18,
        SessionKind::Deep => 34,
        SessionKind::Sidecar => 12,
        SessionKind::ReviewOnly => 20,
        SessionKind::ArticlesPhrases => 12,
        SessionKind::Speaking => 8,
        // at most: a card for each of ten words, and two questions
        SessionKind::TrickyWords => 30,
        SessionKind::Adults => adults::MOST,
    }
}

/// How many new words a session of this kind introduces (with an intro card)
/// when the player has enough words in the deck to fill its games.
fn new_word_count(kind: SessionKind) -> usize {
    match kind {
        SessionKind::ReviewOnly
        | SessionKind::Sidecar
        | SessionKind::ArticlesPhrases
        | SessionKind::TrickyWords
        | SessionKind::Speaking => 0,
        SessionKind::Adults => adults::NEW,
        _ => (round_count(kind) / 5).max(2),
    }
}

/// What a mixed session of this kind aims for: (rounds, review cards, new
/// words, games).
fn shape(kind: SessionKind) -> (usize, usize, usize, usize) {
    let n = round_count(kind);
    let n_review = if kind == SessionKind::Quick { n / 3 } else { n * 2 / 5 };
    let n_new = new_word_count(kind);
    (n, n_review, n_new, n - n_review - n_new)
}

/// What a player has on their plate, which decides how many new words they get.
#[derive(Debug, Clone, Copy, Default)]
pub struct Load {
    /// Words that they have met.
    pub learning: usize,
    /// Those of them that are due.
    pub due: usize,
    /// Those that they met today.
    pub met_today: usize,
    /// What they typed in themselves and haven't been shown yet.
    pub own_waiting: usize,
    /// The texts that they typed in and that are due.
    pub own_due: usize,
}

impl Load {
    /// `live`: the words that the sessions are about (see `deck`).
    pub fn read(user: &Connection, live: &HashSet<i64>, mine: &Mine) -> Load {
        // what the player typed in and has still to be shown is new, though it
        // is in the deck, and due
        let met = |words: Vec<i64>| words.into_iter().filter(|word| !mine.waits_word(*word)).count();
        Load {
            learning: met(deck::learning_card_ids(user, live, usize::MAX)),
            due: met(deck::due_card_ids(user, live, usize::MAX)),
            met_today: deck::met_today(user, live),
            own_waiting: mine.waiting.len(),
            own_due: mine.due().len(),
        }
    }
}

/// How many new words a session of this kind introduces for a player with this
/// much on their plate. Home shows this number, so it and `gen_mixed` must both
/// get it from here.
///
/// Games only ever quiz words the player has met, so while the deck can't fill
/// them the session introduces more words instead, at most twice the usual
/// number, and is otherwise a little shorter.
///
/// The more there is to go over, the fewer: two thirds of them when it would
/// take two sessions like this one, a third when it would take three, and none
/// from five on. So new words slow down before reviews pile up, and are back
/// as soon as those are played off, in the same sitting too. The words met
/// today count, because they will all be back in a few days. What the player
/// typed in is never held up: one always comes.
pub fn planned_new_words(kind: SessionKind, load: &Load) -> usize {
    let (n, _, n_new, n_games) = shape(kind);
    let wanted = n_new + n_new.min(n_games.saturating_sub(n_new + load.learning));
    let planned = match (load.due + load.met_today) / n {
        0 | 1 => wanted,
        2 => (wanted * 2).div_ceil(3),
        3 | 4 => wanted.div_ceil(3),
        _ => 0,
    };
    planned.max(load.own_waiting.min(wanted).min(1))
}

/// How many of the reviews that are waiting a mixed session or one of only
/// reviews will go over, for Home to say. A mixed one may do a few more than
/// this: its games have some places for verb forms, genders, set phrases,
/// grammar and one of the player's own texts, and what those leave empty is
/// for reviews too.
pub fn planned_reviews(kind: SessionKind, load: &Load) -> usize {
    let (n, n_review, n_new, n_games) = shape(kind);
    if kind == SessionKind::ReviewOnly {
        return n.min(load.due + load.own_due);
    }
    let others = most_extras(n_games) + 2 * most_practice(n_games) + 1;
    let room = n_review + 2 * n_new.saturating_sub(planned_new_words(kind, load)) + n_games.saturating_sub(others);
    room.min(load.due + load.own_due.min(n_review))
}

/// How many places for games in a mixed session may go to genders and set
/// phrases.
fn most_extras(n_games: usize) -> usize {
    (n_games + 1) / 4
}

/// How many may go to verb forms, and as many again to points of grammar. It is
/// also how many dictations there are at most, and sentences to say.
fn most_practice(n_games: usize) -> usize {
    (n_games / 6).max(1)
}

/// Any number, by chance (SplitMix64, started from the clock).
fn random() -> u64 {
    thread_local!(static STATE: Cell<u64> = Cell::new(
        std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(42, |d| d.as_nanos() as u64)
    ));
    let state = STATE.get().wrapping_add(0x9E37_79B9_7F4A_7C15);
    STATE.set(state);
    let mixed = (state ^ (state >> 30)).wrapping_mul(0xBF58_476D_1CE4_E5B9);
    let mixed = (mixed ^ (mixed >> 27)).wrapping_mul(0x94D0_49BB_1331_11EB);
    mixed ^ (mixed >> 31)
}

pub(crate) fn shuffle<T>(mut v: Vec<T>) -> Vec<T> {
    shuffle_in_place(&mut v);
    v
}

fn shuffle_in_place<T>(v: &mut [T]) {
    for i in (1..v.len()).rev() {
        v.swap(i, (random() % (i as u64 + 1)) as usize);
    }
}

fn pick<T>(v: &[T], n: usize) -> Vec<T>
where
    T: Clone,
{
    shuffle(v.to_vec()).into_iter().take(n).collect()
}

/// About how long a sentence may be, in words, for a player who has met this
/// many: 5 at 100 words, 8 at 500, 11 at 2,000.
pub(crate) fn longest_sentence(met: usize) -> usize {
    (5.0 + 1.95 * (met.max(1) as f64 / 100.0).ln()).round().clamp(4.0, 13.0) as usize
}

/// Puts sentences in the order to use them in, for a player whose sentences
/// are at most `longest` words long: one of those about that long, drawn by
/// chance so that a word doesn't always come in the same one, then the
/// shorter ones, and only then the ones that are too long.
pub(crate) fn by_length(sentences: Vec<Candidate>, longest: usize) -> Vec<Candidate> {
    let mut sentences = shuffle(sentences);
    sentences.sort_by_key(|s| if s.words <= longest { (0, longest - s.words) } else { (1, s.words) });
    let short_enough = sentences.partition_point(|s| s.words <= longest);
    let about_that_long = sentences[..short_enough].partition_point(|s| s.words + 2 >= longest);
    // three at least, or a word with one long sentence would keep to it
    shuffle_in_place(&mut sentences[..about_that_long.max(3).min(short_enough)]);
    sentences
}

struct GenCtx<'a> {
    content: &'a ContentDb,
    index: &'a ReadingIndex,
    user: &'a Connection,
    tts: &'a Tts,
    pace: Pace,
    definition_lang: String,
    /// The session is for adults: it is about what is only for them, and
    /// about nothing else (see `crate::adults`).
    adults: bool,
    /// What the player can read, counting the words this session introduces
    /// up to where it has got to.
    reader: Reader<'a>,
    ladder: Ladder,
    /// What they typed in themselves.
    mine: Mine,
    /// The same reader, had they met only the words that they have recognised
    /// on an earlier day. Made when it is first asked for.
    recognised: OnceCell<Reader<'a>>,
    used_sentences: HashSet<i64>,
    to_speak: RefCell<Vec<String>>,
}

impl<'a> GenCtx<'a> {
    /// `index` is that of `content`.
    fn new(content: &'a ContentDb, index: &'a ReadingIndex, user: &'a Connection, tts: &'a Tts, definition_lang: &str) -> GenCtx<'a> {
        GenCtx::with(content, index, user, tts, definition_lang, false)
    }

    /// The same for a session for adults.
    fn for_adults(content: &'a ContentDb, index: &'a ReadingIndex, user: &'a Connection, tts: &'a Tts, definition_lang: &str) -> GenCtx<'a> {
        GenCtx::with(content, index, user, tts, definition_lang, true)
    }

    fn with(content: &'a ContentDb, index: &'a ReadingIndex, user: &'a Connection, tts: &'a Tts, definition_lang: &str, adults: bool) -> GenCtx<'a> {
        let reader = if adults { Reader::for_adults } else { Reader::new };
        GenCtx {
            content,
            index,
            user,
            tts,
            pace: crate::pace(user),
            definition_lang: definition_lang.into(),
            adults,
            reader: reader(index, deck::card_ids(user), tenses::open(user)),
            ladder: Ladder::read(user),
            mine: Mine::read(user, content, adults),
            recognised: OnceCell::new(),
            used_sentences: HashSet::new(),
            to_speak: RefCell::default(),
        }
    }

    /// Audio that's already cached. Anything else is queued for synthesis in
    /// the background rather than made here: with Piper that's a process
    /// start per round, seconds per session, and the player would wait.
    fn audio(&self, text: &str) -> Option<String> {
        let cached = self.tts.cached(text, self.pace);
        if cached.is_none() && self.tts.available() {
            self.to_speak.borrow_mut().push(text.to_string());
        }
        cached
    }

    /// The sentences of a word that the player can read, that this session
    /// hasn't used and that have at most this many characters, the best one
    /// first.
    fn unused_examples(&self, word_id: i64, max_chars: usize) -> impl Iterator<Item = Example> + 'a {
        self.unused_examples_for(&self.reader, word_id, max_chars)
    }

    /// The same for what another reader can read.
    fn unused_examples_for(&self, reader: &Reader, word_id: i64, max_chars: usize) -> impl Iterator<Item = Example> + use<'a> {
        let mut readable = reader.examples(word_id);
        readable.retain(|s| s.chars <= max_chars && !self.used_sentences.contains(&s.sentence_id));
        let content = self.content;
        let ordered = by_length(readable, longest_sentence(reader.met()));
        ordered.into_iter().filter_map(move |s| content.example(word_id, s.sentence_id))
    }

    /// What the player can read with the words that they have recognised on an
    /// earlier day: a sentence to say has no word in it that they met just now.
    fn recognised(&self) -> &Reader<'a> {
        let reader = if self.adults { Reader::for_adults } else { Reader::new };
        self.recognised.get_or_init(|| reader(self.index, self.ladder.from(Rung::Hear), self.reader.open()))
    }

    /// The words that the session is about, as far as the dictionary has them.
    fn live(&self) -> &'a HashSet<i64> {
        if self.adults { self.content.adult_ids() } else { self.content.word_ids() }
    }

    /// The sentence to show on a word's card, if there is one that the player
    /// can read. Better one that this session has used than none.
    fn example_for_card(&mut self, word_id: i64) -> (Option<String>, Option<String>) {
        if self.adults {
            return adults::example_for_card(self, word_id);
        }
        let unused = self.unused_examples(word_id, usize::MAX).next();
        let example = unused.or_else(|| {
            let used = by_length(self.reader.examples(word_id), longest_sentence(self.reader.met()));
            self.content.example(word_id, used.first()?.sentence_id)
        });
        let Some(example) = example else { return (None, None) };
        self.used_sentences.insert(example.id);
        (Some(example.es), example.en)
    }

    /// Up to `limit` words that are due, the one nearest to being forgotten
    /// first. A word that the player typed in and has still to be shown isn't
    /// due: it is new, though it is in the deck.
    fn due_words(&self, limit: usize) -> Vec<i64> {
        self.shown(deck::due_card_ids(self.user, self.live(), limit + self.mine.waiting.len()), limit)
    }

    /// The same, and then those that aren't due yet.
    fn deck_words(&self, limit: usize) -> Vec<i64> {
        self.shown(deck::learning_card_ids(self.user, self.live(), limit.saturating_add(self.mine.waiting.len())), limit)
    }

    fn shown(&self, mut words: Vec<i64>, limit: usize) -> Vec<i64> {
        words.retain(|word| !self.mine.waits_word(*word));
        words.truncate(limit);
        words
    }

    /// Up to `n` reviews: of these words, and of the texts that the player
    /// typed in, which get half the places if as many are due, and more if
    /// there are too few words.
    fn reviews(&mut self, first_id: i64, words: &[i64], n: usize) -> Rounds {
        let texts: Vec<_> = self.mine.due().into_iter().take(texts_among(n, words.len())).cloned().collect();
        let mut words = words.iter().copied().take(n - texts.len());
        let mut texts = texts.into_iter();
        let mut rounds = Rounds::new();
        loop {
            let (word, text) = (words.next(), texts.next());
            if word.is_none() && text.is_none() {
                return rounds;
            }
            if let Some(word) = word {
                let id = first_id + rounds.len() as i64;
                rounds.extend(self.review_card(id, word));
            }
            if let Some(text) = text {
                let id = first_id + rounds.len() as i64;
                rounds.extend(own::review(self, id, &text));
            }
        }
    }

    fn review_card(&mut self, id: i64, word_id: i64) -> Option<(Round, &'static str)> {
        let w = self.content.word(word_id)?;
        let (example_es, example_en) = self.example_for_card(word_id);
        let adult_note = crate::adults::note_on(self.content, &w);
        let round = Round::ReviewCard {
            id,
            word_id,
            en: gloss_of(&w, &self.definition_lang),
            example_es,
            example_en,
            audio_base64: self.audio(&w.lemma),
            es: w.lemma,
            article: w.article,
            gender: w.gender,
            phrase: None,
            adult_note,
        };
        Some((round, "review_card"))
    }
}

pub struct Generated {
    pub rounds: Vec<Round>,
    pub round_types: Vec<&'static str>,
    /// What each round grades, by its index.
    pub grades: Vec<Grades>,
    /// Texts the rounds will want spoken, in round order, not yet cached.
    pub to_speak: Vec<String>,
}

impl Generated {
    /// `to_speak`: the texts that aren't cached, in any order.
    fn new(rounds: Rounds, to_speak: Vec<String>) -> Generated {
        let (rounds, round_types): (Vec<Round>, Vec<_>) = rounds.into_iter().unzip();
        // Generation order isn't play order (gen_mixed shuffles), so queue the
        // texts in the order the rounds will be played, each once.
        let queued: HashSet<String> = to_speak.into_iter().collect();
        let mut seen = HashSet::new();
        let to_speak = rounds
            .iter()
            .flat_map(spoken_texts)
            .filter(|t| queued.contains(t) && seen.insert(t.clone()))
            .collect();
        let grades = rounds.iter().map(Grades::of).collect();
        Generated { rounds, round_types, grades, to_speak }
    }
}

/// `can_speak`: an ordinary session may ask for a sentence said aloud. There
/// is a microphone, and the player hasn't switched that off.
pub fn generate(
    kind: SessionKind,
    can_speak: bool,
    content: &ContentDb,
    user: &Connection,
    tts: &Tts,
    definition_lang: &str,
) -> Generated {
    let n = round_count(kind);
    let index = content.reading();
    let ctx = if kind == SessionKind::Adults { GenCtx::for_adults } else { GenCtx::new };
    let mut ctx = ctx(content, &index, user, tts, definition_lang);
    let rounds = match kind {
        SessionKind::Adults => adults::rounds(&mut ctx, can_speak),
        SessionKind::Sidecar => gen_sidecar(&mut ctx, n),
        SessionKind::ReviewOnly => gen_reviews(&mut ctx, n),
        SessionKind::ArticlesPhrases => gen_articles_phrases(&mut ctx, n),
        SessionKind::TrickyWords => tricky::rounds(&mut ctx),
        SessionKind::Speaking => gen_speaking(&mut ctx, n),
        _ => gen_mixed(&mut ctx, kind, can_speak),
    };
    Generated::new(rounds, ctx.to_speak.take())
}

/// The five questions that open a tense for a player who knows it already.
/// They are a test and no practice, so nothing is graded.
pub fn tense_check(content: &ContentDb, user: &Connection, tense: &Tense) -> Generated {
    let (rounds, round_types): (Vec<Round>, Vec<_>) =
        conjugation::check(content, &deck::card_ids(user), tense).into_iter().unzip();
    let grades = vec![Grades::Nothing; rounds.len()];
    Generated { rounds, round_types, grades, to_speak: Vec::new() }
}

/// What the player will hear in a round (what `audio()` was asked for).
fn spoken_texts(round: &Round) -> Vec<String> {
    match round {
        Round::NewWord { word, .. } | Round::TrickyWord { word, .. } => vec![word.lemma.clone()],
        Round::NewPhrase { phrase, .. } => vec![phrase.es.clone()],
        Round::Article { article, noun, .. } => vec![format!("{article} {noun}")],
        Round::Choice { prompt, prompt_lang, options, answer_index, .. } => {
            if prompt_lang == "es" {
                vec![prompt.clone()]
            } else {
                options.get(*answer_index as usize).cloned().into_iter().collect()
            }
        }
        Round::Listen { es, .. } => vec![es.clone()],
        Round::Write { answer, .. } => vec![answer.clone()],
        Round::ListenType { sentence_es, .. } | Round::Speak { sentence_es, .. } => vec![sentence_es.clone()],
        Round::ReviewCard { es, .. } => vec![es.clone()],
        _ => vec![],
    }
}

type Rounds = Vec<(Round, &'static str)>;

/// How many of `n` reviews may be of the player's own texts, with this many
/// words to review.
fn texts_among(n: usize, words: usize) -> usize {
    n.div_ceil(2).max(n.saturating_sub(words))
}

fn gen_reviews(ctx: &mut GenCtx, n: usize) -> Rounds {
    let due = ctx.due_words(n);
    ctx.reviews(0, &due, n)
}

fn gen_sidecar(ctx: &mut GenCtx, n: usize) -> Rounds {
    // Only words the player has met. There are no intro cards here, with a
    // film on, and a quiz on a word never shown is a guess. With no cards
    // yet there are no rounds, and the page says to play a session first.
    let due = ctx.due_words(n);
    let learning = ctx.deck_words(n * 2);

    // due cards are also learning cards; each word once
    let mut seen = HashSet::new();
    let mut words: Vec<WordCard> = Vec::new();
    for wid in due.iter().chain(learning.iter()) {
        if seen.insert(*wid) {
            if let Some(w) = ctx.content.word(*wid) {
                words.push(w);
            }
        }
    }

    let mut rounds = Vec::new();
    for (i, w) in pick(&words, n).iter().enumerate() {
        let id = i as i64;
        let rung = ctx.ladder.of(w.word_id);
        if i % 3 == 1 && rung >= Rung::Make {
            if let Some(round) = dictation_round(ctx, id, w) {
                rounds.push(round);
                continue;
            }
        }
        // a round that shows no word needs a voice to say it
        if i % 3 != 0 && rung >= Rung::Hear && ctx.tts.available() {
            let (options, answer_index) = options_for(ctx.content, w, Shown::HeardMeaning, &ctx.definition_lang);
            let round = Round::Listen {
                id,
                word_id: w.word_id,
                es: w.lemma.clone(),
                en: w.gloss_en.clone(),
                audio_base64: ctx.audio(&w.lemma),
                options,
                answer_index,
            };
            rounds.push((round, "listen"));
        } else {
            rounds.push(choice_round(ctx, id, w, Shown::Meaning));
        }
    }
    rounds
}

/// Up to `n` questions on genders and set phrases, about as many of each, and
/// more of one where there are too few of the other. First those on phrases
/// that are new, each after the card that shows it, and then the rest. `ahead`
/// fills up with what isn't due yet. The rounds are numbered from `first_id`.
fn articles_and_phrases(ctx: &mut GenCtx, first_id: i64, n: usize, most_new: usize, ahead: bool) -> (Rounds, Rounds) {
    let nouns = articles::to_ask(ctx, n, ahead);
    let half = n / 2 + usize::from(n % 2 == 1 && random().is_multiple_of(2));
    let phrases = phrases::to_ask(ctx, n - half.min(nouns.len()), most_new, ahead);
    let nouns = nouns.into_iter().take(n - phrases.new.len() - phrases.known.len());

    let mut met = Rounds::new();
    for phrase in phrases.new {
        met.extend(phrases::meet(ctx, first_id + met.len() as i64, phrase, false));
    }
    let first_id = first_id + met.len() as i64;
    let mut asked = Rounds::new();
    for noun in nouns {
        asked.push(articles::round(ctx, first_id + asked.len() as i64, &noun));
    }
    for phrase in phrases.known {
        asked.push(phrases::ask(ctx, first_id + asked.len() as i64, phrase));
    }
    (met, asked)
}

/// How many genders and set phrases are due again.
pub fn articles_phrases_due(user: &Connection, content: &ContentDb) -> usize {
    articles::due(user, content) + phrases::due(user, content, false)
}

fn gen_articles_phrases(ctx: &mut GenCtx, n: usize) -> Rounds {
    let (mut rounds, asked) = articles_and_phrases(ctx, 0, n, n / 4, true);
    rounds.extend(shuffle(asked));
    rounds
}

/// Sentences to say aloud, for a player who has asked for just that. Up to
/// half are what they typed in themselves. Then the words they know best come
/// first, and the ordinary rules bend for whoever knows few yet: any sentence
/// they can read will do then.
fn gen_speaking(ctx: &mut GenCtx, n: usize) -> Rounds {
    let mut words = shuffle(deck::learning_card_ids(ctx.user, ctx.content.word_ids(), usize::MAX));
    words.sort_by_key(|word| Reverse(ctx.ladder.of(*word)));
    let mut rounds = Rounds::new();
    for own in own::to_say(ctx).into_iter().take(n / 2) {
        rounds.push(own::say(ctx, rounds.len() as i64, &own));
    }
    for recognised in [true, false] {
        for word in &words {
            if rounds.len() == n {
                return rounds;
            }
            // each word once, as long as there are others
            let said = rounds.iter().any(|(round, _)| matches!(round, Round::Speak { word_id, .. } if word_id == word));
            if let Some(w) = ctx.content.word(*word).filter(|_| !said) {
                rounds.extend(speak_round(ctx, rounds.len() as i64, &w, recognised));
            }
        }
    }
    rounds
}

/// The games of a session as they are dealt out: each word gets one that it
/// is ready for (see `ladder`), and the kind that has come up least so far.
/// The better a word has stuck, the less often its answer is one to pick.
struct Mix {
    dealt: HashMap<Game, usize>,
    /// A dictation is the hardest round there is, and one or two a session
    /// are plenty.
    dictations_left: usize,
    /// So are one or two sentences to say.
    to_say_left: usize,
}

impl Mix {
    /// The games for a word on this rung, the one to try first first.
    fn order(&self, rung: Rung) -> Vec<Game> {
        let share = |game: &Game| self.dealt.get(game).copied().unwrap_or(0) as f64 / game.weight();
        let mut games = shuffle(rung.games().to_vec());
        games.retain(|game| match game {
            Game::Dictation => self.dictations_left > 0,
            Game::Speak => self.to_say_left > 0,
            _ => true,
        });
        let picked = random() % 100 < rung.picked();
        games.sort_by(|a, b| (a.is_picked() != picked).cmp(&(b.is_picked() != picked)).then(share(a).total_cmp(&share(b))));
        games
    }

    fn deal(&mut self, ctx: &mut GenCtx, id: i64, w: &WordCard) -> Option<(Round, &'static str)> {
        let order = self.order(ctx.ladder.of(w.word_id));
        let (game, round) = order.into_iter().find_map(|game| Some((game, game_round(ctx, game, id, w)?)))?;
        *self.dealt.entry(game).or_default() += 1;
        self.dictations_left -= usize::from(game == Game::Dictation);
        self.to_say_left -= usize::from(game == Game::Speak);
        Some(round)
    }
}

/// Up to `n` match rounds with these words.
fn match_rounds(ctx: &GenCtx, first_id: i64, words: &[WordCard], n: usize) -> Rounds {
    let pair = |w: &WordCard| MatchPair { word_id: w.word_id, es: w.lemma.clone(), en: gloss_in(w, &ctx.definition_lang) };
    let chunks = match_chunks(words, &ctx.definition_lang, n).into_iter();
    chunks.zip(first_id..).map(|(chunk, id)| (Round::Match { id, pairs: chunk.iter().map(pair).collect() }, "match")).collect()
}

/// How many words more than it takes the match rounds are made from: some don't
/// go together, as "ahí" and "allí".
const SPARE: usize = 2;

/// How many times a word is asked about on one day, unless it is due again
/// because it was missed. Whoever has few words yet and plays for half an hour
/// would go through the same ones over and over.
const ENOUGH_FOR_A_DAY: usize = 3;

fn words_matched(round: &Round) -> Vec<i64> {
    match round {
        Round::Match { pairs, .. } => pairs.iter().map(|pair| pair.word_id).collect(),
        _ => Vec::new(),
    }
}

fn gen_mixed(ctx: &mut GenCtx, kind: SessionKind, can_speak: bool) -> Rounds {
    let (_, n_review, n_new, n_games) = shape(kind);

    // New word blocks: intro + a first quiz, which is to recognise it. The
    // card is created when the intro is answered, so an abandoned session
    // leaves no half-seen words behind.
    let mut head: Rounds = Vec::new();
    // A few questions on genders and set phrases, out of the games' share.
    // Chosen before there are new words: a phrase made of those can wait.
    let extras = most_extras(n_games);
    let (met, asked) = articles_and_phrases(ctx, 0, extras, extras.div_ceil(3), false);
    let extras = met.len() / 2 + asked.len();
    let first_id = (met.len() + asked.len()) as i64;
    let mut new_words: Vec<WordCard> = Vec::new();
    let planned = planned_new_words(kind, &Load::read(ctx.user, ctx.live(), &ctx.mine));
    // each has a card and a question
    let not_new = 2 * n_new.saturating_sub(planned);
    // What the player typed in comes first. The commonest words keep a place
    // in three: without them no sentence can be read.
    let theirs: Vec<_> = ctx.mine.waiting.iter().take(planned - planned / 3).cloned().collect();
    for own in &theirs {
        let id = first_id + head.len() as i64;
        head.extend(own::meet(ctx, id, own));
        new_words.extend(own.word_id.and_then(|word| ctx.content.word(word)));
    }
    let planned = planned - theirs.len();
    let (topics, share) = topics::on(ctx.user, ctx.content);
    let mut next_words = NextWords::new(ctx.content, &ctx.reader, planned).with_topics(&ctx.reader, shuffle(topics), share);
    for _ in 0..planned {
        let Some(Next { word: w, topic }) = next_words.next(&ctx.reader) else { break };
        // from here on it is a word they have met: its own sentence may have
        // it, and so may those of the words that come after
        ctx.reader.meet(w.word_id);
        let (example_es, example_en) = ctx.example_for_card(w.word_id);
        let id = first_id + head.len() as i64;
        let audio_base64 = ctx.audio(&w.lemma);
        head.push((Round::NewWord { id, word: w.clone(), own: false, topic, adult_note: None, example_es, example_en, audio_base64 }, "new_word"));
        head.push(choice_round(ctx, id + 1, &w, Shown::Meaning));
        new_words.push(w);
    }

    let first_id = first_id + head.len() as i64;
    head.extend(met);
    let hardest = most_practice(n_games);
    let mut tail = conjugation::practice(ctx, first_id, hardest);
    let next_id = first_id + tail.len() as i64;
    tail.extend(grammar::practice(ctx, next_id, hardest));
    // now and then the sentence to say is one of theirs
    let own_to_say = own::to_say(ctx).into_iter().next().filter(|_| can_speak && random().is_multiple_of(2));
    if let Some(own) = &own_to_say {
        tail.push(own::say(ctx, first_id + tail.len() as i64, own));
    }
    let to_say_left = if can_speak { hardest - usize::from(own_to_say.is_some()) } else { 0 };

    // The rest is for the words that the player has met, each asked about once,
    // in one way or another: first those that are due, then the others, the
    // one nearest to being forgotten first. So whoever plays on gets words
    // that they haven't seen for a while. No word comes up that was never
    // shown: a quiz on that is a guess, and its answer would be graded as if
    // it weren't. A deck too small to fill the games makes a shorter session.
    let games = n_games.saturating_sub(extras + tail.len());
    let matches = (n_games / 6).min(2);
    let due = ctx.due_words(n_review + not_new + games);

    // Of those that are due up to half are on a card to turn over, which they
    // share with the player's own texts. The others are in a game, and there
    // are more of those for them when there are fewer new words.
    let on_cards = due.len().div_ceil(2).min(n_review);
    let texts = ctx.mine.due().len().min(texts_among(n_review, on_cards));
    let cards = pick(&due, on_cards.min(n_review - texts));
    let in_games = (due.len() - cards.len()).clamp(games, games + not_new + n_review - cards.len() - texts);
    let asked_today = deck::asked_today(ctx.user);
    let mut words = ctx.deck_words(usize::MAX);
    words.retain(|word| !cards.contains(word) && (due.contains(word) || asked_today.get(word).is_none_or(|times| *times < ENOUGH_FOR_A_DAY)));
    words.truncate(in_games + 4 * matches);
    let mut words: Vec<WordCard> = words.into_iter().filter_map(|id| ctx.content.word(id)).collect();

    // One or two match rounds, for words that haven't stuck: they are multiple
    // choice too. The new ones come up once more in them, or else in a game,
    // if there is room.
    let mut to_match = new_words.clone();
    to_match.extend(words.iter().filter(|w| ctx.ladder.of(w.word_id) < Rung::Make).take((4 * matches + SPARE).saturating_sub(new_words.len())).cloned());
    let matched = match_rounds(ctx, first_id + tail.len() as i64, &to_match, matches);
    let in_a_match: HashSet<i64> = matched.iter().flat_map(|(round, _)| words_matched(round)).collect();
    tail.extend(matched);
    words.extend(new_words);
    words.retain(|w| !in_a_match.contains(&w.word_id));

    let mut mix = Mix { dealt: HashMap::new(), dictations_left: hardest, to_say_left };
    for w in words.iter().take(in_games) {
        let id = first_id + tail.len() as i64;
        tail.extend(mix.deal(ctx, id, w));
    }
    tail.extend(ctx.reviews(first_id + tail.len() as i64, &cards, cards.len() + texts));
    tail.extend(asked);

    // the new words first, in their order; the rest in any
    head.extend(shuffle(tail));
    head
}
