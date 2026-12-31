//! XP, combos, levels, badges and the summary.

use super::Session;
use crate::{deck, gifts};
use rusqlite::Connection;
use tilde_core::types::{Badge, Bilingual, LevelInfo, Round, SessionSummary};

/// The rounds that nobody can get wrong: a card that is shown, a sentence that
/// is said aloud. They count in no session's rounds, in no accuracy and in no
/// combo.
const NOT_ANSWERED: &[&str] = &["new_word", "new_phrase", "tricky_word", "speak"];

/// What saying a sentence is worth, however it sounded.
const SPEAK_XP: i32 = 10;

/// Whether a round of this type is an answer, right or wrong.
pub fn is_answered(round_type: &str) -> bool {
    !NOT_ANSWERED.contains(&round_type)
}

/// `is_answered` as a condition on `round_log`.
pub fn answered_sql() -> String {
    format!("round_type NOT IN ('{}')", NOT_ANSWERED.join("', '"))
}

pub fn level_info(xp: i64) -> LevelInfo {
    let (level, name) = tilde_core::level_for_xp(xp);
    LevelInfo {
        level,
        name,
        xp_into_level: xp % 500,
        xp_for_next: 500,
        gift: gifts::of_level(level).cloned(),
    }
}

pub fn correct_answer_of(round: &Round) -> Option<String> {
    match round {
        Round::Choice { options, answer_index, .. } => {
            options.get(*answer_index as usize).cloned()
        }
        Round::Listen { options, answer_index, .. } => options.get(*answer_index as usize).cloned(),
        Round::ListenType { answer, .. } => Some(answer.clone()),
        Round::Build { answer, .. } => Some(answer.clone()),
        Round::Cloze { options, answer_index, .. } => options.get(*answer_index as usize).cloned(),
        Round::Conjugation { answer, .. } | Round::Write { answer, .. } => Some(answer.clone()),
        Round::Article { article, noun, .. } => Some(format!("{article} {noun}")),
        _ => None,
    }
}

pub struct ScoreOutcome {
    pub xp_gained: i32,
    pub combo: i32,
    pub new_badges: Vec<Badge>,
}

/// The level reached, if going from `before` to `after` lifetime XP crossed one.
pub fn level_up(before: i64, after: i64) -> Option<LevelInfo> {
    let reached = level_info(after);
    (reached.level > level_info(before).level).then_some(reached)
}

pub fn score_round(
    user: &Connection,
    round_type: &str,
    correct: bool,
    quality: Option<i32>,
    combo: &mut i32,
    best_combo: &mut i32,
    session_xp: &mut i64,
) -> rusqlite::Result<ScoreOutcome> {
    let mut earned_badges = Vec::new();

    // a round that isn't answered neither adds to a run of right answers nor
    // breaks one
    if is_answered(round_type) {
        if correct {
            *combo += 1;
            *best_combo = (*best_combo).max(*combo);
        } else {
            *combo = 0;
        }
    }

    let xp: i32 = if round_type == "speak" {
        SPEAK_XP
    } else if !is_answered(round_type) {
        0
    } else if round_type == "review_card" {
        match quality.unwrap_or(3) {
            1 => 2,
            2 => 7,
            3 => 10,
            _ => 12,
        }
    } else if round_type == "match" {
        if correct {
            12
        } else {
            4
        }
    } else if correct {
        10 + (*combo / 5).min(5) * 2
    } else {
        1
    };

    *session_xp += xp as i64;

    // combo badges
    if *combo >= 10 && award_badge(user, "combo-10")? {
        earned_badges.push(find_badge("combo-10"));
    }
    if *combo >= 25 && award_badge(user, "combo-25")? {
        earned_badges.push(find_badge("combo-25"));
    }

    Ok(ScoreOutcome {
        xp_gained: xp,
        combo: *combo,
        new_badges: earned_badges,
    })
}

pub fn find_badge(id: &str) -> Badge {
    tilde_core::all_badges()
        .into_iter()
        .find(|b| b.id == id)
        .unwrap_or(Badge {
            id: id.to_string(),
            name: Bilingual::new(id, id),
            description: Bilingual::default(),
            earned_at: None,
        })
}

/// Returns true if the badge was newly earned.
///
/// Having it already is not an error (OR IGNORE), so an error here is a
/// failed write like any other. Inside a transaction it must end the command
/// (`?`): SQLite may have dropped the whole transaction with it, and whatever
/// was written next would be saved on its own.
pub fn award_badge(user: &Connection, id: &str) -> rusqlite::Result<bool> {
    let added = user.execute(
        "INSERT OR IGNORE INTO badges(id, earned_at) VALUES (?1, ?2)",
        rusqlite::params![id, deck::now() as i64],
    )?;
    Ok(added > 0)
}

pub fn session_summary(
    user: &Connection,
    session: &Session,
    level_up: Option<LevelInfo>,
    new_badges: Vec<Badge>,
) -> SessionSummary {
    // the same whole seconds the session's `events` row holds, so this and
    // Home's total count the same time
    let minutes = (session.active_ms / 1000) as f64 / 60.0;
    let accuracy = if session.total_graded > 0 {
        session.correct as f32 / session.total_graded as f32
    } else {
        0.0
    };
    let mut badges = new_badges;
    // no transaction here: a badge that can't be written just isn't earned yet
    if session.total_graded >= 5 && (accuracy - 1.0).abs() < f32::EPSILON && award_badge(user, "perfect-session").unwrap_or(false) {
        badges.push(find_badge("perfect-session"));
    }
    SessionSummary {
        xp: session.xp,
        rounds: session.total_graded,
        correct: session.correct,
        minutes,
        new_words: session.new_words.clone(),
        accuracy,
        level_up,
        new_badges: badges,
        best_combo: session.best_combo,
        spoken: session.spoken(),
        tense_check: None,
        lesson: None,
        stuck: Vec::new(),
        situations: Vec::new(),
    }
}
