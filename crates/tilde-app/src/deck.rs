//! FSRS spaced-repetition scheduling on top of the user cards table.

use crate::day;
use fsrs::{FSRS, MemoryState, NextStates};
use rusqlite::{Connection, OptionalExtension};
use std::collections::{HashMap, HashSet};

/// How likely it should be that a word is still remembered when it is asked
/// again: this decides how long it is left alone. At 0.9, which is what is
/// usual, a word comes back about half as often again, and somebody with one
/// session a day has no room left for new ones within months. At 0.8 every
/// fifth answer is a miss. (Compared in `docs/STATUS.md`.)
pub const DESIRED_RETENTION: f32 = 0.87;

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

fn next_states(card: &Card, quality: i32) -> NextStates {
    let sched = FSRS::default();
    // 0 is the same day, which FSRS has a formula of its own for
    let days = card.last_review_ts.map_or(0, day::since) as u32;
    // That one takes a miss for a slip in the middle of learning: a word that
    // is known would stay known, and not be asked for a month. Missing it says
    // that it isn't known, whenever that is, and most of all right after "Ya
    // me la sé".
    let days = if quality == 1 && card.is_known() { days.max(1) } else { days };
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
    let ns = next_states(&card, quality);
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

/// How long something lasts that the player says they know, in days. Whoever
/// knows a word from before Tilde has known it for long: with less than this, a
/// right answer would bring it back within months, and hundreds of them would
/// take the place of the words that are being learned.
const KNOWN_FOR: f64 = 365.0;

/// Gives the word, or whatever it is, the memory of one known for a year. On
/// a card that is already there it only ever adds: a stronger memory or a
/// later due date is kept, and so are the card's reps and lapses.
pub fn mark_known(conn: &Connection, subject: impl Into<Subject>) -> rusqlite::Result<()> {
    mark_known_until(conn, subject, day::in_days(180))
}

/// The same, to be asked about from that moment on. Whoever marks many at once
/// gives them different days (see `session::take_as_known`).
pub fn mark_known_until(conn: &Connection, subject: impl Into<Subject>, due_ts: f64) -> rusqlite::Result<()> {
    let subject = subject.into();
    let card = load(conn, &subject)?.unwrap_or(Card { reps: 3, ..Card::NEW });
    let known = Card {
        stability: card.stability.max(KNOWN_FOR),
        difficulty: if card.stability <= 0.0 { 4.5 } else { card.difficulty },
        due_ts: card.due_ts.max(due_ts),
        last_review_ts: Some(now()),
        state: 2,
        ..card
    };
    save(conn, &subject, &known)
}

/// Asks about a word that is taken as known on that day instead of the one it
/// has. What was `mark_known` once was expected to last for less than now.
pub fn check_known(conn: &Connection, word_id: i64, due_ts: f64) -> rusqlite::Result<()> {
    conn.execute(
        "UPDATE cards SET due_ts = ?2, stability = MAX(stability, ?3) WHERE word_id = ?1",
        rusqlite::params![word_id, due_ts, KNOWN_FOR],
    )?;
    Ok(())
}

/// The words that are taken as known without a question about them having been
/// answered, and when they are due. None that the player typed in.
pub fn never_asked(conn: &Connection) -> rusqlite::Result<Vec<(i64, f64)>> {
    conn.prepare(&format!(
        "SELECT word_id, due_ts FROM cards WHERE {KNOWN} AND word_id NOT IN (SELECT word_id FROM reviews)
           AND word_id NOT IN (SELECT word_id FROM own WHERE word_id IS NOT NULL)"
    ))?
    .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
    .collect()
}

/// Gives something that is learned apart from words another key, with the
/// memory it has. If there is one under that key already, that one stays.
pub fn rename(conn: &Connection, subject: &Subject, key: &str) -> rusqlite::Result<()> {
    let Subject::Item { kind, key: old } = subject else { return Ok(()) };
    conn.execute("UPDATE OR IGNORE items SET key = ?3 WHERE kind = ?1 AND key = ?2", [kind, old.as_str(), key])?;
    Ok(())
}

/// Everything that is remembered of `from` is `to`'s now, and `from` has no
/// card any more. If `to` has one: what the player has answered about it goes
/// first, and of two that were never asked about the stronger memory. False if
/// there was nothing to hand over.
pub fn hand_over(conn: &Connection, from: &Subject, to: &Subject) -> rusqlite::Result<bool> {
    let Some(old) = load(conn, from)? else { return Ok(false) };
    let stands = match load(conn, to)? {
        None => false,
        Some(new) => was_answered(conn, to, &new)? || (!was_answered(conn, from, &old)? && new.stability >= old.stability),
    };
    if !stands {
        save(conn, to, &old)?;
    }
    remove(conn, from)?;
    Ok(true)
}

/// Whether a question about it was ever answered. A word that the player says
/// they know has a date for its last review too.
fn was_answered(conn: &Connection, subject: &Subject, card: &Card) -> rusqlite::Result<bool> {
    match subject {
        Subject::Word(id) => conn.query_row("SELECT EXISTS(SELECT 1 FROM reviews WHERE word_id = ?1)", [id], |r| r.get(0)),
        Subject::Item { .. } => Ok(card.last_review_ts.is_some()),
    }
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

/// How near a card is to being forgotten, as an expression on `cards`: the time
/// since its last answer, as a part of the time it was expected to last. At 1
/// it is due. A word that lasts two days and has waited for four is at 2, and
/// one that lasts a year and is a week late barely over 1: the first is nearly
/// gone, and the second can wait. A word that was answered a moment ago is at
/// 0, so whoever plays on gets the ones that they haven't seen for longest.
///
/// One that was put in the deck and never asked about counts as a word that
/// lasts two days.
fn urgency() -> String {
    let now = now();
    format!(
        "CASE WHEN last_review_ts IS NULL THEN 1 + ({now:?} - due_ts) / 172800
              ELSE ({now:?} - last_review_ts) / MAX(due_ts - last_review_ts, 600) END"
    )
}

/// Up to `limit` of the words in the deck that `which` picks out, the one that
/// is nearest to being forgotten first.
fn most_urgent(conn: &Connection, live: &HashSet<i64>, which: &str, limit: usize) -> Vec<i64> {
    conn.prepare(&format!("SELECT word_id FROM cards WHERE state > 0 AND {which} ORDER BY {} DESC, last_review_ts, word_id", urgency()))
        .and_then(|mut stmt| {
            let ids = stmt.query_map([], |r| r.get(0))?.filter_map(|id| id.ok());
            Ok(ids.filter(|id| live.contains(id)).take(limit).collect())
        })
        .unwrap_or_default()
}

/// Up to `limit` of the words that are due now, the one that is nearest to
/// being forgotten first.
pub fn due_card_ids(conn: &Connection, live: &HashSet<i64>, limit: usize) -> Vec<i64> {
    most_urgent(conn, live, &format!("due_ts <= {:?}", now()), limit)
}

/// What is due now of one kind of `items`, by key, the longest due first.
pub fn due_items(conn: &Connection, kind: &str) -> Vec<String> {
    conn.prepare("SELECT key FROM items WHERE kind = ?1 AND due_ts <= ?2 ORDER BY due_ts, last_review_ts")
        .and_then(|mut stmt| stmt.query_map(rusqlite::params![kind, now()], |r| r.get(0))?.collect())
        .unwrap_or_default()
}

/// The same of all the words in the deck: first those that are due, and then
/// the ones that will be, those that were asked today last.
pub fn learning_card_ids(conn: &Connection, live: &HashSet<i64>, limit: usize) -> Vec<i64> {
    most_urgent(conn, live, "TRUE", limit)
}

/// How many words the player has met today and doesn't know yet. They will be
/// due in a day or two, all of them.
pub fn met_today(conn: &Connection, live: &HashSet<i64>) -> usize {
    conn.prepare(&format!(
        "SELECT word_id FROM cards WHERE NOT {KNOWN} AND word_id IN
             (SELECT word_id FROM reviews GROUP BY word_id HAVING MIN(ts) >= {})",
        day::today() as i64,
    ))
    .and_then(|mut stmt| stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>())
    .map_or(0, |ids| ids.iter().filter(|id| live.contains(id)).count())
}

/// How many times each word was asked about today.
pub fn asked_today(conn: &Connection) -> HashMap<i64, usize> {
    conn.prepare("SELECT word_id, COUNT(*) FROM reviews WHERE ts >= ?1 GROUP BY word_id")
        .and_then(|mut stmt| stmt.query_map([day::today() as i64], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as usize)))?.collect())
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
        // FSRS says 3.5 days for a first right answer, and 12.4 for an easy one
        for (word, quality, days) in [(1, 3, 3), (2, 4, 12), (3, 2, 2)] {
            assert_eq!(grade(&user, Subject::Word(word), quality, None).unwrap().after.due_ts, day::in_days(days));
        }
        // a word that was forgotten doesn't wait for tomorrow
        let missed = grade(&user, Subject::Word(4), 1, None).unwrap().after;
        assert!(missed.due_ts > now() + 7.0 * 3600.0 && missed.due_ts < now() + 8.0 * 3600.0);
        // half a day is a day, or it would be due in the middle of the night
        assert_eq!(due_after(0.5), day::in_days(1));
        assert!(due_after(0.0) > now() + 590.0);
    }

    #[test]
    fn the_word_nearest_to_being_forgotten_comes_first() {
        let user = db::in_memory();
        // when each was last answered and when it is due, in days from now
        let cards = [
            (1, -400.0, -30.0), // lasted a year, a month late
            (2, -4.0, -2.0),    // lasted two days, two days late
            (3, -3.0, -1.0),    // lasted two days, one day late
            (4, -100.0, 20.0),  // nothing of it is due
            (5, -0.01, 2.0),    // answered a moment ago
        ];
        for (word, answered, due) in cards {
            let card = Card { due_ts: now() + due * 86400.0, last_review_ts: Some(now() + answered * 86400.0), state: 2, ..Card::NEW };
            save(&user, &Subject::Word(word), &card).unwrap();
        }
        let live = HashSet::from([1, 2, 3, 4, 5, 6]);
        assert_eq!(due_card_ids(&user, &live, 9), [2, 3, 1]);
        assert_eq!(due_card_ids(&user, &live, 2), [2, 3]);
        assert_eq!(learning_card_ids(&user, &live, 9), [2, 3, 1, 4, 5]);
        // what was only put in the deck is due, and more so with each day
        introduce(&user, 6).unwrap();
        assert_eq!(due_card_ids(&user, &live, 9), [2, 3, 1, 6]);
        user.execute("UPDATE cards SET due_ts = due_ts - 5 * 86400 WHERE word_id = 6", []).unwrap();
        assert_eq!(due_card_ids(&user, &live, 9), [6, 2, 3, 1]);
    }

    #[test]
    fn a_known_word_that_is_missed_is_no_longer_known() {
        let user = db::in_memory();
        // "Ya me la sé", and then the question that comes with it
        mark_known(&user, 1).unwrap();
        let missed = grade(&user, WORD, 1, None).unwrap().after;
        assert!(!missed.is_known() && missed.stability < 7.0 && missed.due_ts < day::in_days(10), "{missed:?}");
        // a right answer leaves it known
        mark_known(&user, 2).unwrap();
        assert!(grade(&user, Subject::Word(2), 3, None).unwrap().after.is_known());
    }
}
