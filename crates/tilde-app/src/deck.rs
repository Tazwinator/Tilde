//! FSRS spaced-repetition scheduling on top of the user cards table.

use crate::day;
use fsrs::{FSRS, MemoryState, NextStates};
use rusqlite::{Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};

pub const DESIRED_RETENTION: f32 = 0.9;

/// A word the player knows, as a condition on `cards`: in review, and FSRS
/// expects it to be remembered three weeks from now. One answer right is not
/// that. Home, the level estimate, Explore and the stats all mean this.
/// In parentheses, so it reads as one condition wherever it is put.
pub const KNOWN: &str = "(state = 2 AND stability >= 21)";

// Cards are keyed by word id, and a rebuilt dictionary can drop a word. Its
// card stays in the database, untouched, and works again if the word returns;
// meanwhile it must not take a review slot or count as a word the player has.
// So what feeds sessions and numbers takes `live`, the ids the dictionary has
// now (`ContentDb::word_ids`), and filters by it before any limit.

pub fn now() -> f64 {
    let now = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs_f64())
        .unwrap_or(0.0);
    #[cfg(test)]
    let now = now + AHEAD.get();
    now
}

#[cfg(test)]
thread_local! {
    /// How far ahead of the clock on the wall a test has gone, in seconds: a
    /// year goes by in one minute. Of the test's own thread alone.
    pub(crate) static AHEAD: std::cell::Cell<f64> = const { std::cell::Cell::new(0.0) };
}

/// What has review dates of its own: a word, by its id, or something else
/// that is learned apart from words (see the `items` table), by its kind and
/// a key that says the same thing in every build of the dictionary. Both are
/// scheduled the same way.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Subject {
    Word(i64),
    Item { kind: &'static str, key: String },
}

impl From<i64> for Subject {
    fn from(word_id: i64) -> Subject {
        Subject::Word(word_id)
    }
}

/// The FSRS state of a `Subject`, column for column as its row has it.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub stability: f64,
    pub difficulty: f64,
    pub due_ts: f64,
    pub last_review_ts: Option<f64>,
    pub reps: i64,
    pub lapses: i64,
    /// 0 = new, 1 = learning, 2 = review
    pub state: i64,
}

impl Card {
    /// Nothing is remembered yet, and it isn't in the deck.
    const NEW: Card = Card { stability: 0.0, difficulty: 5.0, due_ts: 0.0, last_review_ts: None, reps: 0, lapses: 0, state: 0 };

    pub fn is_due(&self) -> bool {
        self.due_ts <= now()
    }

    /// `KNOWN`, for a card that has been read.
    pub fn is_known(&self) -> bool {
        self.state == 2 && self.stability >= 21.0
    }

    /// What FSRS has to go on. A card that was only introduced has no memory
    /// yet. One marked as known has, though it was never answered: going by
    /// `reps` here would schedule a known word as if it were brand new.
    fn memory_state(&self) -> Option<MemoryState> {
        if self.stability <= 0.0 {
            None
        } else {
            Some(MemoryState {
                stability: self.stability as f32,
                difficulty: self.difficulty as f32,
            })
        }
    }
}

fn next_states(card: &Card) -> NextStates {
    let sched = FSRS::default();
    // 0 is the same day, which FSRS has a formula of its own for
    let days = card.last_review_ts.map_or(0, day::since) as u32;
    sched
        .next_states(card.memory_state(), DESIRED_RETENTION, days)
        .expect("fsrs next_states")
}

/// When a card is due that FSRS wants to see again after this many days. It
/// is due for all of that day, or a player who sits down an hour earlier than
/// last time would find nothing to review. What was forgotten comes back
/// after some hours, on the same day if there is time.
fn due_after(interval: f32) -> f64 {
    if interval < 0.5 {
        now() + f64::from(interval.max(0.007)) * 86400.0 // ~10 min minimum
    } else {
        day::in_days(interval.round().max(1.0) as i64)
    }
}

/// One review as it was saved, and what it takes to take it back.
#[derive(Debug, Clone)]
pub struct Graded {
    pub subject: Subject,
    pub quality: i32,
    /// The card as it was; none if this review made it.
    before: Option<Card>,
    after: Card,
    /// Its row in `reviews`, which holds the reviews of words only.
    review_id: Option<i64>,
}

