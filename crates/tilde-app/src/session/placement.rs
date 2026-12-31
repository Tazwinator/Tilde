//! The placement quiz: its questions, and which words it takes as known.

use super::options::{options_for, Shown};
use super::shuffle;
use crate::content::ContentDb;
use crate::{day, deck, ear};
use jiff::tz::TimeZone;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use tilde_core::types::{PlacementAnswer, PlacementItem, PlacementQuiz, PlacementResult, WordCard};

/// The quiz asks about this many words, each less common than the one before by
/// the same factor. So it is as fine among the first hundred words, where a
/// beginner stops, as among thousands.
const QUESTIONS: i32 = 18;
const FIRST_RANK: f64 = 60.0;
const LAST_RANK: f64 = 6_000.0;

/// With the third word that the player doesn't know the quiz is over: what is
/// less common still would only be a row of "No lo sé".
const STOP_AFTER_MISSES: usize = 3;

/// The questions, easiest first: each a word by chance out of those that are
/// about as common, so that a second quiz asks other ones. Only nouns, verbs
/// and adjectives, which have a meaning that can be asked for, and none that
/// anybody who speaks English can read.
pub fn placement_quiz(content: &ContentDb) -> PlacementQuiz {
    let factor = (LAST_RANK / FIRST_RANK).powf(1.0 / f64::from(QUESTIONS - 1));
    let item = |question: i32| {
        let rank = FIRST_RANK * factor.powi(question);
        let about_as_common = (rank / factor.sqrt()) as i64..(rank * factor.sqrt()) as i64;
        let word = shuffle(content.words_with_a_meaning(about_as_common)).into_iter().find(|word| !looks_english(word))?;
        // placement is asked in English, whatever the definitions setting
        let (options, answer_index) = options_for(content, &word, Shown::Meaning, "en");
        Some(PlacementItem { word_id: word.word_id, lemma: word.lemma, options, answer_index })
    };
    PlacementQuiz { items: (0..QUESTIONS).filter_map(item).collect(), stop_after_misses: STOP_AFTER_MISSES as i32 }
}

/// Whether the word looks like one of those that explain it in English, as
/// "natural", "ofender" and "teléfono" do: whoever gets it right may not know
/// a word of Spanish. It is better to leave out one too many.
pub(super) fn looks_english(word: &WordCard) -> bool {
    let lemma = as_in_english(&word.lemma);
    let letters = |text: &str| text.chars().count();
    word.gloss_en.as_deref().unwrap_or("").split(|c: char| !c.is_alphabetic()).filter(|english| letters(english) > 2).any(|english| {
        let english = as_in_english(english);
        let same = lemma.chars().zip(english.chars()).take_while(|(a, b)| a == b).count();
        let (shorter, longer) = (letters(&lemma).min(letters(&english)), letters(&lemma).max(letters(&english)));
        same >= 4
            || (same == 3 && shorter == 3)
            || (same > 0 && ear::distance(&lemma, &english, (longer - 1) / 2).is_some())
            || (longer >= 6 && ear::distance(&lemma, &english, 2).is_some())
    })
}

/// The word without what sets its Spanish spelling apart from the English one:
/// accents, double letters, and the letters that stand for the same sound.
fn as_in_english(word: &str) -> String {
    let mut plain = tilde_core::srt::strip_accents(&word.to_lowercase());
    for (english, spanish) in [("ph", "f"), ("th", "t"), ("qu", "c"), ("k", "c"), ("y", "i")] {
        plain = plain.replace(english, spanish);
    }
    let mut letters: Vec<char> = plain.chars().collect();
    letters.dedup();
    letters.into_iter().collect()
}

/// Placement takes no word past this rank as known: beyond it the questions
/// are more than a thousand words apart.
pub(super) const PLACEMENT_MAX_CUT: i64 = 5_000;

/// The rank below which placement takes every word as known, from the
/// answers as (rank of the word, right or wrong), commonest word first.
///
/// With four options a guess is right one time in four. So each miss takes
/// away the hardest right answer that is left, which may have been a guess as
/// well, and the cut is just past the hardest one that then remains: that word
/// is known, with the ones before it. Whoever misses three words needs four
/// right answers for anything to be marked, and somebody who only guesses has
/// nothing marked (a cut of 1). What comes after the last miss that counts
/// isn't looked at.
///
/// It is on the low side. A word wrongly taken as known isn't taught until it
/// comes up to be checked, and one wrongly left costs a tap on its card.
pub(super) fn placement_cut(ranked: &[(i64, bool)]) -> i64 {
    let mut right = Vec::new();
    let mut misses = 0;
    for &(rank, correct) in ranked {
        if correct {
            right.push(rank);
        } else {
            misses += 1;
            if misses == STOP_AFTER_MISSES {
                break;
            }
        }
    }
    right.iter().rev().nth(misses).map_or(1, |rank| (rank + 1).min(PLACEMENT_MAX_CUT))
}

