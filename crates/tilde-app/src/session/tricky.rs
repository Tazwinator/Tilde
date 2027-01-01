//! The words that give the player the most trouble: each is shown again, next
//! to the word it is mistaken for if there is one, and then asked about in
//! two different ways.

use super::ladder::{Game, Rung};
use super::rounds::game_round;
use super::{shuffle, GenCtx, Rounds};
use crate::content::{as_asked, gloss_parts, without_article, ContentDb, FORM_OF};
use crate::{day, deck};
use rusqlite::Connection;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use tilde_core::types::{MixedUp, Round, WordCard};

/// How many words a session goes over.
const MOST: usize = 10;

/// How far back a miss counts, in days.
const DAYS: f64 = 60.0;

/// A word missed this often is a tricky one, and two words taken for each
/// other this often are mixed up. Once can happen to anybody.
const OFTEN: usize = 2;

/// Cards shown one after the other, before the first questions about them.
const CARDS_IN_A_ROW: usize = 4;

/// The words to go over, the one missed most first: those missed twice or more
/// in two months that the player doesn't know yet. One that has gone well
/// today makes room for the others. A miss that was taken back is no longer
/// in `reviews`, so it doesn't count.
pub fn words(user: &Connection, live: &HashSet<i64>) -> Vec<i64> {
    #[derive(Default)]
    struct Answers {
        misses: usize,
        /// Where the last miss is among all the answers.
        last_miss: usize,
        right_today: bool,
    }
    let answers: Vec<(i64, i32, bool)> = user
        .prepare(&format!(
            "SELECT word_id, grade, ts >= {} FROM reviews
             WHERE ts >= ?1 AND word_id IN (SELECT word_id FROM cards WHERE NOT {})
             ORDER BY ts, rowid",
            day::today(),
            deck::KNOWN,
        ))
        .and_then(|mut stmt| stmt.query_map([since()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect())
        .unwrap_or_default();
    let mut words: HashMap<i64, Answers> = HashMap::new();
    for (at, (word, grade, today)) in answers.into_iter().enumerate() {
        let so_far = words.entry(word).or_default();
        so_far.right_today = today && grade > 1;
        if grade == 1 {
            so_far.misses += 1;
            so_far.last_miss = at;
        }
    }
    let mut tricky: Vec<_> = words.into_iter().filter(|(word, a)| a.misses >= OFTEN && live.contains(word)).collect();
    tricky.sort_by_key(|(_, a)| (a.right_today, Reverse(a.misses), Reverse(a.last_miss)));
    tricky.into_iter().map(|(word, _)| word).take(MOST).collect()
}

/// The first moment that a miss still counts for.
fn since() -> i64 {
    (deck::now() - DAYS * 86400.0) as i64
}

/// What was answered instead, each time this word was missed.
fn answered_instead(user: &Connection, word: i64) -> Vec<String> {
    user.prepare("SELECT given FROM reviews WHERE word_id = ?1 AND grade = 1 AND ts >= ?2 AND given IS NOT NULL")
        .and_then(|mut stmt| stmt.query_map([word, since()], |r| r.get(0))?.collect())
        .unwrap_or_default()
}

/// The words this one was taken for, and how often. What was answered is a
/// word, one of its forms or its meaning, depending on the round, and other
/// words may have that form or meaning too. Where there were options it was
/// one of them, so it is looked for first among the words that those are made
/// from. What was written can be any word at all: it is looked up as one.
fn taken_for(content: &ContentDb, user: &Connection, word: &WordCard) -> Vec<(WordCard, usize)> {
    let answers = answered_instead(user, word.word_id);
    if answers.is_empty() {
        return Vec::new();
    }
    let reads = |text: &str| text.trim().to_lowercase();
    let offered = content.distractor_candidates(word, 40);
    let mut taken: Vec<(WordCard, usize)> = Vec::new();
    for answer in answers.iter().map(|answer| reads(answer)) {
        let says = |text: Option<&str>| text.is_some_and(|text| reads(text) == answer);
        let other = offered
            .iter()
            .find(|w| says(Some(&w.lemma)) || says(w.gloss_en.as_deref()) || says(w.gloss_es.as_deref()))
            .or_else(|| offered.iter().find(|w| content.forms_of(w.word_id).iter().any(|(form, _)| *form == answer)))
            .cloned()
            .or_else(|| written(content, word, &answer));
        let Some(other) = other else { continue };
        match taken.iter_mut().find(|(w, _)| w.word_id == other.word_id) {
            Some((_, times)) => *times += 1,
            None => taken.push((other, 1)),
        }
    }
    taken
}

/// The word that was written instead of this one: "cosa" for "casa". Not one
/// that means the same, which was no mistake about its meaning, nor one for
/// adults only, which has no place in this session.
fn written(content: &ContentDb, word: &WordCard, answer: &str) -> Option<WordCard> {
    let meanings = gloss_parts(word.gloss_en.as_deref());
    let answer = as_asked(answer);
    let answer = without_article(&answer).unwrap_or(&answer);
    let found = content.search_by_tier(answer, 5).into_iter().filter(|(tier, _)| *tier <= FORM_OF).map(|(_, other)| other);
    // a form of this word is this word, whatever else it may be ("vino")
    let found: Vec<WordCard> = found.collect();
    if found.iter().any(|other| other.word_id == word.word_id) {
        return None;
    }
    found.into_iter().find(|other| {
        let other_meanings = gloss_parts(other.gloss_en.as_deref());
        content.word_ids().contains(&other.word_id) && !other_meanings.is_empty() && other_meanings.is_disjoint(&meanings)
    })
}

/// The word that this one is mixed up with, if there is one: they were taken
/// for each other twice or more, whichever of them was asked.
fn mixed_up_with(ctx: &GenCtx, word: &WordCard) -> Option<WordCard> {
    let taken = taken_for(ctx.content, ctx.user, word).into_iter().map(|(other, times)| {
        let back = taken_for(ctx.content, ctx.user, &other).into_iter().find(|(w, _)| w.word_id == word.word_id);
        (other, times + back.map_or(0, |(_, times)| times))
    });
    taken.filter(|(_, times)| *times >= OFTEN).max_by_key(|(_, times)| *times).map(|(other, _)| other)
}

/// The card of a word, once more.
fn card(ctx: &mut GenCtx, id: i64, word: &WordCard, mixed_up: Option<WordCard>) -> (Round, &'static str) {
    let (example_es, example_en) = ctx.example_for_card(word.word_id);
    let mixed_up = mixed_up.map(|word| {
        // it is on the card, so from here on they have met it
        ctx.reader.meet(word.word_id);
        let (example_es, example_en) = ctx.example_for_card(word.word_id);
        Box::new(MixedUp { word, example_es, example_en })
    });
    let mut synonyms: Vec<String> = Vec::new();
    for other in ctx.content.synonyms(word.word_id).into_iter().flat_map(|group| group.words) {
        if synonyms.len() < 3 && ctx.reader.has_met(other.word_id) && !synonyms.contains(&other.lemma) {
            synonyms.push(other.lemma);
        }
    }
    let audio_base64 = ctx.audio(&word.lemma);
    (Round::TrickyWord { id, word: word.clone(), example_es, example_en, synonyms, mixed_up, audio_base64 }, "tricky_word")
}

/// Two questions about a word, of different kinds, the easier one first. They
/// are those of its rung: where that has some to write as well as some to
/// pick, one of each. A word that has slipped to the lowest, as most of these
/// have, is only read there: its second is one of the next, since it was just
/// shown.
fn questions(ctx: &mut GenCtx, id: i64, word: &WordCard) -> Vec<(Round, &'static str)> {
    let games = match ctx.ladder.of(word.word_id) {
        Rung::Meet => [vec![Game::Read], shuffle(Rung::Hear.questions())].concat(),
        // reading it always makes a question, should the others make none
        rung => {
            let (mut pick, mut write): (Vec<Game>, Vec<Game>) = shuffle(rung.questions()).into_iter().partition(|game| game.is_picked());
            let first = pick.pop().into_iter().chain(write.pop());
            first.chain(pick).chain([Game::Read]).collect()
        }
    };
    let mut asked: Vec<(Game, (Round, &'static str))> = Vec::new();
    for game in games {
        if asked.len() == 2 {
            break;
        }
        asked.extend(game_round(ctx, game, id + asked.len() as i64, word).map(|round| (game, round)));
    }
    asked.sort_by_key(|(game, _)| *game);
    asked.into_iter().map(|(_, round)| round).collect()
}

/// A few cards, a question about each of those words, the next few cards, and
/// at the end all the words once more, as far from the first time as can be.
pub(super) fn rounds(ctx: &mut GenCtx) -> Rounds {
    let words: Vec<WordCard> = words(ctx.user, ctx.content.word_ids()).into_iter().filter_map(|id| ctx.content.word(id)).collect();
    let groups = words.len().div_ceil(CARDS_IN_A_ROW);
    let mut rounds = Rounds::new();
    let mut once_more = Rounds::new();
    let mut shown: HashSet<i64> = HashSet::new();
    for group in 0..groups {
        // about as many in each: a card of its own would be asked for at once
        let words = &words[group * words.len() / groups..(group + 1) * words.len() / groups];
        for word in words {
            if !shown.insert(word.word_id) {
                continue; // next to the word it is mixed up with
            }
            let mixed_up = mixed_up_with(ctx, word);
            shown.extend(mixed_up.as_ref().map(|other| other.word_id));
            rounds.push(card(ctx, (rounds.len() + once_more.len()) as i64, word, mixed_up));
        }
        for word in shuffle(words.to_vec()) {
            let mut asked = questions(ctx, (rounds.len() + once_more.len()) as i64, &word).into_iter();
            rounds.extend(asked.next());
            once_more.extend(asked);
        }
    }
    rounds.extend(once_more);
    rounds
}