/// Schedules the card and logs the review, with what was answered if that is
/// known. The writes belong together: callers run this inside their
/// transaction.
pub fn grade(conn: &Connection, subject: Subject, quality: i32, given: Option<&str>) -> rusqlite::Result<Graded> {
    let before = load(conn, &subject)?;
    let card = before.clone().unwrap_or(Card::NEW);
    let ns = next_states(&card);
    let chosen = match quality {
        1 => ns.again,
        2 => ns.hard,
        4 => ns.easy,
        _ => ns.good,
    };
    let now = now();
    let after = Card {
        stability: f64::from(chosen.memory.stability),
        difficulty: f64::from(chosen.memory.difficulty),
        due_ts: due_after(chosen.interval),
        last_review_ts: Some(now),
        reps: card.reps + 1,
        lapses: card.lapses + i64::from(quality == 1),
        // "again" keeps the card in learning; good+ moves it toward review
        state: if quality == 1 && card.reps < 2 { 1 } else { 2 },
    };
    save(conn, &subject, &after)?;
    let review_id = match &subject {
        Subject::Word(word_id) => {
            conn.execute(
                "INSERT INTO reviews(word_id, ts, grade, given) VALUES (?1, ?2, ?3, ?4)",
                rusqlite::params![word_id, now as i64, quality, given],
            )?;
            Some(conn.last_insert_rowid())
        }
        Subject::Item { .. } => None,
    };
    Ok(Graded { subject, quality, before, after, review_id })
}

/// Takes a review back: the card is what it was before, and the review is
/// gone from the history. A card that has changed since (marked as known in
/// Explorar, answered in another window) is left as it is: what happened to
/// it later counts.
pub fn ungrade(conn: &Connection, graded: &Graded) -> rusqlite::Result<()> {
    if load(conn, &graded.subject)?.as_ref() == Some(&graded.after) {
        match &graded.before {
            Some(card) => save(conn, &graded.subject, card)?,
            None => remove(conn, &graded.subject)?,
        }
    }
    if let Some(id) = graded.review_id {
        conn.execute("DELETE FROM reviews WHERE id = ?1", [id])?;
    }
    Ok(())
}

const CARD_COLUMNS: &str = "stability, difficulty, due_ts, last_review_ts, reps, lapses, state";

fn card_from_row(r: &rusqlite::Row) -> rusqlite::Result<Card> {
    Ok(Card {
        stability: r.get(0)?,
        difficulty: r.get(1)?,
        due_ts: r.get(2)?,
        last_review_ts: r.get(3)?,
        reps: r.get(4)?,
        lapses: r.get(5)?,
        state: r.get(6)?,
    })
}

/// The card as it is now; `None` if there is none.
pub fn load(conn: &Connection, subject: &Subject) -> rusqlite::Result<Option<Card>> {
    match subject {
        Subject::Word(id) => {
            conn.query_row(&format!("SELECT {CARD_COLUMNS} FROM cards WHERE word_id = ?1"), [id], card_from_row)
        }
        Subject::Item { kind, key } => {
            conn.query_row(&format!("SELECT {CARD_COLUMNS} FROM items WHERE kind = ?1 AND key = ?2"), [kind, key.as_str()], card_from_row)
        }
    }
    .optional()
}

fn save(conn: &Connection, subject: &Subject, card: &Card) -> rusqlite::Result<()> {
    let Card { stability, difficulty, due_ts, last_review_ts, reps, lapses, state } = card;
    const SET: &str = "stability = excluded.stability, difficulty = excluded.difficulty, due_ts = excluded.due_ts,
        last_review_ts = excluded.last_review_ts, reps = excluded.reps, lapses = excluded.lapses, state = excluded.state";
    match subject {
        Subject::Word(id) => conn.execute(
            &format!(
                "INSERT INTO cards({CARD_COLUMNS}, word_id) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)
                 ON CONFLICT(word_id) DO UPDATE SET {SET}"
            ),
            rusqlite::params![stability, difficulty, due_ts, last_review_ts, reps, lapses, state, id],
        ),
        Subject::Item { kind, key } => conn.execute(
            &format!(
                "INSERT INTO items({CARD_COLUMNS}, kind, key) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9)
                 ON CONFLICT(kind, key) DO UPDATE SET {SET}"
            ),
            rusqlite::params![stability, difficulty, due_ts, last_review_ts, reps, lapses, state, kind, key],
        ),
    }?;
    Ok(())
}

fn remove(conn: &Connection, subject: &Subject) -> rusqlite::Result<()> {
    match subject {
        Subject::Word(id) => conn.execute("DELETE FROM cards WHERE word_id = ?1", [id]),
        Subject::Item { kind, key } => conn.execute("DELETE FROM items WHERE kind = ?1 AND key = ?2", [kind, key.as_str()]),
    }?;
    Ok(())
}