/// How many of the words that placement takes as known are asked about on one
/// day, at most: a fifth of what a normal session has room for.
const CHECKED_A_DAY: usize = 3;

/// And over how many days at least, so that whoever has few of them isn't
/// asked about nothing else.
const CHECKED_OVER: usize = 180;

/// Takes these words as known, the commonest first. They are asked about bit by
/// bit over the months that follow, starting in a week with the rarest, which
/// are the ones that the player is least likely to know after all. If they were
/// all due on one day, that day would bring a wall of them, and they would hide
/// every other word for months.
pub fn take_as_known(user: &Connection, words: &[i64]) -> rusqlite::Result<()> {
    words.iter().rev().zip(check_days(words.len())).try_for_each(|(word, day)| deck::mark_known_until(user, *word, day::in_days(day)))
}

/// In how many days to ask about each of `n` words.
pub(super) fn check_days(n: usize) -> impl Iterator<Item = i64> {
    let over = CHECKED_OVER.max(n.div_ceil(CHECKED_A_DAY));
    (0..n).map(move |i| 7 + (i * over / n) as i64)
}

/// Known words that were never asked about and fall due on one day are spread
/// out if there are this many of them.
const A_WALL: usize = 50;

/// Spreads out what `take_as_known` would have spread. The placement quiz used
/// to give every word that it took as known the same day, half a year away;
/// and whoever marks a lot of words in Explorar in one evening does the same.
/// Words that the player has answered about are left alone. Says how many got
/// another day; done once, there is nothing left to do the next time.
pub fn spread_out(user: &Connection, content: &ContentDb) -> rusqlite::Result<usize> {
    let here = TimeZone::system();
    let mut by_day: HashMap<_, Vec<i64>> = HashMap::new();
    for (word, due_ts) in deck::never_asked(user)? {
        by_day.entry(day::of(due_ts, &here)).or_default().push(word);
    }
    by_day.retain(|_, words| words.len() >= A_WALL);
    let walls: HashSet<i64> = by_day.into_values().flatten().collect();
    let mut words = content.teachable_below(i64::MAX);
    words.retain(|word| walls.contains(word));
    for (word, day) in words.iter().rev().zip(check_days(words.len())) {
        deck::check_known(user, *word, day::in_days(day))?;
    }
    Ok(words.len())
}

/// Works out the placement and saves it: every teachable word more frequent
/// than the cut becomes a known word. Up to a few thousand writes: the caller
/// runs it inside its transaction.
///
/// `before` is what the quiz said the last time, if the player takes it again.
/// A word that was taken as known then and isn't now is new again. That is
/// only for words that they were never asked about: what they have answered in
/// Tilde stays as it is, whatever the quiz says.
pub fn placement_result(
    user: &Connection,
    content: &ContentDb,
    answers: &[PlacementAnswer],
    before: Option<&PlacementResult>,
) -> rusqlite::Result<PlacementResult> {
    // by the word's rank, whatever order the questions came in; an id asked
    // twice counts once, one that isn't a word not at all
    let mut asked = HashSet::new();
    let mut ranked: Vec<(i64, bool)> = answers
        .iter()
        .filter(|a| asked.insert(a.word_id))
        .filter_map(|a| content.word(a.word_id).map(|w| (w.rank, a.correct)))
        .collect();
    ranked.sort_by_key(|(rank, _)| *rank);
    let cut = placement_cut(&ranked);

    let taken: HashSet<i64> = deck::never_asked(user)?.into_iter().map(|(word, _)| word).collect();
    let below = content.teachable_below(cut);
    let mut new_again = before.map_or(Vec::new(), |before| content.teachable_below(before.frontier_rank));
    new_again.retain(|id| taken.contains(id) && !below.contains(id));
    new_again.iter().try_for_each(|id| deck::reset(user, *id))?;

    // A word the player has met already is left alone: its card knows more
    // about it than the quiz does.
    let carded = deck::card_ids(user);
    let (kept, words): (Vec<i64>, Vec<i64>) = below.into_iter().partition(|id| carded.contains(id));
    take_as_known(user, &words)?;
    // for the record; new words don't start from it (see `new_candidates`)
    crate::db::set_setting(user, "frontier_rank", &cut.to_string())?;
    Ok(PlacementResult {
        frontier_rank: cut,
        words_marked_known: (words.len() + kept.iter().filter(|id| taken.contains(id)).count()) as i64,
        words_new_again: new_again.len() as i64,
    })
}
