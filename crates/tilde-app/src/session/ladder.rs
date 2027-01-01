//! How far the player is with each word, and what it may be asked in: first
//! they recognise it, then they hear it and miss it in a sentence, and only
//! once it has stuck do they write with it. From there on multiple choice
//! fades: it is a kind way to meet a word, and little proof that it is known.

use crate::day;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};

/// How well a word has stuck, in days until FSRS expects one time in ten that
/// it is forgotten, for the player to write with it.
pub(super) const STUCK: f64 = 4.0;

/// Below this a word was missed the last time and hasn't recovered: a first
/// right answer gives it more than two days.
pub(super) const SLIPPED: f64 = 1.0;

/// A word that has stuck this long is one the player knows, whether they
/// learned it here or said that they already did: they can say it aloud.
pub(super) const KNOWN_ALREADY: f64 = 10.0;

/// The rungs, lowest first. Each word climbs by itself, and goes back down
/// when it is missed.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
pub enum Rung {
    /// New, or forgotten: recognise it.
    Meet,
    /// Recognised on an earlier day: hear it, find it for its meaning, fill
    /// it in.
    Hear,
    /// It has stuck for some days: write it, build sentences, write them down,
    /// use its forms.
    Make,
    /// They know it: say it in a sentence of their own voice.
    Say,
}

/// A kind of round that asks about one word. (Cards and match rounds are
/// for every word; the forms of verbs have rounds of their own.) The easiest
/// first.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash)]
pub enum Game {
    /// Read the word, pick its meaning.
    Read,
    /// Read the meaning, pick the word.
    Recall,
    Listen,
    Cloze,
    Build,
    /// Read the meaning, write the word.
    Write,
    Dictation,
    /// Read a sentence aloud, and compare.
    Speak,
}

impl Rung {
    pub fn games(self) -> &'static [Game] {
        match self {
            Rung::Meet => &[Game::Read],
            Rung::Hear => &[Game::Recall, Game::Listen, Game::Cloze],
            Rung::Make => &[Game::Recall, Game::Listen, Game::Cloze, Game::Build, Game::Write, Game::Dictation],
            Rung::Say => &[Game::Recall, Game::Listen, Game::Cloze, Game::Build, Game::Write, Game::Dictation, Game::Speak],
        }
    }

    /// How many in a hundred of its games let the player pick the answer.
    pub fn picked(self) -> u64 {
        match self {
            Rung::Meet | Rung::Hear => 100,
            Rung::Make => 40,
            Rung::Say => 15,
        }
    }

    /// Those of them that have a right answer. To say a sentence aloud asks
    /// nothing about the word, and takes a microphone.
    pub fn questions(self) -> Vec<Game> {
        self.games().iter().copied().filter(|game| *game != Game::Speak).collect()
    }
}

impl Game {
    /// Whether the answer is there to be picked, among others.
    pub fn is_picked(self) -> bool {
        matches!(self, Game::Read | Game::Recall | Game::Listen | Game::Cloze)
    }

    /// How often it comes up next to the others. The rounds that few words
    /// are ready for come up more, for those that are.
    pub fn weight(self) -> f64 {
        match self {
            Game::Write => 3.0,
            Game::Build | Game::Dictation | Game::Speak => 2.0,
            _ => 1.0,
        }
    }
}

/// The rung of every word the player has a card for, as a session starts.
#[derive(Debug, Default)]
pub struct Ladder(HashMap<i64, Rung>);

impl Ladder {
    pub fn read(user: &Connection) -> Ladder {
        // IN (SELECT ...) is looked up through a one-off index: `reviews` has
        // none on word_id.
        let rungs = user
            .prepare(&format!(
                "SELECT word_id, stability, word_id IN (SELECT word_id FROM reviews WHERE grade > 1 AND ts < {})
                 FROM cards WHERE state > 0",
                day::today(),
            ))
            .and_then(|mut stmt| {
                let rows = stmt.query_map([], |r| Ok((r.get(0)?, rung(r.get(1)?, r.get(2)?))))?;
                rows.collect()
            })
            .unwrap_or_default();
        Ladder(rungs)
    }

    /// A word without a card is a new one.
    pub fn of(&self, word_id: i64) -> Rung {
        self.0.get(&word_id).copied().unwrap_or(Rung::Meet)
    }

    /// The words that are on this rung or a higher one.
    pub fn from(&self, rung: Rung) -> HashSet<i64> {
        self.0.iter().filter(|(_, on)| **on >= rung).map(|(word, _)| *word).collect()
    }
}

/// `before_today`: the word was answered right on an earlier day.
fn rung(stability: f64, before_today: bool) -> Rung {
    if stability >= KNOWN_ALREADY {
        Rung::Say
    } else if before_today && stability >= STUCK {
        Rung::Make
    } else if before_today && stability >= SLIPPED {
        Rung::Hear
    } else {
        Rung::Meet
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;
    use crate::deck::{self, Subject};

    #[test]
    fn a_word_climbs_a_day_at_a_time_and_slips_back() {
        let user = db::in_memory();
        let later = |days: f64| {
            user.execute("UPDATE cards SET last_review_ts = last_review_ts - ?1 * 86400", [days]).unwrap();
            user.execute("UPDATE reviews SET ts = ts - ?1 * 86400", [days]).unwrap();
        };
        let answer = |quality| deck::grade(&user, Subject::Word(1), quality, None).unwrap();
        let now = || Ladder::read(&user).of(1);

        assert_eq!(now(), Rung::Meet);
        deck::introduce(&user, 1).unwrap();
        assert_eq!(now(), Rung::Meet);
        // however often it is right today, it is still today
        for _ in 0..4 {
            answer(3);
            assert_eq!(now(), Rung::Meet);
        }
        later(1.0);
        assert_eq!(now(), Rung::Hear);
        answer(3);
        assert_eq!(now(), Rung::Make);
        later(5.0);
        answer(3);
        assert_eq!(now(), Rung::Say);
        assert_eq!(Ladder::read(&user).from(Rung::Say), HashSet::from([1]));
        later(3.0);
        answer(1);
        assert!(now() < Rung::Make);
        // and what is missed from the start stays where it is
        deck::introduce(&user, 2).unwrap();
        deck::grade(&user, Subject::Word(2), 1, None).unwrap();
        later(1.0);
        assert_eq!(Ladder::read(&user).of(2), Rung::Meet);
        // a word the player says they know needs no climbing
        deck::mark_known(&user, 3).unwrap();
        assert_eq!(Ladder::read(&user).of(3), Rung::Say);
        assert_eq!(Ladder::read(&user).from(Rung::Meet).len(), 3);
    }

    #[test]
    fn each_rung_has_what_the_one_below_it_has_and_more() {
        assert!(Rung::Meet < Rung::Hear && Rung::Hear < Rung::Make && Rung::Make < Rung::Say);
        for (lower, higher) in [(Rung::Hear, Rung::Make), (Rung::Make, Rung::Say)] {
            assert!(lower.games().iter().all(|game| higher.games().contains(game)));
        }
        let writing = [Game::Build, Game::Write, Game::Dictation];
        assert!(!Rung::Hear.games().iter().any(|game| writing.contains(game)));
        assert!(!Rung::Make.games().contains(&Game::Speak));
        // a rung that lets nothing be picked would need a game for the rest
        for rung in [Rung::Meet, Rung::Hear, Rung::Make, Rung::Say] {
            assert_eq!(rung.picked() < 100, rung.games().contains(&Game::Write), "{rung:?}");
        }
        assert!(Rung::Hear.picked() > Rung::Make.picked() && Rung::Make.picked() > Rung::Say.picked());
    }
}