/// Gives the word, or whatever it is, the memory of one known for months. On
/// a card that is already there it only ever adds: a stronger memory or a
/// later due date is kept, and so are the card's reps and lapses.
pub fn mark_known(conn: &Connection, subject: impl Into<Subject>) -> rusqlite::Result<()> {
    let subject = subject.into();
    let card = load(conn, &subject)?.unwrap_or(Card { reps: 3, ..Card::NEW });
    let known = Card {
        stability: card.stability.max(120.0),
        difficulty: if card.stability <= 0.0 { 4.5 } else { card.difficulty },
        due_ts: card.due_ts.max(day::in_days(180)),
        last_review_ts: Some(now()),
        state: 2,
        ..card
    };
    save(conn, &subject, &known)
}

/// Gives something that is learned apart from words another key, with the
/// memory it has. If there is one under that key already, that one stays.
pub fn rename(conn: &Connection, subject: &Subject, key: &str) -> rusqlite::Result<()> {
    let Subject::Item { kind, key: old } = subject else { return Ok(()) };
    conn.execute("UPDATE OR IGNORE items SET key = ?3 WHERE kind = ?1 AND key = ?2", [kind, old.as_str(), key])?;
    Ok(())
}

/// The player starts over with a word, or whatever it is. What was answered so
/// far stays in the history.
pub fn reset(conn: &Connection, subject: impl Into<Subject>) -> rusqlite::Result<()> {
    remove(conn, &subject.into())
}

/// Gives a word, or whatever it is, a card that is due now. One that has a
/// card keeps it.
pub fn introduce(conn: &Connection, subject: impl Into<Subject>) -> rusqlite::Result<()> {
    let subject = subject.into();
    if load(conn, &subject)?.is_none() {
        save(conn, &subject, &Card { due_ts: now(), state: 1, ..Card::NEW })?;
    }
    Ok(())
}

/// The cards of everything of one kind that is learned apart from words, by
/// key.
pub fn items(conn: &Connection, kind: &str) -> HashMap<String, Card> {
    conn.prepare(&format!("SELECT {CARD_COLUMNS}, key FROM items WHERE kind = ?1"))
        .and_then(|mut stmt| stmt.query_map([kind], |r| Ok((r.get(7)?, card_from_row(r)?)))?.collect())
        .unwrap_or_default()
}

/// The `limit` cards due soonest among those due now. Of those that are due on
/// the same day, the ones answered longest ago come first.
pub fn due_card_ids(conn: &Connection, live: &HashSet<i64>, limit: usize) -> Vec<i64> {
    let mut stmt = conn
        .prepare("SELECT word_id FROM cards WHERE due_ts <= ?1 AND state > 0 ORDER BY due_ts, last_review_ts")
        .unwrap();
    stmt.query_map([now()], |r| r.get(0))
        .map(|rows| rows.filter_map(|r| r.ok()).filter(|id| live.contains(id)).take(limit).collect())
        .unwrap_or_default()
}

/// What is due now of one kind of `items`, by key, the longest due first.
pub fn due_items(conn: &Connection, kind: &str) -> Vec<String> {
    conn.prepare("SELECT key FROM items WHERE kind = ?1 AND due_ts <= ?2 ORDER BY due_ts, last_review_ts")
        .and_then(|mut stmt| stmt.query_map(rusqlite::params![kind, now()], |r| r.get(0))?.collect())
        .unwrap_or_default()
}

/// The `limit` cards due soonest, due yet or not.
pub fn learning_card_ids(conn: &Connection, live: &HashSet<i64>, limit: usize) -> Vec<i64> {
    let mut stmt = conn
        .prepare("SELECT word_id FROM cards WHERE state > 0 ORDER BY due_ts, last_review_ts")
        .unwrap();
    stmt.query_map([], |r| r.get(0))
        .map(|rows| rows.filter_map(|r| r.ok()).filter(|id| live.contains(id)).take(limit).collect())
        .unwrap_or_default()
}

/// Every word the player has a card for, whatever its state.
pub fn card_ids(conn: &Connection) -> HashSet<i64> {
    let mut stmt = conn.prepare("SELECT word_id FROM cards").unwrap();
    stmt.query_map([], |r| r.get(0))
        .map(|rows| rows.filter_map(|r| r.ok()).collect())
        .unwrap_or_default()
}

