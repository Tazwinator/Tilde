//! Session generation, scoring and gamification.

mod options;
mod placement;
mod rounds;
mod score;
#[cfg(test)]
mod tests;

pub use placement::{cefr_estimate, placement_items, placement_result};
pub use score::{answered_sql, award_badge, correct_answer_of, find_badge, is_answered, level_info, level_up, score_round, session_summary, ScoreOutcome};

use crate::content::{ContentDb, Example};
use crate::deck;
use crate::tts::Tts;
use options::{gloss_in, gloss_of, options_for, Shown};
use rounds::{build_tiles, choice_round, cloze_round, conjugation_round, dictation_round, listen_round, match_chunks};
use rusqlite::Connection;
use std::collections::HashSet;
use tilde_core::types::{MatchPair, Round, SessionKind, WordCard};

pub fn to_hit(w: &WordCard, known: bool, in_deck: bool) -> tilde_core::types::WordHit {
    tilde_core::types::WordHit {
        word_id: w.word_id,
        lemma: w.lemma.clone(),
        pos: w.pos.clone(),
        rank: w.rank,
        gloss_en: w.gloss_en.clone(),
        gloss_es: w.gloss_es.clone(),
        level: w.level.clone(),
        article: w.article.clone(),
        gender: w.gender.clone(),
        ipa: w.ipa.clone(),
        known,
        in_deck,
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
            Round::NewWord { .. } => Grades::Nothing,
            Round::Match { .. } => Grades::Pairs,
            Round::Choice { word_id, .. }
            | Round::Listen { word_id, .. }
            | Round::ListenType { word_id, .. }
            | Round::Build { word_id, .. }
            | Round::Cloze { word_id, .. }
            | Round::Conjugation { word_id, .. }
            | Round::ReviewCard { word_id, .. } => Grades::One(deck::Subject::Word(*word_id)),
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
    /// When the session started or a round of it was last answered.
    pub last_active: f64,
    /// Answers given and how many were right. An intro card is shown, not
    /// answered, and counts in neither.
    pub correct: i64,
    pub total_graded: i64,
    /// This session's row in `events`, created on the first answer.
    pub event_id: Option<i64>,
    /// Round indices already graded; a repeat submit is ignored.
    pub answered: HashSet<usize>,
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
}

pub fn round_count(kind: SessionKind) -> usize {
    match kind {
        SessionKind::Quick => 10,
        SessionKind::Standard => 18,
        SessionKind::Deep => 34,
        SessionKind::Sidecar => 12,
        SessionKind::ReviewOnly => 20,
    }
}

/// How many new words a session of this kind introduces (with an intro card)
/// when the player has enough words in the deck to fill its games.
fn new_word_count(kind: SessionKind) -> usize {
    match kind {
        SessionKind::ReviewOnly | SessionKind::Sidecar => 0,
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

/// How many new words a session of this kind introduces for a player with
/// `learning` words in the deck. Games only ever quiz words the player has
/// met, so while the deck can't fill them the session introduces more words
/// instead, at most twice the usual number, and is otherwise a little
/// shorter. Home shows this number, so it and `gen_mixed` must both get it
/// from here.
pub fn planned_new_words(kind: SessionKind, learning: usize) -> usize {
    let (_, _, n_new, n_games) = shape(kind);
    n_new + n_new.min(n_games.saturating_sub(n_new + learning))
}

fn shuffle<T>(mut v: Vec<T>) -> Vec<T> {
    // deterministic-ish light shuffle (xorshift seeded by time)
    let mut seed = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.subsec_nanos() as u64 ^ d.as_secs())
        .unwrap_or(42);
    let mut rnd = move || {
        seed ^= seed << 13;
        seed ^= seed >> 7;
        seed ^= seed << 17;
        seed
    };
    for i in (1..v.len()).rev() {
        let j = (rnd() % (i as u64 + 1)) as usize;
        v.swap(i, j);
    }
    v
}

fn pick<T>(v: &[T], n: usize) -> Vec<T>
where
    T: Clone,
{
    shuffle(v.to_vec()).into_iter().take(n).collect()
}


struct GenCtx<'a> {
    content: &'a ContentDb,
    user: &'a Connection,
    tts: &'a Tts,
    definition_lang: String,
    used_sentences: &'a mut HashSet<i64>,
    /// Words this session meets for the first time (it has their intro card).
    introduced: &'a mut HashSet<i64>,
    to_speak: std::cell::RefCell<Vec<String>>,
}

impl<'a> GenCtx<'a> {
    /// Audio that's already cached. Anything else is queued for synthesis in
    /// the background rather than made here: with Piper that's a process
    /// start per round, seconds per session, and the player would wait.
    fn audio(&self, text: &str) -> Option<String> {
        let cached = self.tts.cached(text);
        if cached.is_none() && self.tts.available() {
            self.to_speak.borrow_mut().push(text.to_string());
        }
        cached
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

pub fn generate(
    kind: SessionKind,
    content: &ContentDb,
    user: &Connection,
    tts: &Tts,
    definition_lang: &str,
) -> Generated {
    let n = round_count(kind);
    let mut used_sentences = HashSet::new();
    let mut introduced = HashSet::new();
    let mut ctx = GenCtx {
        content,
        user,
        tts,
        definition_lang: definition_lang.to_string(),
        used_sentences: &mut used_sentences,
        introduced: &mut introduced,
        to_speak: Default::default(),
    };

    let (rounds, round_types) = match kind {
        SessionKind::Sidecar => gen_sidecar(&mut ctx, n),
        SessionKind::ReviewOnly => gen_reviews(&mut ctx, n),
        _ => gen_mixed(&mut ctx, kind),
    };
    // Generation order isn't play order (gen_mixed shuffles), so queue the
    // texts in the order the rounds will be played, each once.
    let queued: HashSet<String> = ctx.to_speak.take().into_iter().collect();
    let mut seen = HashSet::new();
    let to_speak = rounds
        .iter()
        .flat_map(spoken_texts)
        .filter(|t| queued.contains(t) && seen.insert(t.clone()))
        .collect();
    let grades = rounds.iter().map(Grades::of).collect();
    Generated { rounds, round_types, grades, to_speak }
}

/// What the player will hear in a round (what `audio()` was asked for).
fn spoken_texts(round: &Round) -> Vec<String> {
    match round {
        Round::NewWord { word, .. } => vec![word.lemma.clone()],
        Round::Choice { prompt, prompt_lang, options, answer_index, .. } => {
            if prompt_lang == "es" {
                vec![prompt.clone()]
            } else {
                options.get(*answer_index as usize).cloned().into_iter().collect()
            }
        }
        Round::Listen { es, .. } => vec![es.clone()],
        Round::ListenType { sentence_es, .. } => vec![sentence_es.clone()],
        Round::ReviewCard { es, .. } => vec![es.clone()],
        _ => vec![],
    }
}

fn gen_reviews(ctx: &mut GenCtx, n: usize) -> (Vec<Round>, Vec<&'static str>) {
    let due = deck::due_card_ids(ctx.user, ctx.content.word_ids(), n);
    let mut rounds = Vec::new();
    let mut types = Vec::new();
    for (i, wid) in due.into_iter().enumerate() {
        if let Some(w) = ctx.content.word(wid) {
            let sentences = ctx.content.sentences_for_word(wid, 1);
            rounds.push(Round::ReviewCard {
                id: i as i64,
                word_id: wid,
                es: w.lemma.clone(),
                en: gloss_of(&w, &ctx.definition_lang),
                article: w.article.clone(),
                gender: w.gender.clone(),
                example_es: sentences.first().map(|s| s.es.clone()),
                example_en: sentences.first().and_then(|s| s.en.clone()),
                audio_base64: ctx.audio(&w.lemma),
            });
            types.push("review_card");
        }
    }
    (rounds, types)
}

fn gen_sidecar(ctx: &mut GenCtx, n: usize) -> (Vec<Round>, Vec<&'static str>) {
    // Only words the player has met. There are no intro cards here, with a
    // film on, and a quiz on a word never shown is a guess. With no cards
    // yet there are no rounds, and the page says to play a session first.
    let live = ctx.content.word_ids();
    let due = deck::due_card_ids(ctx.user, live, n);
    let learning = deck::learning_card_ids(ctx.user, live, n * 2);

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
    let words = pick(&words, n);

    let mut rounds = Vec::new();
    let mut types = Vec::new();
    for (i, w) in words.iter().enumerate() {
        let id = i as i64;
        if i % 3 == 1 {
            if let Some((round, ty)) = dictation_round(ctx, id, w) {
                rounds.push(round);
                types.push(ty);
                continue;
            }
        }
        // a round that shows no word needs a voice to say it
        if i % 3 == 2 && ctx.tts.available() {
            let (options, answer_index) = options_for(ctx.content, w, Shown::HeardMeaning, &ctx.definition_lang);
            rounds.push(Round::Listen {
                id,
                word_id: w.word_id,
                es: w.lemma.clone(),
                audio_base64: ctx.audio(&w.lemma),
                options,
                answer_index,
            });
            types.push("listen");
        } else {
            let (options, answer_index) = options_for(ctx.content, w, Shown::Meaning, &ctx.definition_lang);
            rounds.push(Round::Choice {
                id,
                word_id: w.word_id,
                prompt: w.lemma.clone(),
                prompt_lang: "es".into(),
                options,
                answer_index,
                audio_base64: ctx.audio(&w.lemma),
            });
            types.push("choice");
        }
    }
    (rounds, types)
}

fn gen_mixed(ctx: &mut GenCtx, kind: SessionKind) -> (Vec<Round>, Vec<&'static str>) {
    let (n, n_review, _, n_games) = shape(kind);
    let live = ctx.content.word_ids();

    // gather pools
    let due = deck::due_card_ids(ctx.user, live, n_review);
    // words to play games with: the ones in the deck
    let learn_words: Vec<WordCard> = deck::learning_card_ids(ctx.user, live, n * 2)
        .iter()
        .filter_map(|id| ctx.content.word(*id))
        .collect();
    let carded = deck::card_ids(ctx.user);
    let new_words = ctx
        .content
        .new_candidates(planned_new_words(kind, learn_words.len()), &carded);

    let mut rounds: Vec<Round> = Vec::new();
    let mut types: Vec<&'static str> = Vec::new();
    let mut rid: i64 = 0;

    // intro cards for new words
    let mut intro_ids: HashSet<i64> = HashSet::new();
    let mut game_words: Vec<WordCard> = Vec::new();

    // new word blocks: intro + a first quiz. The card is created when the
    // intro is answered, so an abandoned session leaves no half-seen words
    // behind.
    for w in &new_words {
        if intro_ids.insert(w.word_id) {
            let sentences = ctx.content.sentences_for_word(w.word_id, 1);
            rounds.push(Round::NewWord {
                id: rid,
                word: w.clone(),
                example_es: sentences.first().map(|s| s.es.clone()),
                example_en: sentences.first().and_then(|s| s.en.clone()),
                audio_base64: ctx.audio(&w.lemma),
            });
            types.push("new_word");
            rid += 1;
            ctx.introduced.insert(w.word_id);

            // first quiz right after intro: es -> en choice
            let (round, ty) = choice_round(ctx, rid, w);
            rounds.push(round);
            types.push(ty);
            rid += 1;
            game_words.push(w.clone());
        }
    }

    // Games are played with the words just introduced and the ones in the
    // deck, and no others: a quiz on a word the player was never shown is a
    // guess, and its answer would be graded as if it weren't. A deck too
    // small to fill the games makes a shorter session.
    let game_pool: Vec<WordCard> = {
        let mut all = game_words.clone();
        all.extend(learn_words);
        all
    };

    // conjugation rounds for verbs
    let verbs = ctx.content.verbs(60);
    let mut conj_used = 0usize;
    let max_conj = (n_games / 6).max(1);
    let mut dictations = 0usize;
    let max_dictations = (n_games / 6).max(1);

    for w in pick(&game_pool, n_games) {
        let sentences = ctx.content.sentences_for_word(w.word_id, 4);
        let usable: Vec<&Example> = sentences.iter().filter(|s| !ctx.used_sentences.contains(&s.id)).collect();

        let kind_chosen = (rid as usize) % 4;
        if conj_used < max_conj
            && ctx.content.is_verb(w.word_id)
            && verbs.iter().any(|v| v.word_id == w.word_id)
            && kind_chosen == 3
        {
            if let Some((round, ty)) = conjugation_round(ctx, rid, &w) {
                rounds.push(round);
                types.push(ty);
                rid += 1;
                conj_used += 1;
                continue;
            }
        }
        match kind_chosen {
            0 => {
                let (round, ty) = choice_round(ctx, rid, &w);
                rounds.push(round);
                types.push(ty);
            }
            1 => {
                // A whole sentence by ear is too much for a word first seen
                // minutes ago, and one or two a session are plenty.
                let dictation = if dictations < max_dictations && !ctx.introduced.contains(&w.word_id) {
                    dictation_round(ctx, rid, &w)
                } else {
                    None
                };
                dictations += usize::from(dictation.is_some());
                let (round, ty) = dictation.unwrap_or_else(|| listen_round(ctx, rid, &w));
                rounds.push(round);
                types.push(ty);
            }
            2 => {
                let build = usable.iter().find_map(|s| build_tiles(&s.es).map(|tiles| (s, tiles)));
                if let Some((s, tiles)) = build {
                    ctx.used_sentences.insert(s.id);
                    rounds.push(Round::Build {
                        id: rid,
                        word_id: w.word_id,
                        sentence_es: s.es.clone(),
                        sentence_en: s.en.clone().unwrap_or_default(),
                        tiles,
                        answer: s.es.clone(),
                    });
                    types.push("build");
                } else {
                    let (round, ty) = choice_round(ctx, rid, &w);
                    rounds.push(round);
                    types.push(ty);
                }
            }
            _ => {
                let cloze = usable.iter().find_map(|s| cloze_round(ctx, rid, &w, s).map(|r| (s.id, r)));
                let (round, ty) = match cloze {
                    Some((sid, round)) => {
                        ctx.used_sentences.insert(sid);
                        round
                    }
                    None => listen_round(ctx, rid, &w),
                };
                rounds.push(round);
                types.push(ty);
            }
        }
        rid += 1;
    }

    // match rounds (one or two)
    for chunk in match_chunks(&game_pool, &ctx.definition_lang, (n_games / 6).min(2)) {
        rounds.push(Round::Match {
            id: rid,
            pairs: chunk
                .iter()
                .map(|w| MatchPair {
                    word_id: w.word_id,
                    es: w.lemma.clone(),
                    en: gloss_in(w, &ctx.definition_lang),
                })
                .collect(),
        });
        types.push("match");
        rid += 1;
    }

    // review cards
    for (i, wid) in due.into_iter().take(n_review).enumerate() {
        if let Some(w) = ctx.content.word(wid) {
            let sentences = ctx.content.sentences_for_word(wid, 1);
            rounds.push(Round::ReviewCard {
                id: rid + i as i64,
                word_id: wid,
                es: w.lemma.clone(),
                en: gloss_of(&w, &ctx.definition_lang),
                article: w.article.clone(),
                gender: w.gender.clone(),
                example_es: sentences.first().map(|s| s.es.clone()),
                example_en: sentences.first().and_then(|s| s.en.clone()),
                audio_base64: ctx.audio(&w.lemma),
            });
            types.push("review_card");
        }
    }

    // interleave: shuffle the games but keep intro blocks near start
    let intro_len = intro_ids.len() * 2;
    let (head, tail) = rounds.split_at(intro_len.min(rounds.len()));
    let head = head.to_vec();
    let tail = tail.to_vec();
    // head keeps intro+first-quiz order; tail shuffled
    let tail_types = types.split_at(intro_len.min(types.len())).1.to_vec();
    let pairs: Vec<(Round, &'static str)> =
        shuffle(tail.into_iter().zip(tail_types).collect());
    let mut out_rounds = head.to_vec();
    let mut out_types = types[..intro_len.min(types.len())].to_vec();
    for (r, t) in pairs {
        out_rounds.push(r);
        out_types.push(t);
    }
    (out_rounds, out_types)
}