/// (due now, in the deck, known), each a number of words.
pub fn counts(conn: &Connection, live: &HashSet<i64>) -> (i64, i64, i64) {
    let rows: Vec<(i64, bool, bool)> = conn
        .prepare(&format!("SELECT word_id, due_ts <= ?1, {KNOWN} FROM cards WHERE state > 0"))
        .and_then(|mut stmt| {
            stmt.query_map([now()], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?.collect()
        })
        .unwrap_or_default();
    let (mut due, mut learning, mut known) = (0, 0, 0);
    for (_, is_due, is_known) in rows.into_iter().filter(|(id, _, _)| live.contains(id)) {
        due += i64::from(is_due);
        learning += 1;
        known += i64::from(is_known);
    }
    (due, learning, known)
}

pub fn is_known(conn: &Connection, word_id: i64) -> bool {
    conn.query_row(&format!("SELECT {KNOWN} FROM cards WHERE word_id = ?1"), [word_id], |r| r.get(0))
        .unwrap_or(false)
}

/// Known words the player has answered at least once in a round: what the
/// "Aprende N palabras" badges count. Placement and "mark as known" assert
/// that a word is known; they don't make it one the player learned here.
pub fn learned_count(conn: &Connection, live: &HashSet<i64>) -> i64 {
    // IN (SELECT ...) is looked up through a one-off index; `reviews` has
    // none on word_id, and EXISTS would scan it once per card
    let ids: Vec<i64> = conn
        .prepare(&format!(
            "SELECT word_id FROM cards WHERE {KNOWN} AND word_id IN (SELECT word_id FROM reviews)"
        ))
        .and_then(|mut stmt| stmt.query_map([], |r| r.get(0))?.collect())
        .unwrap_or_default();
    ids.iter().filter(|id| live.contains(id)).count() as i64
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::db;

    const WORD: Subject = Subject::Word(1);

    /// What a right answer makes of a word that will last ten days and was
    /// last answered at that moment.
    fn answered_since(last_review_ts: f64) -> Card {
        let user = db::in_memory();
        let card = Card { stability: 10.0, last_review_ts: Some(last_review_ts), reps: 3, state: 2, ..Card::NEW };
        save(&user, &WORD, &card).unwrap();
        grade(&user, WORD, 3, None).unwrap().after
    }

    /// What FSRS makes of the same, a whole number of days later.
    fn fsrs_after(days: u32) -> f64 {
        let memory = MemoryState { stability: 10.0, difficulty: Card::NEW.difficulty as f32 };
        f64::from(FSRS::default().next_states(Some(memory), DESIRED_RETENTION, days).unwrap().good.memory.stability)
    }

    #[test]
    fn a_word_answered_yesterday_was_remembered_overnight() {
        // the last moment of yesterday, which may be minutes ago or 23 hours
        assert_eq!(answered_since(day::today() - 1.0).stability, fsrs_after(1));
        assert_eq!(answered_since(day::today()).stability, fsrs_after(0));
        assert_eq!(answered_since(day::in_days(1)).stability, fsrs_after(0), "a clock that was set back");
        assert!(fsrs_after(0) < fsrs_after(1) && fsrs_after(1) < fsrs_after(2));
    }

    #[test]
    fn a_word_is_due_from_the_start_of_its_day() {
        let user = db::in_memory();
        // FSRS says 2.3 days for a first right answer, and 8.3 for an easy one
        for (word, quality, days) in [(1, 3, 2), (2, 4, 8), (3, 2, 1)] {
            assert_eq!(grade(&user, Subject::Word(word), quality, None).unwrap().after.due_ts, day::in_days(days));
        }
        // a word that was forgotten doesn't wait for tomorrow
        let missed = grade(&user, Subject::Word(4), 1, None).unwrap().after;
        assert!(missed.due_ts > now() + 4.0 * 3600.0 && missed.due_ts < now() + 6.0 * 3600.0);
        // half a day is a day, or it would be due in the middle of the night
        assert_eq!(due_after(0.5), day::in_days(1));
        assert!(due_after(0.0) > now() + 590.0);
    }

    #[test]
    fn of_the_words_due_on_one_day_the_one_answered_longest_ago_comes_first() {
        let user = db::in_memory();
        for (word, due_ts, answered) in [(1, 1000.0, 900.0), (2, 1000.0, 800.0), (3, 0.0, 950.0), (4, day::in_days(1), 700.0)] {
            save(&user, &Subject::Word(word), &Card { due_ts, last_review_ts: Some(answered), state: 2, ..Card::NEW }).unwrap();
        }
        let live = HashSet::from([1, 2, 3, 4]);
        assert_eq!(due_card_ids(&user, &live, 9), [3, 2, 1]);
        assert_eq!(learning_card_ids(&user, &live, 9), [3, 2, 1, 4]);
    }
}
