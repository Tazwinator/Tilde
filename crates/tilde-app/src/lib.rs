//! Everything Tilde does, without a window: the databases, sessions, speech,
//! backups and the commands the screens call. The desktop app (src-tauri)
//! and the web server (crates/tilde-server) are thin shells over this crate.

pub mod adults;
pub mod backup;
pub mod content;
pub mod day;
pub mod db;
pub mod deck;
pub mod device;
pub mod ear;
pub mod gifts;
pub mod hearing;
pub mod keeper;
pub mod lessons;
pub mod life;
pub mod moved;
pub mod own;
pub mod phrases;
pub mod progress;
pub mod reading;
pub mod recovery;
pub mod said;
pub mod session;
pub mod stories;
pub mod tenses;
pub mod topics;
pub mod tts;

#[cfg(test)]
mod tests;

use base64::Engine;
use content::ContentDb;
use keeper::Keeper;
use lessons::Lesson;
use jiff::tz::TimeZone;
use life::{missions, pieces};
use rusqlite::Connection;
use session::{Generated, Grades, Miss, Session};
use serde::{Deserialize, Serialize};
use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicI64, AtomicU64, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;
use tenses::Tense;
use tilde_core::types::{
    BackupFolder, Badge, Notice, Profile, Round, RoundFeedback, RoundResult, SessionKind, SessionStart, SessionSummary, Settings, WordHit,
    TtsInfo, WordDetail, ExSentence, Phrase, CardStateInfo, ImportReport, MinedSentence,
    PlacementAnswer, PlacementQuiz, PlacementResult, StatsData, SeriesPoint, Disputed, UndoReason,
    OwnAdded, OwnLookup, OwnWord, TopicDetail, TopicInfo, Topics, TopicShare, WordCard, TenseCheck, TenseInfo, TenseList, LessonDone, LessonInfo, LessonText, Story, StoryDone, StoryInfo,
    LifeDone, Missions, Pace, Piece, PieceLine, SaidWord,
    Gift, Progress, StuckWord,
};

// Every command is a plain blocking function over `&AppState`. The desktop
// shell (src-tauri) runs them on Tauri's thread pool and the web server
// (crates/tilde-server) on Tokio's blocking pool, so a slow one (TTS, a big
// subtitle file, a backup) never holds up anything else. Locks are always
// taken in the order backup folder (`Keeper::turn`) → sessions → user →
// content. Nothing that can take long is done under one of the last three: a
// backup is copied out of the progress under `user`, and written without it.
pub struct AppState {
    pub content: Mutex<ContentDb>,
    pub user: Mutex<Connection>,
    pub tts: Arc<tts::Tts>,
    /// Off, unless whoever runs Tilde puts one in.
    pub hearing: hearing::Hearing,
    pub app_dir: PathBuf,
    pub sessions: Mutex<HashMap<i64, Session>>,
    /// The summaries of the last sessions that ended, for a screen that asks
    /// again because the answer never reached it. A leaf: held for a moment,
    /// never while taking another lock.
    finished: Mutex<Vec<(i64, SessionSummary)>>,
    pub next_session: AtomicI64,
    /// Goes up, under the `user` lock, when the whole progress is replaced by
    /// another: what was made from the old one doesn't count for the new.
    replaced: AtomicU64,
    pub keeper: Arc<Keeper>,
}

/// How many of `finished` are kept. There is one player.
const KEPT_SUMMARIES: usize = 8;

/// What a screen gets that goes on with a session Tilde doesn't have.
fn session_gone() -> String {
    "Esta sesión ya no está abierta: Tilde se ha reiniciado o has cambiado de progreso. Empieza otra.".into()
}

impl AppState {
    pub fn new(content: ContentDb, mut user: Connection, tts: tts::Tts, app_dir: PathBuf) -> AppState {
        settle(&mut user, &content);
        AppState {
            content: Mutex::new(content),
            user: Mutex::new(user),
            tts: Arc::new(tts),
            hearing: hearing::Hearing::off(),
            keeper: Keeper::new(&app_dir),
            app_dir,
            sessions: Mutex::new(HashMap::new()),
            finished: Mutex::new(Vec::new()),
            // Never a number that an earlier run has given out: a screen may
            // still be going on with a session of that one's. The time, and
            // something to add in case the clock has been set back. All of it
            // fits into a JavaScript number.
            next_session: AtomicI64::new(deck::now() as i64 * 1_000_000 + (device::random() % 1_000_000) as i64),
            replaced: AtomicU64::new(0),
        }
    }

    /// Does in the background what the first session would otherwise wait
    /// for: working out what each example sentence asks of its reader.
    pub fn warm_up(&self) {
        self.content.locked().warm_up();
    }

    /// Looks into the backup folder once Tilde is running: takes away what a
    /// killed run left half-written there, and makes the backup it owed. In
    /// the background: the folder may be on a slow network, or a synced one.
    pub fn tidy_up(&self) {
        let turn = self.keeper.turn();
        if let Some(hour_ago) = std::time::SystemTime::now().checked_sub(Duration::from_secs(3600)) {
            backup::sweep_stale(&self.app_dir, &tts::cache_dir(&self.app_dir), hour_ago);
        }
        self.keeper.found(backup::newest_mark(&self.app_dir));
        drop(turn);
        self.keeper.back_up_if_owed(&self.user.locked());
    }

    /// The last thing a shell does before it ends. A session left halfway is
    /// over, with the badges it earned and its backup. Gives up on a folder
    /// that doesn't answer; the next start makes up for it.
    pub fn close(&self) {
        let played: Vec<i64> = self.sessions.locked().iter().filter(|(_, s)| s.event_id.is_some()).map(|(id, _)| *id).collect();
        for id in played {
            if let Err(e) = session_finish(self, id) {
                eprintln!("could not finish a session: {e}");
            }
        }
        let user = self.user.locked();
        self.keeper.back_up_if_owed(&user);
        // Into the one file: the player may copy it now, without the log that
        // SQLite keeps beside it.
        let _ = user.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
        drop(user);
        self.keeper.wait(Duration::from_secs(5));
    }

    fn backup_folder(&self) -> BackupFolder {
        let mut folder = backup::describe(&self.app_dir);
        folder.last_error = self.keeper.problem();
        folder
    }
}

/// What progress needs before it is used with this dictionary: whenever it is
/// opened, because it may be from an older Tilde, or from a backup that one
/// made. What is known of a word goes to the word it is part of now (`moved`),
/// and words that are taken as known and all fall due on one day get days of
/// their own (`session::spread_out`). If either fails, all is as it was, and
/// the next start tries again.
fn settle(user: &mut Connection, content: &ContentDb) {
    if let Err(e) = db::in_transaction(user, |tx| moved::carry_over(tx, content)) {
        eprintln!("could not carry over what is known of words that have another name now: {e}");
    }
    if let Err(e) = db::in_transaction(user, |tx| session::spread_out(tx, content)) {
        eprintln!("could not spread out the known words: {e}");
    }
}

/// `Mutex::lock` that shrugs off poisoning. A command that panics while
/// holding a lock (SQLite rolls back whatever it was doing) mustn't make
/// every later command panic too, leaving the app dead until restarted.
trait Locked<T> {
    fn locked(&self) -> std::sync::MutexGuard<'_, T>;
}

impl<T> Locked<T> for Mutex<T> {
    fn locked(&self) -> std::sync::MutexGuard<'_, T> {
        self.lock().unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct EventMeta {
    words_known: i64,
    kind_label: String,
}

/// The events that are time spent on Spanish, as a condition on `events`: a
/// session of any kind, a story, or Spanish away from the screen. Only the
/// first two are sessions.
const PRACTICE: &str = "kind IN ('session', 'sidecar', 'story', 'mission', 'piece')";

// Helpers take the caller's `&Connection` rather than `&AppState`: commands
// already hold the `state.user` lock, and `std::sync::Mutex` deadlocks if the
// same thread locks it again.

fn settings(conn: &Connection) -> Settings {
    Settings {
        definition_lang: db::get_setting(conn, "definition_lang").unwrap_or_else(|| "en".into()),
        session_length: db::get_setting(conn, "session_length").unwrap_or_else(|| "standard".into()),
        sound_enabled: db::get_setting(conn, "sound_enabled").map(|v| v == "1").unwrap_or(true),
        speaking_enabled: db::get_setting(conn, "speaking_enabled").map(|v| v == "1").unwrap_or(true),
        missions_enabled: db::get_setting(conn, "missions_enabled").map(|v| v == "1").unwrap_or(true),
        speech_pace: pace(conn),
        target_lang: "es".into(),
    }
}

/// How fast the player wants Tilde to speak.
fn pace(conn: &Connection) -> Pace {
    db::get_setting(conn, "speech_pace").and_then(|kept| serde_json::from_str(&kept).ok()).unwrap_or_default()
}

fn total_xp(conn: &Connection) -> i64 {
    conn.query_row(
        "SELECT COALESCE(SUM(xp), 0) FROM events",
        [],
        |r| r.get(0),
    )
    .unwrap_or(0)
}

// ---------------------------------------------------------------------------
// Commands
// ---------------------------------------------------------------------------

pub fn profile_get(state: &AppState) -> Profile {
    let conn = state.user.locked();
    let content = state.content.locked();
    let (_, learning, known) = deck::counts(&conn, content.word_ids());
    let mine = own::Mine::read(&conn, &content, false);
    let load = session::Load::read(&conn, content.word_ids(), &mine);
    let xp = total_xp(&conn);
    let (level, name) = tilde_core::level_for_xp(xp);
    let sessions_total: i64 = conn
        .query_row(
            "SELECT COUNT(*) FROM events WHERE kind IN ('session','sidecar')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let minutes_total: i64 = conn
        .query_row("SELECT COALESCE(SUM(duration_s),0)/60 FROM events", [], |r| r.get(0))
        .unwrap_or(0);
    let days_since: i64 = conn
        .query_row(&format!("SELECT MAX(ts) FROM events WHERE {PRACTICE}"), [], |r| r.get(0))
        .map_or(-1, day::since);
    let badges_count: i64 = conn
        .query_row("SELECT COUNT(*) FROM badges", [], |r| r.get(0))
        .unwrap_or(0);
    let s = settings(&conn);
    // what a session started now would introduce, capped by what's left to learn
    let kinds = [SessionKind::Quick, SessionKind::Standard, SessionKind::Deep, SessionKind::ReviewOnly];
    let key = |kind: &SessionKind| serde_json::to_value(kind).ok().and_then(|v| v.as_str().map(String::from)).unwrap_or_default();
    let new_words = {
        let in_deck = deck::card_ids(&conn);
        let planned = |k: &SessionKind| session::planned_new_words(*k, &load);
        let most = kinds.iter().map(planned).max().unwrap_or(0);
        let left = content.new_candidates(most, &in_deck).len() + mine.waiting.len();
        kinds
            .iter()
            .map(|kind| (key(kind), planned(kind).min(left) as i64))
            .chain([("adults".into(), session::adults::new_words_left(&conn, &content) as i64)])
            .collect()
    };
    // and what it would go over again, of all that is waiting
    let articles_phrases_due = session::articles_phrases_due(&conn, &content);
    let adults_due = session::adults::due(&conn, &content);
    let reviews = {
        let others = [
            ("articles_phrases".into(), articles_phrases_due.min(session::round_count(SessionKind::ArticlesPhrases)) as i64),
            ("adults".into(), session::adults::planned_reviews(adults_due) as i64),
        ];
        kinds.iter().map(|kind| (key(kind), session::planned_reviews(*kind, &load) as i64)).chain(others).collect()
    };
    Profile {
        xp,
        level,
        level_name: name,
        level_progress: (xp % 500) as f32 / 500.0,
        words_known: known,
        words_learning: learning,
        minutes_total,
        reviews_due: (load.due + load.own_due) as i64,
        reviews_by_kind: reviews,
        new_words_by_kind: new_words,
        articles_phrases_due: articles_phrases_due as i64,
        tricky_words: session::tricky::words(&conn, content.word_ids()).len() as i64,
        adults_due: adults_due as i64,
        days_since_last_session: if sessions_total == 0 { -1 } else { days_since },
        sessions_total,
        badges_count,
        definition_lang: s.definition_lang,
        tts_available: state.tts.available(),
        target_lang: "es".into(),
    }
}

/// `can_record`: the page has a microphone, so the session may ask the player
/// to say something. Not given is no.
pub fn session_start(state: &AppState, kind: SessionKind, can_record: Option<bool>) -> SessionStart {
    begin(state, kind, None, None, |conn, content| {
        let s = settings(conn);
        let can_speak = can_record == Some(true) && s.speaking_enabled;
        session::generate(kind, can_speak, content, conn, &state.tts, &s.definition_lang)
    })
}

/// Opens a session with the rounds that `generate` makes, for the player to
/// play. It may be the check of a tense, or the practice of a lesson.
fn begin(
    state: &AppState,
    kind: SessionKind,
    check: Option<&'static Tense>,
    lesson: Option<&'static Lesson>,
    generate: impl FnOnce(&Connection, &ContentDb) -> Generated,
) -> SessionStart {
    let (generated, pace, progress) = {
        let conn = state.user.locked();
        // the last session may have been left halfway, without a backup
        state.keeper.back_up_if_owed(&conn);
        let generated = generate(&conn, &state.content.locked());
        (generated, pace(&conn), state.replaced.load(Ordering::SeqCst))
    };
    // synthesize the audio the rounds will want, in play order, while the
    // player gets going; rounds fetch anything not ready yet on demand
    if !generated.to_speak.is_empty() {
        let tts = Arc::clone(&state.tts);
        let texts = generated.to_speak;
        std::thread::spawn(move || {
            for text in texts {
                tts.speak(&text, pace);
            }
        });
    }
    let id = state.next_session.fetch_add(1, Ordering::SeqCst);
    let now = deck::now();
    let session = Session {
        kind,
        check,
        lesson,
        progress,
        rounds: generated.rounds.clone(),
        round_types: generated.round_types,
        grades: generated.grades,
        combo: 0,
        best_combo: 0,
        xp: 0,
        new_words: Vec::new(),
        active_ms: 0,
        started: now as i64,
        last_active: now,
        correct: 0,
        total_graded: 0,
        event_id: None,
        answered: HashMap::new(),
        last_miss: None,
    };
    let mut sessions = state.sessions.locked();
    // A session whose window was closed on it is never finished, and would
    // sit here until Tilde quits. There is one window, so one session being
    // played at a time; what it earned is already in its `events` row.
    sessions.retain(|_, s| now - s.last_active < session::STALE_S);
    sessions.insert(id, session);
    drop(sessions);
    SessionStart {
        session_id: id,
        kind,
        rounds: generated.rounds,
    }
}

/// Grades an answer. The screen sends one again if it doesn't hear back, so
/// the same round twice is graded once, and gets the same feedback.
pub fn round_submit(
    state: &AppState,
    session_id: i64,
    round_id: i64,
    result: RoundResult,
) -> Result<RoundFeedback, String> {
    let mut sessions = state.sessions.locked();
    let session = sessions.get_mut(&session_id).ok_or_else(session_gone)?;
    let index = match session.rounds.get(result.round_index) {
        Some(r) if match_round_id(r) == round_id => Some(result.round_index),
        _ => session.rounds.iter().position(|r| match_round_id(r) == round_id),
    };
    let index = index.ok_or_else(session_gone)?;
    if let Some(feedback) = session.answered.get(&index) {
        return Ok(feedback.clone());
    }
    // whether or not the answer can be saved, the player is here
    session.last_active = deck::now();
    let before = session.mark();
    let mut user = state.user.locked();
    if session.progress != state.replaced.load(Ordering::SeqCst) {
        return Err(session_gone());
    }
    let content = state.content.locked();
    let graded = db::in_transaction(&mut user, |tx| {
        grade_round(tx, content.word_ids(), session, session_id, index, &result)
    });
    match graded {
        // Answered only now that it is saved...
        Ok(RoundGraded { feedback, graded, log_id, missed }) => {
            session.answered.insert(index, feedback.clone());
            session.last_miss = missed.then_some(Miss {
                index,
                before,
                graded,
                log_id,
                round_correct: result.correct,
                given: result.given,
                undone: false,
                disputed: false,
            });
            Ok(feedback)
        }
        // ...and if it wasn't, nothing of it stays in memory either, so the
        // player can answer the round again and have it count.
        Err(e) => {
            session.rewind(before);
            Err(db::user_error(&e))
        }
    }
}

/// What a miss that was taken back is answered with.
fn no_feedback(combo: i32) -> RoundFeedback {
    RoundFeedback {
        correct_answer: None,
        xp_gained: 0,
        combo,
        level_up: None,
        new_badges: Vec::new(),
    }
}

struct RoundGraded {
    feedback: RoundFeedback,
    graded: Vec<deck::Graded>,
    /// Its row in `round_log`.
    log_id: i64,
    /// Something in it was answered wrong, though the round may count as right.
    missed: bool,
}

/// Grades one round: schedules its cards, scores it and logs it. Every write
/// goes through `tx`, the caller's transaction, so a round is saved whole or
/// not at all; on an error `session` may have changed part-way, and the
/// caller rewinds it.
fn grade_round(
    tx: &Connection,
    live: &HashSet<i64>,
    session: &mut Session,
    session_id: i64,
    index: usize,
    result: &RoundResult,
) -> rusqlite::Result<RoundGraded> {
    let round = session.rounds[index].clone();
    let round_type = session.round_types.get(index).copied().unwrap_or("choice");
    let correct = result.correct;
    let quality = result.quality;

    session.active_ms += result.duration_ms.clamp(0, session::ROUND_MS_CAP);
    let answered = session::is_answered(round_type);
    let mut missed = answered && !correct;
    if answered {
        session.total_graded += 1;
        if correct {
            session.correct += 1;
        }
    }

    let mut graded = Vec::new();
    match session.grades.get(index).cloned().unwrap_or(Grades::Nothing) {
        Grades::Nothing => {}
        Grades::One(subject) => {
            if let Some(grade) = grade_of(&round, result) {
                graded.push(deck::grade(tx, subject, grade, result.given.as_deref())?);
            }
        }
        // each pair on its own, so one slip doesn't fail all four
        Grades::Pairs => {
            if let Round::Match { pairs, .. } = &round {
                for p in pairs {
                    let slipped = result.missed_word_ids.contains(&p.word_id);
                    missed |= slipped;
                    let grade = if slipped { 1 } else { 3 };
                    graded.push(deck::grade(tx, deck::Subject::Word(p.word_id), grade, None)?);
                }
            }
        }
    }

    // a new word or phrase joins the deck once its intro has actually been seen
    let shown = match &round {
        Round::NewWord { word, .. } => Some((deck::Subject::Word(word.word_id), &word.lemma)),
        Round::NewPhrase { phrase, .. } => Some((session::phrases::subject(&phrase.es), &phrase.es)),
        _ => None,
    };
    if let Some((subject, name)) = shown {
        if quality == Some(4) {
            // "Ya me la sé": known, and not one of the session's new words
            deck::mark_known(tx, subject)?;
        } else {
            deck::introduce(tx, subject)?;
            session.new_words.push(name.clone());
        }
    }

    let xp_before = total_xp(tx);
    let outcome = session::score_round(
        tx,
        round_type,
        correct,
        quality,
        &mut session.combo,
        &mut session.best_combo,
        &mut session.xp,
    )?;
    save_session_event(tx, live, session)?;
    tx.execute(
        "INSERT INTO round_log(ts, session_id, round_type, correct) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![deck::now() as i64, session_id, round_type, i64::from(correct)],
    )?;
    let log_id = tx.last_insert_rowid();
    let feedback = RoundFeedback {
        correct_answer: session::correct_answer_of(&round),
        xp_gained: outcome.xp_gained,
        combo: outcome.combo,
        level_up: session::level_up(xp_before, total_xp(tx)),
        new_badges: outcome.new_badges,
    };
    Ok(RoundGraded { feedback, graded, log_id, missed })
}

/// The grade an answer is worth to the word it was about, from 1 (forgotten)
/// to 4. `None` leaves the word as it was: the answer says nothing about it.
fn grade_of(round: &Round, result: &RoundResult) -> Option<i32> {
    let right = match round {
        Round::ReviewCard { .. } => return Some(result.quality.unwrap_or(3)),
        // All its words were on the screen. What was wrong is their order,
        // and in Spanish there is often more than one that is right.
        Round::Build { .. } if !result.correct => return None,
        // A sentence by ear is many words, and only one is being practised.
        Round::ListenType { .. } => result.word_correct.unwrap_or(result.correct),
        Round::Article { exception, ending, article, gender, .. } if result.correct => {
            return Some(session::articles::right_answer(*exception, ending.as_deref(), article, gender));
        }
        _ => result.correct,
    };
    Some(if right { 3 } else { 1 })
}

/// Takes back the miss the player has just been shown: "No ha sido culpa
/// mía". The words it was held against are as they were before it, and it
/// counts in neither the accuracy nor the run of right answers. A match round
/// is forgiven the pairs that were missed; the others were answered.
///
/// Only the last round answered can be taken back, and only until the next
/// one is or the session ends. Asked again, it changes nothing more, so the
/// undo can be sent first and the `reason`, if the player gives one, after
/// it. A reason that says the question was unfair puts it in the list in
/// Ajustes.
pub fn round_undo(
    state: &AppState,
    session_id: i64,
    round_id: i64,
    reason: Option<UndoReason>,
) -> Result<RoundFeedback, String> {
    let mut sessions = state.sessions.locked();
    let too_late = || "Esta respuesta ya no se puede deshacer.".to_string();
    let session = sessions.get_mut(&session_id).ok_or_else(|| {
        let ended = state.finished.locked().iter().any(|(id, _)| *id == session_id);
        if ended { too_late() } else { session_gone() }
    })?;
    let mut user = state.user.locked();
    if session.progress != state.replaced.load(Ordering::SeqCst) {
        return Err(session_gone());
    }
    let mut miss = session.last_miss.take_if(|m| match_round_id(&session.rounds[m.index]) == round_id).ok_or_else(too_late)?;
    session.last_active = deck::now();
    let now = session.mark();
    let content = state.content.locked();
    let undone = db::in_transaction(&mut user, |tx| {
        if !miss.undone {
            undo_miss(tx, content.word_ids(), session, &miss)?;
        }
        match reason {
            Some(reason @ (UndoReason::AlsoRight | UndoReason::NotHeard)) if !miss.disputed => {
                let round_type = session.round_types.get(miss.index).copied().unwrap_or("choice");
                dispute(tx, reason, &session.rounds[miss.index], round_type, miss.given.as_deref())
            }
            _ => Ok(false),
        }
    });
    let result = match undone {
        Ok(disputed) => {
            miss.undone = true;
            miss.disputed |= disputed;
            Ok(no_feedback(session.combo))
        }
        Err(e) => {
            session.rewind(now);
            Err(db::user_error(&e))
        }
    };
    session.last_miss = Some(miss);
    result
}

/// The writes of `round_undo`, for use in its transaction.
fn undo_miss(tx: &Connection, live: &HashSet<i64>, session: &mut Session, miss: &Miss) -> rusqlite::Result<()> {
    let pairs = session.grades.get(miss.index) == Some(&Grades::Pairs);
    // the latest first, so that a card graded twice ends up as it began
    for graded in miss.graded.iter().rev() {
        if !pairs || graded.quality == 1 {
            deck::ungrade(tx, graded)?;
        }
    }
    // a match round with one slip counted as right, and still does
    if !miss.round_correct {
        tx.execute("DELETE FROM round_log WHERE id = ?1", [miss.log_id])?;
        session.forget_answer(&miss.before);
    }
    save_session_event(tx, live, session)
}

/// Keeps a question the player found unfair, without the audio: that is
/// large, and can be made again. True, because it is in the list now.
fn dispute(
    tx: &Connection,
    reason: UndoReason,
    round: &Round,
    round_type: &str,
    given: Option<&str>,
) -> rusqlite::Result<bool> {
    let failed = |e| rusqlite::Error::ToSqlConversionFailure(Box::new(e));
    let mut question = serde_json::to_value(round).map_err(failed)?;
    if let Some(fields) = question.as_object_mut() {
        fields.remove("audioBase64");
    }
    let reason = serde_json::to_value(reason).map_err(failed)?;
    tx.execute(
        "INSERT INTO disputed(ts, reason, round_type, question, given) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![deck::now() as i64, reason.as_str(), round_type, question.to_string(), given],
    )?;
    Ok(true)
}

/// The questions the player found unfair, newest first.
pub fn disputed_list(state: &AppState) -> Vec<Disputed> {
    let conn = state.user.locked();
    let mut stmt = conn
        .prepare("SELECT id, ts, reason, round_type, question, given FROM disputed ORDER BY id DESC")
        .unwrap();
    stmt.query_map([], |r| {
        Ok(Disputed {
            id: r.get(0)?,
            at: r.get(1)?,
            reason: r.get(2)?,
            round_type: r.get(3)?,
            question: serde_json::from_str(&r.get::<_, String>(4)?).unwrap_or_default(),
            given: r.get(5)?,
        })
    })
    .map(|rows| rows.filter_map(|r| r.ok()).collect())
    .unwrap_or_default()
}

/// Takes a question off the list, once it has been dealt with.
pub fn disputed_remove(state: &AppState, id: i64) -> Result<(), String> {
    let conn = state.user.locked();
    conn.execute("DELETE FROM disputed WHERE id = ?1", [id])
        .map(|_| ())
        .map_err(|e| db::user_error(&e))
}

/// Writes the session's running totals to its `events` row, creating the row
/// on the first answer, so XP and minutes count even if the session is never
/// finished (the app closed, or the player just walked away).
fn save_session_event(conn: &Connection, live: &HashSet<i64>, session: &mut Session) -> rusqlite::Result<()> {
    let kind_label = match session.kind {
        SessionKind::Sidecar => "sidecar",
        _ => "session",
    };
    let meta = serde_json::to_string(&EventMeta {
        words_known: deck::counts(conn, live).2,
        kind_label: kind_label.to_string(),
    })
    .unwrap_or_default();
    let now = deck::now();
    let duration_s = session.active_ms / 1000;
    match session.event_id {
        Some(id) => {
            conn.execute(
                "UPDATE events SET ts = ?1, xp = ?2, duration_s = ?3, meta = ?4 WHERE id = ?5",
                rusqlite::params![now as i64, session.xp, duration_s, meta, id],
            )?;
        }
        None => {
            conn.execute(
                "INSERT INTO events(ts, kind, xp, duration_s, meta) VALUES (?1, ?2, ?3, ?4, ?5)",
                rusqlite::params![now as i64, kind_label, session.xp, duration_s, meta],
            )?;
            session.event_id = Some(conn.last_insert_rowid());
        }
    }
    Ok(())
}

/// The row in `events` for something that is no session: a story read, a
/// mission said, a piece gone through.
fn save_event(tx: &Connection, live: &HashSet<i64>, kind: &str, xp: i64, duration_s: i64) -> rusqlite::Result<()> {
    let meta = serde_json::to_string(&EventMeta { words_known: deck::counts(tx, live).2, kind_label: kind.into() }).unwrap_or_default();
    tx.execute(
        "INSERT INTO events(ts, kind, xp, duration_s, meta) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![deck::now() as i64, kind, xp, duration_s, meta],
    )?;
    Ok(())
}

fn match_round_id(r: &Round) -> i64 {
    match r {
        Round::NewWord { id, .. }
        | Round::NewPhrase { id, .. }
        | Round::TrickyWord { id, .. }
        | Round::Article { id, .. }
        | Round::Choice { id, .. }
        | Round::Match { id, .. }
        | Round::Listen { id, .. }
        | Round::ListenType { id, .. }
        | Round::Build { id, .. }
        | Round::Cloze { id, .. }
        | Round::Conjugation { id, .. }
        | Round::Write { id, .. }
        | Round::Speak { id, .. }
        | Round::ReviewCard { id, .. } => *id,
    }
}

/// Ends a session: the badges it earned, the tense or the lesson it was for,
/// and the summary. All of that is saved or none of it, and then the session is
/// still there to be finished again. The screen asks again if it doesn't hear
/// back: a session that has ended has the same summary as the first time.
pub fn session_finish(state: &AppState, session_id: i64) -> Result<SessionSummary, String> {
    let mut sessions = state.sessions.locked();
    let Some(session) = sessions.get(&session_id) else {
        let finished = state.finished.locked();
        return finished.iter().find(|(id, _)| *id == session_id).map(|(_, summary)| summary.clone()).ok_or_else(session_gone);
    };
    let mut user = state.user.locked();
    if session.progress != state.replaced.load(Ordering::SeqCst) {
        return Err(session_gone());
    }
    let summary = {
        let content = state.content.locked();
        db::in_transaction(&mut user, |tx| finish(tx, &content, session)).map_err(|e| db::user_error(&e))?
    };
    // A session has its row in `events` from the first round the player got
    // through, an intro card included; one without was opened and left, and
    // there is nothing new to back up.
    let played = session.event_id.is_some();
    sessions.remove(&session_id);
    {
        let mut finished = state.finished.locked();
        finished.push((session_id, summary.clone()));
        let old = finished.len().saturating_sub(KEPT_SUMMARIES);
        finished.drain(..old);
    }
    drop(sessions);
    if played {
        state.keeper.back_up(&user);
    }
    Ok(summary)
}

/// The writes of `session_finish`, for use in its transaction, and what the
/// summary shows.
fn finish(tx: &Connection, content: &ContentDb, session: &Session) -> rusqlite::Result<SessionSummary> {
    let (stuck, situations) = match session.event_id {
        Some(_) => progress::stuck_since(tx, content, session.started),
        None => Default::default(),
    };
    let words_learned = deck::learned_count(tx, content.word_ids());
    let award = |id: &str| session::award_badge(tx, id);
    let mut badges = Vec::new();
    // Here and not on the first answer: the badge is for finishing, and this
    // is where the summary can show it. It takes an answer or a sentence said,
    // though: new words looked at and nothing more is a summary of nothing.
    if session.total_graded + session.spoken() > 0 && award("first-session")? {
        badges.push(session::find_badge("first-session"));
    }
    let sessions_total: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM events WHERE kind IN ('session','sidecar')",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    let minutes_total: i64 = tx
        .query_row("SELECT COALESCE(SUM(duration_s),0)/60 FROM events", [], |r| r.get(0))
        .unwrap_or(0);
    for (cond, id) in [
        (sessions_total >= 10, "ten-sessions"),
        (sessions_total >= 50, "fifty-sessions"),
        (words_learned >= 50, "words-50"),
        (words_learned >= 200, "words-200"),
        (words_learned >= 500, "words-500"),
        (words_learned >= 1000, "words-1000"),
        (minutes_total >= 60, "minutes-60"),
        (minutes_total >= 300, "minutes-300"),
        (minutes_total >= 900, "minutes-900"),
        (minutes_total >= 1800, "minutes-1800"),
    ] {
        if cond && award(id)? {
            badges.push(session::find_badge(id));
        }
    }
    // return-trip: played again after >= 7 days away
    let days_since: i64 = tx
        .query_row(
            &format!("SELECT MAX(ts) FROM events WHERE {PRACTICE} AND ts < (SELECT MAX(ts) FROM events)"),
            [],
            |r| r.get(0),
        )
        .map_or(0, day::since);
    if days_since >= 7 && award("return-trip")? {
        badges.push(session::find_badge("return-trip"));
    }
    // skill counters
    let conjugation_correct: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM round_log WHERE round_type='conjugation' AND correct=1",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if conjugation_correct >= 100 && award("conjugation-master")? {
        badges.push(session::find_badge("conjugation-master"));
    }
    let listening_correct: i64 = tx
        .query_row(
            "SELECT COUNT(*) FROM round_log WHERE round_type IN ('listen','listen_type') AND correct=1",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if listening_correct >= 200 && award("listener")? {
        badges.push(session::find_badge("listener"));
    }
    let sidecar_minutes: i64 = tx
        .query_row(
            "SELECT COALESCE(SUM(duration_s),0)/60 FROM events WHERE kind='sidecar'",
            [],
            |r| r.get(0),
        )
        .unwrap_or(0);
    if sidecar_minutes >= 60 && award("sidecar-hour")? {
        badges.push(session::find_badge("sidecar-hour"));
    }
    // the session's XP is already in the total; compare with where it started
    let total = total_xp(tx);
    let level_up = session::level_up(total - session.xp, total);
    let mut summary = session::session_summary(tx, session, level_up, badges)?;
    if let Some(tense) = session.check {
        summary.tense_check = Some(TenseCheck { key: tense.key.into(), passed: finish_check(tx, session, tense)? });
    }
    if let Some(lesson) = session.lesson {
        summary.lesson = finish_lesson(tx, session, lesson)?;
    }
    summary.stuck = stuck;
    summary.situations = situations;
    Ok(summary)
}

// --- progress ---

/// What the player can do by now, as far as their answers show it.
pub fn progress_get(state: &AppState) -> Progress {
    let conn = state.user.locked();
    let (level, _) = tilde_core::level_for_xp(total_xp(&conn));
    progress::progress(&conn, &state.content.locked(), level)
}

/// The words that have stuck, the longest first.
pub fn progress_words(state: &AppState) -> Vec<StuckWord> {
    let conn = state.user.locked();
    progress::stuck_words(&conn, &state.content.locked())
}

/// What the levels reached so far have brought.
pub fn gifts_list(state: &AppState) -> Vec<Gift> {
    let (level, _) = tilde_core::level_for_xp(total_xp(&state.user.locked()));
    gifts::up_to(level).to_vec()
}

// --- tenses ---

/// Opens the tense if the session, which was its check, was passed. One left
/// half-way is not.
fn finish_check(tx: &Connection, session: &Session, tense: &Tense) -> rusqlite::Result<bool> {
    let (correct, answered) = (session.correct, session.total_graded);
    if session.answered.len() < session.rounds.len() || !session::check_passed(correct, answered) {
        return Ok(false);
    }
    tenses::set_open(tx, tense, Some(correct as f64 / answered as f64))?;
    Ok(true)
}

fn tense(key: &str) -> Result<&'static Tense, String> {
    tenses::by_key(key).ok_or_else(|| format!("No existe el tiempo «{key}»."))
}

/// The verb tenses, in the order they open.
pub fn tenses_list(state: &AppState) -> TenseList {
    let conn = state.user.locked();
    let open = tenses::open(&conn);
    TenseList {
        words_met: deck::counts(&conn, state.content.locked().word_ids()).1,
        tenses: tenses::TENSES
            .iter()
            .map(|t| TenseInfo { key: t.key.into(), open: open.has(t), words: t.words })
            .collect(),
    }
}

/// Opens a tense because the player says so ("Abrir de todos modos"), or
/// closes it again. The present stays open.
pub fn tense_open(state: &AppState, key: String, open: bool) -> Result<TenseList, String> {
    let tense = tense(&key)?;
    {
        let conn = state.user.locked();
        let is_open = tenses::open(&conn).has(tense);
        let change = match (is_open, open) {
            (false, true) => tenses::set_open(&conn, tense, None),
            (true, false) => tenses::set_closed(&conn, tense),
            _ => Ok(()),
        };
        change.map_err(|e| db::user_error(&e))?;
    }
    Ok(tenses_list(state))
}

/// Starts the check of a tense ("Ya me lo sé"): a session of five questions
/// that `session_finish` opens the tense for, if they go well.
pub fn tense_check_start(state: &AppState, key: String) -> Result<SessionStart, String> {
    let tense = tense(&key)?;
    // to everything else it is a session like any other, and a short one
    Ok(begin(state, SessionKind::Quick, Some(tense), None, |conn, content| session::tense_check(content, conn, tense)))
}

// --- lessons ---

/// Notes that the lesson the session was the practice of is finished, however
/// it went. One left half-way is not.
fn finish_lesson(tx: &Connection, session: &Session, lesson: &Lesson) -> rusqlite::Result<Option<LessonDone>> {
    if session.answered.len() < session.rounds.len() {
        return Ok(None);
    }
    // of the answers that count: all of them may have been taken back
    let score = session.correct as f64 / session.total_graded.max(1) as f64;
    let opened = lessons::finish(tx, lesson, score)?;
    Ok(Some(LessonDone { id: lesson.id.clone(), opened: opened.map(|tense| tense.key.into()) }))
}

fn lesson(id: &str) -> Result<&'static Lesson, String> {
    lessons::by_id(id).ok_or_else(|| format!("No existe la lección «{id}»."))
}

/// The grammar lessons, in the order to take them in.
pub fn lessons_list(state: &AppState) -> Vec<LessonInfo> {
    let conn = state.user.locked();
    let content = state.content.locked();
    let finished = lessons::finished(&conn);
    let (index, met) = (content.reading(), deck::card_ids(&conn));
    let reads = session::Reads::new(&content, &index, &met, tenses::open(&conn));
    lessons::all()
        .iter()
        .map(|lesson| LessonInfo {
            id: lesson.id.clone(),
            title: lesson.title.clone(),
            finished: finished.contains(&lesson.id),
            questions: session::LESSON_ROUNDS as i64,
            readable: reads.count(lesson) as i64,
            opens: lesson.opens.map(|tense| tense.key.into()),
        })
        .collect()
}

/// A lesson to read.
pub fn lesson_get(_state: &AppState, id: String) -> Result<LessonText, String> {
    lesson(&id).map(|lesson| LessonText {
        id: lesson.id.clone(),
        title: lesson.title.clone(),
        parts: lesson.parts.clone(),
        questions: session::LESSON_ROUNDS as i64,
        authors: lesson.authors(),
    })
}

/// Starts the questions of a lesson: a session that `session_finish` notes
/// the lesson as finished for, and opens its tense, if it teaches one.
pub fn lesson_start(state: &AppState, id: String) -> Result<SessionStart, String> {
    let lesson = lesson(&id)?;
    Ok(begin(state, SessionKind::Quick, None, Some(lesson), |conn, content| session::lesson(content, conn, &state.tts, lesson)))
}

// --- stories ---

/// The mini stories, easiest first, with how much of each the player knows.
pub fn stories_list(state: &AppState) -> Vec<StoryInfo> {
    let conn = state.user.locked();
    let content = state.content.locked();
    let (met, open, finished) = (deck::card_ids(&conn), tenses::open(&conn), stories::finished(&conn));
    stories::all().iter().map(|story| story.info(&content, &met, open, finished.get(story.id).copied())).collect()
}

fn story(id: &str) -> Result<&'static stories::Story, String> {
    stories::by_id(id).ok_or_else(|| "No existe esa historia.".into())
}

pub fn story_get(state: &AppState, id: String) -> Result<Story, String> {
    let story = story(&id)?;
    let conn = state.user.locked();
    let content = state.content.locked();
    let ids = story.ids(&content);
    let finished = stories::finished(&conn).get(story.id).copied();
    Ok(Story {
        info: story.info(&content, &deck::card_ids(&conn), tenses::open(&conn), finished),
        paragraphs: story.text(&ids),
        words: ids.values().filter_map(|id| content.word(*id)).map(|w| hit(&conn, &content, &w)).collect(),
        questions: story.questions.clone(),
        audio_available: state.tts.available(),
    })
}

/// The player got to the end of a story, with so many of its questions
/// answered right at once. It counts as time and XP, and grades no word: to
/// follow a story says little about any one word in it.
pub fn story_finish(state: &AppState, id: String, correct: usize, duration_ms: i64) -> Result<StoryDone, String> {
    let story = story(&id)?;
    let questions = story.questions.len();
    let correct = correct.min(questions);
    let xp = story.xp(correct);
    let mut conn = state.user.locked();
    let content = state.content.locked();
    let now = deck::now() as i64;
    let level_up = db::in_transaction(&mut conn, |tx| {
        let before = total_xp(tx);
        tx.execute(
            "INSERT INTO finished(kind, id, ts, score) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![stories::KIND, story.id, now, correct as f64 / questions as f64],
        )?;
        save_event(tx, content.word_ids(), stories::KIND, xp, duration_ms.clamp(0, stories::MS_CAP) / 1000)?;
        Ok(session::level_up(before, total_xp(tx)))
    })
    .map_err(|e| db::user_error(&e))?;
    state.keeper.back_up(&conn);
    Ok(StoryDone { xp, level_up })
}

// --- Spanish in real life ---

/// The missions, the one to show now, and what the player has said so far.
pub fn missions_get(state: &AppState) -> Missions {
    let conn = state.user.locked();
    let met = deck::counts(&conn, state.content.locked().word_ids()).1;
    let player = missions::Player::load(&conn, met);
    let now = player.now(&conn);
    // Not to a player who has only just arrived, nor one they aren't ready for.
    let played = |conn: &Connection| conn.query_row(&format!("SELECT EXISTS(SELECT 1 FROM events WHERE {PRACTICE})"), [], |r| r.get(0));
    let good = now.is_some_and(|m| m.level <= met);
    let propose = good && settings(&conn).missions_enabled && player.is_time(&conn) && played(&conn).unwrap_or(false);
    Missions {
        missions: missions::all().iter().map(|m| player.info(m)).collect(),
        now: now.map(|m| m.id.into()),
        propose,
        places_off: missions::places_off(&conn),
        said: missions::diary(&conn),
        audio_available: state.tts.available(),
    }
}

fn mission(id: &str) -> Result<&'static missions::Mission, String> {
    missions::by_id(id).ok_or_else(|| "No existe esa misión.".into())
}

/// What decides on missions asks this: `change` is handed the player's
/// progress, and who they are. Answers with the missions as they are then.
fn change_missions(state: &AppState, change: impl FnOnce(&Connection, &missions::Player) -> rusqlite::Result<()>) -> Result<Missions, String> {
    {
        let mut conn = state.user.locked();
        let met = deck::counts(&conn, state.content.locked().word_ids()).1;
        let player = missions::Player::load(&conn, met);
        db::in_transaction(&mut conn, |tx| change(tx, &player)).map_err(|e| db::user_error(&e))?;
    }
    Ok(missions_get(state))
}

/// Shows this mission from now on; without one, another than now ("Otra").
pub fn mission_pick(state: &AppState, id: Option<String>) -> Result<Missions, String> {
    let picked = id.as_deref().map(mission).transpose()?;
    change_missions(state, |tx, player| match picked {
        Some(mission) => missions::pick(tx, mission),
        None => missions::next(tx, player),
    })
}

/// "Ahora no": Home says nothing about missions for a week.
pub fn missions_rest(state: &AppState) -> Result<Missions, String> {
    change_missions(state, |tx, player| missions::rest(tx, player, deck::now() as i64))
}

/// The places the player wants no missions for.
pub fn missions_places(state: &AppState, off: Vec<String>) -> Result<Missions, String> {
    change_missions(state, |tx, _| missions::set_places_off(tx, &off))
}

/// The player has said it. How it went is theirs to judge, and earns the
/// same whatever they say.
pub fn mission_done(state: &AppState, id: String, how: String) -> Result<LifeDone, String> {
    let mission = mission(&id)?;
    if !missions::HOW.contains(&how.as_str()) {
        return Err("No entiendo cómo ha ido.".into());
    }
    life_done(state, missions::KIND, missions::XP, 0, |tx| {
        missions::say(tx, mission, &how, deck::now() as i64)?;
        let said: i64 = tx.query_row("SELECT COUNT(*) FROM said", [], |r| r.get(0))?;
        Ok(if said >= 10 { vec!["first-mission", "missions-10"] } else { vec!["first-mission"] })
    })
}

/// Writes down something about what was said; an empty note takes it away.
pub fn said_note(state: &AppState, id: i64, note: String) -> Result<(), String> {
    let note: String = note.trim().chars().take(missions::LONGEST_NOTE).collect();
    let conn = state.user.locked();
    conn.execute("UPDATE said SET note = NULLIF(?2, '') WHERE id = ?1", rusqlite::params![id, note])
        .map(|_| ())
        .map_err(|e| db::user_error(&e))
}

/// Takes it out of the diary. What it earned stays earned.
pub fn said_remove(state: &AppState, id: i64) -> Result<(), String> {
    let conn = state.user.locked();
    conn.execute("DELETE FROM said WHERE id = ?1", [id]).map(|_| ()).map_err(|e| db::user_error(&e))
}

/// Saves something done away from the screen: what `work` writes, its XP and
/// time, and the badges that `work` says are due.
fn life_done(
    state: &AppState,
    kind: &str,
    xp: i64,
    duration_s: i64,
    work: impl FnOnce(&Connection) -> rusqlite::Result<Vec<&'static str>>,
) -> Result<LifeDone, String> {
    let mut conn = state.user.locked();
    let content = state.content.locked();
    let done = db::in_transaction(&mut conn, |tx| {
        let before = total_xp(tx);
        let mut new_badges = Vec::new();
        for id in work(tx)? {
            if session::award_badge(tx, id)? {
                new_badges.push(session::find_badge(id));
            }
        }
        save_event(tx, content.word_ids(), kind, xp, duration_s)?;
        Ok(LifeDone { xp, level_up: session::level_up(before, total_xp(tx)), new_badges })
    })
    .map_err(|e| db::user_error(&e))?;
    state.keeper.back_up(&conn);
    Ok(done)
}

/// The party pieces, the player's own first.
pub fn pieces_list(state: &AppState) -> Vec<Piece> {
    pieces::list(&state.user.locked())
}

/// Keeps a piece the player wrote: a new one, or in place of the one with
/// this `id`. One of Tilde's is never changed; what they make of it is new.
pub fn piece_save(state: &AppState, id: Option<String>, title: String, lines: Vec<PieceLine>) -> Result<Piece, String> {
    let (title, lines) = pieces::tidy(&title, lines)?;
    let conn = state.user.locked();
    let number = id.as_deref().and_then(pieces::own_number);
    let saved = pieces::save(&conn, number, &title, &lines, deck::now() as i64).map_err(|e| db::user_error(&e))?;
    saved.and_then(|id| pieces::by_id(&conn, &id)).ok_or_else(no_piece)
}

fn no_piece() -> String {
    "No existe ese texto.".into()
}

/// Deletes a piece the player wrote. Tilde's own can't be.
pub fn piece_delete(state: &AppState, id: String) -> Result<(), String> {
    let number = pieces::own_number(&id).ok_or_else(no_piece)?;
    pieces::delete(&state.user.locked(), number).map_err(|e| db::user_error(&e))
}

/// The player went through a piece from the first line to the last, with so
/// much of the text on the screen (`Piece::least_help`).
pub fn piece_rehearsed(state: &AppState, id: String, help: i64, duration_ms: i64) -> Result<LifeDone, String> {
    let score = help.clamp(0, pieces::HELP_LEVELS - 1) as f64 / (pieces::HELP_LEVELS - 1) as f64;
    let seconds = duration_ms.clamp(0, pieces::MS_CAP) / 1000;
    piece_done(state, id, pieces::REHEARSED, pieces::REHEARSAL_XP, seconds, Some(score), vec![])
}

/// They performed it in front of somebody.
pub fn piece_performed(state: &AppState, id: String) -> Result<LifeDone, String> {
    piece_done(state, id, pieces::PERFORMED, pieces::PERFORMANCE_XP, 0, None, vec!["performer"])
}

fn piece_done(
    state: &AppState,
    id: String,
    kind: &str,
    xp: i64,
    seconds: i64,
    score: Option<f64>,
    badges: Vec<&'static str>,
) -> Result<LifeDone, String> {
    let piece = pieces::by_id(&state.user.locked(), &id).ok_or_else(no_piece)?;
    life_done(state, pieces::KIND, xp, seconds, |tx| {
        tx.execute(
            "INSERT INTO finished(kind, id, ts, score) VALUES (?1, ?2, ?3, ?4)",
            rusqlite::params![kind, piece.id, deck::now() as i64, score],
        )?;
        Ok(badges)
    })
}

// --- placement ---

pub fn placement_status(state: &AppState) -> Option<PlacementResult> {
    let conn = state.user.locked();
    db::get_setting(&conn, "placement")
        .and_then(|v| serde_json::from_str(&v).ok())
}

pub fn placement_start(state: &AppState) -> PlacementQuiz {
    let content = state.content.locked();
    session::placement_quiz(&content)
}

/// `again`: the player has asked to take the quiz another time.
pub fn placement_submit(
    state: &AppState,
    answers: Vec<PlacementAnswer>,
    again: bool,
) -> Result<PlacementResult, String> {
    let mut conn = state.user.locked();
    let content = state.content.locked();
    db::in_transaction(&mut conn, |tx| {
        // Otherwise it happens once: sent a second time (another click, a stale
        // page), it answers as it did then and marks nothing more.
        let done: Option<PlacementResult> = db::get_setting(tx, "placement").and_then(|v| serde_json::from_str(&v).ok());
        if let (Some(result), false) = (&done, again) {
            return Ok(result.clone());
        }
        let result = session::placement_result(tx, &content, &answers, done.as_ref())?;
        db::set_setting(tx, "placement", &serde_json::to_string(&result).unwrap())?;
        Ok(result)
    })
    .map_err(|e| db::user_error(&e))
}

// --- words ---

/// Whether the dictionary has this word. Commands that are handed a word id
/// do nothing for one it hasn't. The content lock is let go before this
/// returns: a caller that goes on to lock `user` must not hold it (the order
/// is user, then content).
fn in_content(state: &AppState, word_id: i64) -> bool {
    state.content.locked().has_word(word_id)
}

fn hit(conn: &Connection, content: &ContentDb, w: &tilde_core::types::WordCard) -> WordHit {
    let in_deck = conn
        .query_row("SELECT EXISTS(SELECT 1 FROM cards WHERE word_id = ?1)", [w.word_id], |r| r.get(0))
        .unwrap_or(false);
    session::to_hit(w, deck::is_known(conn, w.word_id), in_deck, own::has_word(conn, w.word_id), content.is_adult(w.word_id))
}

pub fn word_search(state: &AppState, query: String, limit: i64) -> Vec<WordHit> {
    let words = state.content.locked().search(&query, limit);
    let conn = state.user.locked();
    let content = state.content.locked();
    words.iter().map(|w| hit(&conn, &content, w)).collect()
}

/// How many of a word's set phrases its card lists. "Hacer" and "dar" are in
/// some thirty each; the commonest of them are enough to read.
const MOST_PHRASES: usize = 8;

/// The set phrases a search in Explorar finds, beside the words.
pub fn phrase_search(state: &AppState, query: String, limit: i64) -> Vec<Phrase> {
    state.content.locked().search_phrases(&query, limit.max(0) as usize)
}

pub fn word_detail(state: &AppState, word_id: i64) -> Option<WordDetail> {
    let w = state.content.locked().word(word_id)?;
    let conn = state.user.locked();
    let card = conn
        .query_row(
            "SELECT state, due_ts, reps, lapses, stability FROM cards WHERE word_id = ?1",
            [word_id],
            |r| {
                let due: f64 = r.get(1)?;
                Ok(CardStateInfo {
                    state: match r.get::<_, i64>(0)? {
                        1 => "learning".to_string(),
                        2 => "review".to_string(),
                        _ => "new".to_string(),
                    },
                    due_in_days: match day::until(due) {
                        0 => ((due - deck::now()) / 86400.0).max(0.0),
                        days => days as f64,
                    },
                    reps: r.get(2)?,
                    lapses: r.get(3)?,
                    strength: (r.get::<_, f32>(4)? / 100.0).clamp(0.0, 1.0),
                })
            },
        )
        .ok();
    let conjugations = {
        let rows = state.content.locked().conjugations(word_id);
        (!rows.is_empty()).then_some(rows)
    };
    let content = state.content.locked();
    let sentences = content
        .sentences_for_word(word_id, 6)
        .into_iter()
        .map(|s| ExSentence {
            id: s.id,
            es: s.es,
            en: s.en,
            mined: false,
            credit: s.credit,
        })
        .collect();
    Some(WordDetail {
        word: hit(&conn, &content, &w),
        adult_note: adults::note_on(&content, &w),
        audio_available: state.tts.available(),
        card,
        conjugations,
        sentences,
        synonyms: content.synonyms(word_id),
        phrases: content.phrases_of(word_id, MOST_PHRASES),
    })
}

pub fn word_mark_known(state: &AppState, word_id: i64) -> Result<(), String> {
    if !in_content(state, word_id) {
        return Ok(());
    }
    let conn = state.user.locked();
    deck::mark_known(&conn, word_id).map_err(|e| db::user_error(&e))
}

pub fn word_reset(state: &AppState, word_id: i64) -> Result<(), String> {
    // The card of a word that left the dictionary is dormant, not rubbish: it
    // works again if the word comes back, so it isn't deleted by id either.
    if !in_content(state, word_id) {
        return Ok(());
    }
    let mut conn = state.user.locked();
    db::in_transaction(&mut conn, |tx| {
        deck::reset(tx, word_id)?;
        deck::reset(tx, session::articles::subject(word_id))
    })
    .map_err(|e| db::user_error(&e))
}

// --- what the player heard and typed in ---

fn own_word(conn: &Connection, content: &ContentDb, own: own::Own) -> OwnWord {
    let card = deck::load(conn, &own.subject()).unwrap_or_default();
    OwnWord {
        id: own.id,
        state: own.state(card.as_ref()),
        adult: own.is_adult(content),
        word: own.word_id.and_then(|id| content.word(id)).map(|w| hit(conn, content, &w)),
        added_at: own.added_ts as i64,
        es: own.es,
        en: own.en,
    }
}

/// What the player typed in, the latest first.
pub fn own_list(state: &AppState) -> Vec<OwnWord> {
    let conn = state.user.locked();
    let content = state.content.locked();
    let mut all = own::list(&conn);
    // without its word there is nothing to show; it comes back with it
    all.retain(|own| own.word_id.is_none_or(|word| content.has_word(word)));
    all.into_iter().map(|own| own_word(&conn, &content, own)).collect()
}

/// What Tilde makes of something the player heard. It changes nothing.
pub fn own_lookup(state: &AppState, text: String) -> OwnLookup {
    let text = own::tidy(&text);
    let found = own::look_up(&state.content.locked(), &text);
    let conn = state.user.locked();
    let content = state.content.locked();
    let hits = |words: Vec<tilde_core::types::WordCard>| words.iter().map(|w| hit(&conn, &content, w)).collect::<Vec<_>>();
    let mut parts = hits(found.parts);
    parts.retain(|part| !part.in_deck);
    OwnLookup { text, words: hits(found.words), exact: found.exact, phrases: found.phrases, parts, meaning: found.meaning }
}

/// Runs `add`, which gives the row of what it added, and says what came of it.
fn own_add(state: &AppState, add: impl FnOnce(&Connection, &ContentDb) -> rusqlite::Result<i64>) -> Result<OwnAdded, String> {
    let mut conn = state.user.locked();
    let content = state.content.locked();
    let (own, first) = db::in_transaction(&mut conn, |tx| {
        let id = add(tx, &content)?;
        let own = own::get(tx, id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)?;
        Ok((own, session::award_badge(tx, "own-first")?))
    })
    .map_err(|e| db::user_error(&e))?;
    let new_badges = first.then(|| session::find_badge("own-first")).into_iter().collect();
    Ok(OwnAdded { word: own_word(&conn, &content, own), new_badges })
}

/// Puts a word of the dictionary on the player's list and in their deck.
/// `heard` is what they typed, if that isn't the word itself. A word that is
/// there already is shown to them again.
pub fn own_add_word(state: &AppState, word_id: i64, heard: Option<String>) -> Result<OwnAdded, String> {
    let word = state.content.locked().word(word_id).ok_or("Esa palabra ya no está en el diccionario.")?;
    let heard = heard.map(|text| own::tidy(&text)).filter(|text| !text.is_empty());
    own_add(state, |tx, _| own::add_word(tx, &word, heard.as_deref()))
}

/// Puts a text of the player's own on their list, with what they say it
/// means. Without a meaning it is a note: it is asked about once it has one.
pub fn own_add_text(state: &AppState, es: String, en: Option<String>) -> Result<OwnAdded, String> {
    let (es, en) = own_text(&es, en)?;
    own_add(state, |tx, content| {
        // one that the dictionary has goes by the dictionary's spelling
        let es = own::set_phrase(content, &es).map_or(es, |phrase| phrase.es);
        own::add_text(tx, &es, en.as_deref())
    })
}

/// Corrects a text of the player's own, or what it means.
pub fn own_edit_text(state: &AppState, id: i64, es: String, en: Option<String>) -> Result<OwnWord, String> {
    let (es, en) = own_text(&es, en)?;
    let mut conn = state.user.locked();
    let content = state.content.locked();
    let own = own::get(&conn, id).map_err(|e| db::user_error(&e))?.filter(|own| own.word_id.is_none());
    let own = own.ok_or("Eso ya no está en tu lista.")?;
    if own::text_like(&conn, &es).is_some_and(|other| other.id != id) {
        return Err("Eso ya está en tu lista.".into());
    }
    let edited = db::in_transaction(&mut conn, |tx| {
        own::edit_text(tx, &own, &es, en.as_deref())?;
        own::get(tx, id)?.ok_or(rusqlite::Error::QueryReturnedNoRows)
    });
    edited.map(|own| own_word(&conn, &content, own)).map_err(|e| db::user_error(&e))
}

fn own_text(es: &str, en: Option<String>) -> Result<(String, Option<String>), String> {
    let es = own::tidy(es);
    if !es.chars().any(char::is_alphabetic) {
        return Err("Escribe primero lo que has oído.".into());
    }
    Ok((es, en.map(|en| own::tidy(&en)).filter(|en| !en.is_empty())))
}

/// Takes something off the player's list. What they have learned of it stays:
/// a word they were asked about is still in their deck.
pub fn own_remove(state: &AppState, id: i64) -> Result<(), String> {
    let mut conn = state.user.locked();
    db::in_transaction(&mut conn, |tx| match own::get(tx, id)? {
        Some(own) => own::remove(tx, &own),
        None => Ok(()),
    })
    .map_err(|e| db::user_error(&e))
}

// --- topics ---

fn topic_info(topic: &topics::Topic, met: &HashSet<i64>) -> TopicInfo {
    TopicInfo {
        key: topic.key.clone(),
        icon: topic.icon.clone(),
        title: topic.title.clone(),
        own: topic.own,
        on: topic.on,
        total: topic.words.len(),
        met: topic.words.iter().filter(|word| met.contains(&word.word_id)).count(),
    }
}

fn topics_now(conn: &Connection, content: &ContentDb) -> Topics {
    let choice = topics::Choice::read(conn);
    let met = deck::card_ids(conn);
    let topics = topics::read(content, &choice, |_| true).iter().map(|topic| topic_info(topic, &met)).collect();
    Topics { topics, share: choice.share }
}

/// The topics there are, and which ones the player has on.
pub fn topics_list(state: &AppState) -> Topics {
    let conn = state.user.locked();
    topics_now(&conn, &state.content.locked())
}

/// Has these topics on, and no others: several, one, or none. `share` is how
/// many of the new words come from them. What was learned stays as it is.
pub fn topics_choose(state: &AppState, on: Vec<String>, share: TopicShare) -> Result<Topics, String> {
    let conn = state.user.locked();
    let mut choice = topics::Choice::read(&conn);
    choice.switch(on, share);
    choice.save(&conn).map_err(|e| db::user_error(&e))?;
    Ok(topics_now(&conn, &state.content.locked()))
}

/// A topic with its words.
pub fn topic_get(state: &AppState, key: String) -> Result<TopicDetail, String> {
    let conn = state.user.locked();
    let content = state.content.locked();
    let topic = topics::read(&content, &topics::Choice::read(&conn), |k| k == key).into_iter().next().ok_or(NO_TOPIC)?;
    let met = deck::card_ids(&conn);
    let hits = |words: &[WordCard]| words.iter().map(|word| hit(&conn, &content, word)).collect();
    Ok(TopicDetail { topic: topic_info(&topic, &met), words: hits(&topic.words), left_out: hits(&topic.left_out) })
}

const NO_TOPIC: &str = "Ese tema ya no existe.";

/// Changes the player's choice about the topic `key`, if there is one.
fn change_topic(state: &AppState, key: &str, change: impl FnOnce(&mut topics::Choice)) -> Result<(), String> {
    let conn = state.user.locked();
    let mut choice = topics::Choice::read(&conn);
    if !choice.has(key) {
        return Err(NO_TOPIC.into());
    }
    change(&mut choice);
    choice.save(&conn).map_err(|e| db::user_error(&e))
}

/// Puts a word in a topic, or takes it out of it.
pub fn topic_set_word(state: &AppState, key: String, word_id: i64, belongs: bool) -> Result<TopicDetail, String> {
    if belongs && !in_content(state, word_id) {
        return Err("Esa palabra ya no está en el diccionario.".into());
    }
    change_topic(state, &key, |choice| choice.set_word(&key, word_id, belongs))?;
    topic_get(state, key)
}

/// Makes a topic of the player's own, with no words yet. It is on.
pub fn topic_create(state: &AppState, name: String, icon: String) -> Result<TopicDetail, String> {
    let name = topics::tidy_name(&name).ok_or("Ponle un nombre.")?;
    let key = {
        let conn = state.user.locked();
        let mut choice = topics::Choice::read(&conn);
        let key = choice.create(&name, &icon);
        choice.save(&conn).map_err(|e| db::user_error(&e))?;
        key
    };
    topic_get(state, key)
}

/// Gives a topic of the player's own another name and icon.
pub fn topic_rename(state: &AppState, key: String, name: String, icon: String) -> Result<TopicDetail, String> {
    let name = topics::tidy_name(&name).ok_or("Ponle un nombre.")?;
    change_topic(state, &key, |choice| choice.rename(&key, &name, &icon))?;
    topic_get(state, key)
}

/// Deletes a topic of the player's own. Its words stay in their deck.
pub fn topic_delete(state: &AppState, key: String) -> Result<(), String> {
    change_topic(state, &key, |choice| choice.delete(&key))
}

// --- tts ---

pub fn tts_speak(state: &AppState, text: String) -> Option<String> {
    let pace = pace(&state.user.locked());
    state.tts.speak(&text, pace)
}

pub fn tts_info(state: &AppState) -> TtsInfo {
    TtsInfo {
        engine: state.tts.engine().into(),
        voice: state.tts.voice().into(),
    }
}

// --- speech recognition ---

/// Whether Tilde can listen to what the player says. If so it gets ready to.
pub fn hearing_wake(state: &AppState) -> bool {
    state.hearing.wake()
}

/// Which words of `text` were understood in a recording of it, a wav in
/// base64. `None` if it couldn't be listened to. Nothing of it is kept, and
/// nothing depends on it: it is for the player to look at.
pub fn hearing_listen(state: &AppState, text: String, recording: String) -> Option<Vec<SaidWord>> {
    let wav = base64::engine::general_purpose::STANDARD.decode(recording).ok()?;
    let listens = state.hearing.hear(&hearing::Recording::from_wav(&wav)?)?;
    Some(said::understood(&text, &listens))
}

/// Attribution for the bundled word data (its licenses require it in-app).
pub fn content_credits(state: &AppState) -> String {
    state.content.locked().meta("sources").unwrap_or_default()
}

// --- sentence mining ---

pub fn srt_import(state: &AppState, title: String, text: String) -> Result<ImportReport, String> {
    let lines = tilde_core::srt::parse_subtitles(&text);
    let sentences = tilde_core::srt::lines_to_sentences(&lines);

    let matcher = state.content.locked().form_index();
    let mut conn = state.user.locked();

    let mut added = 0i64;
    let mut recognised = 0i64;
    let mut word_freq: HashMap<i64, i64> = HashMap::new();
    // sentences already mined, from this file or any earlier import, however
    // they were punctuated there
    let mut seen: HashSet<String> = conn
        .prepare("SELECT es FROM mined")
        .and_then(|mut stmt| {
            stmt.query_map([], |r| r.get::<_, String>(0))
                .map(|rows| rows.filter_map(|r| r.ok()).map(|es| tilde_core::srt::sentence_key(&es)).collect())
        })
        .unwrap_or_default();
    // The whole file or none of it: a write that fails part-way must not
    // leave some sentences in, or a sentence without its words.
    db::in_transaction(&mut conn, |tx| {
        for s in &sentences {
            let m = tilde_core::srt::match_sentence(&s.text, &matcher);
            if m.coverage < 0.35 {
                continue;
            }
            recognised += 1;
            if !seen.insert(tilde_core::srt::sentence_key(&s.text)) {
                continue;
            }
            tx.execute(
                "INSERT INTO mined(es, en, source, created_at, in_deck) VALUES (?1, NULL, ?2, ?3, 0)",
                rusqlite::params![s.text, title, deck::now() as i64],
            )?;
            let mid = tx.last_insert_rowid();
            added += 1;
            for mw in &m.words {
                for wid in &mw.word_ids {
                    *word_freq.entry(*wid).or_insert(0) += 1;
                    tx.execute(
                        "INSERT OR IGNORE INTO mined_words(mined_id, word_id) VALUES (?1, ?2)",
                        rusqlite::params![mid, wid],
                    )?;
                }
            }
        }

        // badges earned here are surfaced on the next profile refresh
        if added > 0 {
            session::award_badge(tx, "first-mined")?;
        }
        let mined_count: i64 = tx
            .query_row("SELECT COUNT(*) FROM mined", [], |r| r.get(0))
            .unwrap_or(0);
        if mined_count >= 50 {
            session::award_badge(tx, "mined-50")?;
        }
        Ok(())
    })
    .map_err(|e| db::user_error(&e))?;
    drop(conn);

    let mut top: Vec<(i64, i64)> = word_freq.into_iter().collect();
    top.sort_by_key(|(_, c)| std::cmp::Reverse(*c));
    let top_words: Vec<WordHit> = {
        let conn = state.user.locked();
        let content = state.content.locked();
        top.iter().take(10).filter_map(|(wid, _)| content.word(*wid)).map(|w| hit(&conn, &content, &w)).collect()
    };

    Ok(ImportReport {
        file_title: title,
        sentences_found: sentences.len() as i64,
        sentences_recognised: recognised,
        sentences_added: added,
        words_matched: top.len() as i64,
        top_words,
    })
}

/// One page of the mined sentences, newest first: the ones below `before_id`
/// (the last id of the page before), or the newest when there is none. Paged
/// by id, not by offset, so an import between two pages shifts nothing.
fn mined_page(conn: &Connection, before_id: Option<i64>, limit: Option<i64>) -> tilde_core::types::SentencePage {
    let limit = limit.unwrap_or(100).clamp(1, 500);
    let mut stmt = conn
        .prepare(
            "SELECT id, es, en, source, created_at, in_deck FROM mined
             WHERE (?1 IS NULL OR id < ?1) ORDER BY id DESC LIMIT ?2",
        )
        .unwrap();
    let sentences = stmt
        .query_map(rusqlite::params![before_id, limit], |r| {
            Ok(MinedSentence {
                id: r.get(0)?,
                es: r.get(1)?,
                en: r.get(2)?,
                source: r.get(3)?,
                created_at: r.get(4)?,
                in_deck: r.get::<_, i64>(5)? == 1,
            })
        })
        .map(|rows| rows.filter_map(|r| r.ok()).collect())
        .unwrap_or_default();
    let total = conn
        .query_row("SELECT COUNT(*) FROM mined", [], |r| r.get(0))
        .unwrap_or(0);
    tilde_core::types::SentencePage { sentences, total }
}

pub fn sentences_list(
    state: &AppState,
    before_id: Option<i64>,
    limit: Option<i64>,
) -> tilde_core::types::SentencePage {
    mined_page(&state.user.locked(), before_id, limit)
}

pub fn sentence_add_to_deck(state: &AppState, id: i64) -> Result<(), String> {
    // The sentence is matched again, as an import would match it today,
    // rather than read back from `mined_words`. What was stored at import
    // may be from an older Tilde, which linked a form to every word it could
    // belong to ("niños" to "niña" too), or from an older dictionary with
    // words that have since left it; neither should become a card now.
    //
    // Matching takes the form index, and building it keeps the dictionary
    // from every other command for a moment. So the sentence is read first:
    // one that is no longer there has no words to add. Each lock is let go
    // before the next is taken.
    let stored = state
        .user
        .locked()
        .query_row("SELECT es FROM mined WHERE id = ?1", [id], |r| r.get::<_, String>(0));
    let es = match stored {
        Ok(es) => es,
        Err(rusqlite::Error::QueryReturnedNoRows) => return Ok(()),
        Err(e) => return Err(db::user_error(&e)),
    };
    let matcher = state.content.locked().form_index();
    let said: Vec<i64> = tilde_core::srt::match_sentence(&es, &matcher)
        .words
        .into_iter()
        .flat_map(|w| w.word_ids)
        .collect();
    let mut conn = state.user.locked();
    db::in_transaction(&mut conn, |tx| add_sentence_words(tx, id, &es, &said))
        .map_err(|e| db::user_error(&e))
}

/// Marks mined sentence `id` as added to the deck and gives each of
/// `word_ids`, the words matched in its text `es`, a card. For use in a
/// transaction. The progress was not locked while the text was matched: if
/// the sentence under this id no longer reads `es` (it was deleted, or a
/// backup with other sentences was restored), nothing is done.
fn add_sentence_words(tx: &Connection, id: i64, es: &str, word_ids: &[i64]) -> rusqlite::Result<()> {
    if tx.execute("UPDATE mined SET in_deck = 1 WHERE id = ?1 AND es = ?2", rusqlite::params![id, es])? == 0 {
        return Ok(());
    }
    for wid in word_ids {
        deck::introduce(tx, *wid)?;
    }
    Ok(())
}

// --- stats ---

/// One point per day where the player is (the day's last count), labelled
/// YYYY-MM-DD so points from different years never share a label. `rows` are
/// `(ts, words known)`, oldest first.
fn words_by_day(rows: &[(i64, i64)], tz: &TimeZone) -> Vec<SeriesPoint> {
    let mut days: Vec<(jiff::civil::Date, i64)> = Vec::new();
    for &(ts, words) in rows {
        let day = day::of(ts as f64, tz);
        match days.last_mut() {
            // `<=`, not `==`: where the clocks are put back across the hour
            // that a day starts at, a later moment has the earlier date. It
            // joins the day already open, so the dates only ever go forward.
            Some(last) if day <= last.0 => last.1 = words,
            _ => days.push((day, words)),
        }
    }
    days.into_iter()
        .map(|(day, words)| SeriesPoint {
            label: day.to_string(),
            value: words as f64,
        })
        .collect()
}

pub fn stats_get(state: &AppState) -> StatsData {
    let conn = state.user.locked();
    let weeks: Vec<(f64, f64, i64)> = {
        let mut stmt = conn
            .prepare(&format!("SELECT ts, duration_s, xp FROM events WHERE {PRACTICE}"))
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get::<_, i64>(1)? as f64, r.get(2)?)))
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    };
    let mut buckets: HashMap<i64, (f64, i64)> = HashMap::new();
    for (ts, dur, xp) in weeks {
        let week_bucket = day::since(ts) / 7;
        let e = buckets.entry(week_bucket).or_insert((0.0, 0));
        e.0 += dur / 60.0;
        e.1 += xp;
    }
    // oldest week first, so the charts read left to right up to "now"
    let mut minutes_per_week = Vec::new();
    let mut xp_per_week = Vec::new();
    for w in (0..8).rev() {
        let (mins, xp) = buckets.get(&w).copied().unwrap_or((0.0, 0));
        let label = if w == 0 { "ahora".to_string() } else { format!("-{w} sem") };
        minutes_per_week.push(SeriesPoint {
            label: label.clone(),
            value: mins.round(),
        });
        xp_per_week.push(SeriesPoint {
            label,
            value: xp as f64,
        });
    }

    let cumulative: Vec<(i64, i64)> = {
        let mut stmt = conn
            .prepare("SELECT ts, meta FROM events ORDER BY ts")
            .unwrap();
        stmt.query_map([], |r| {
            let ts: i64 = r.get(0)?;
            let meta: String = r.get(1)?;
            Ok((ts, meta))
        })
        .map(|rows| {
            rows.filter_map(|r| r.ok())
                .filter_map(|(ts, meta)| {
                    serde_json::from_str::<EventMeta>(&meta)
                        .ok()
                        .map(|m| (ts, m.words_known))
                })
                .collect()
        })
        .unwrap_or_default()
    };
    let cumulative_words = words_by_day(&cumulative, &TimeZone::system());

    // NULL with no graded round yet: that is "nothing to say", not 0%
    let accuracy_all_time: Option<f32> = conn
        .query_row(
            &format!("SELECT AVG(correct) FROM round_log WHERE {}", session::answered_sql()),
            [],
            |r| r.get(0),
        )
        .unwrap_or(None);
    let mut game_mix: Vec<(String, i64)> = {
        let mut stmt = conn
            .prepare(&format!(
                "SELECT round_type, COUNT(*) FROM round_log WHERE {}
                 GROUP BY round_type ORDER BY COUNT(*) DESC",
                session::answered_sql()
            ))
            .unwrap();
        stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    };
    game_mix.truncate(6);
    let game_mix: Vec<SeriesPoint> = game_mix
        .into_iter()
        .map(|(label, value)| SeriesPoint {
            label,
            value: value as f64,
        })
        .collect();

    StatsData {
        minutes_per_week,
        xp_per_week,
        cumulative_words,
        accuracy_all_time,
        game_mix,
    }
}

// --- settings / badges / backup ---

pub fn settings_get(state: &AppState) -> Settings {
    settings(&state.user.locked())
}

/// Returns the settings as stored, which is what the form should show.
pub fn settings_set(state: &AppState, settings: Settings) -> Result<Settings, String> {
    let mut conn = state.user.locked();
    let pace = serde_json::to_string(&settings.speech_pace).map_err(|e| e.to_string())?;
    db::in_transaction(&mut conn, |tx| {
        db::set_setting(tx, "definition_lang", &settings.definition_lang)?;
        db::set_setting(tx, "session_length", &settings.session_length)?;
        db::set_setting(tx, "sound_enabled", if settings.sound_enabled { "1" } else { "0" })?;
        db::set_setting(tx, "speaking_enabled", if settings.speaking_enabled { "1" } else { "0" })?;
        db::set_setting(tx, "missions_enabled", if settings.missions_enabled { "1" } else { "0" })?;
        db::set_setting(tx, "speech_pace", &pace)
    })
    .map_err(|e| db::user_error(&e))?;
    Ok(self::settings(&conn))
}

pub fn badges_list(state: &AppState) -> Vec<Badge> {
    let conn = state.user.locked();
    let mut earned: HashMap<String, i64> = HashMap::new();
    {
        let mut stmt = conn.prepare("SELECT id, earned_at FROM badges").unwrap();
        let mut rows = stmt.query([]).unwrap();
        while let Some(row) = rows.next().unwrap() {
            let id: String = row.get(0).unwrap();
            let at: i64 = row.get(1).unwrap();
            earned.insert(id, at);
        }
    }
    tilde_core::all_badges()
        .into_iter()
        .map(|mut b| {
            if let Some(at) = earned.get(&b.id) {
                b.earned_at = Some(*at);
            }
            b
        })
        .collect()
}

pub fn user_db_path(app_dir: &Path) -> PathBuf {
    app_dir.join(db::FILE_NAME)
}

pub fn backup_folder(state: &AppState) -> BackupFolder {
    state.backup_folder()
}

/// `dir: None` goes back to the default folder inside the app's data dir.
pub fn backup_folder_set(state: &AppState, dir: Option<String>) -> Result<BackupFolder, String> {
    let turn = state.keeper.turn();
    backup::set_folder(&state.app_dir, dir.as_deref())?;
    // whatever went wrong was about the old folder
    state.keeper.no_problem();
    // Start the new folder off with today's progress rather than waiting for
    // the next session, so a freshly synced folder is useful straight away.
    state.keeper.back_up(&state.user.locked());
    turn.flush();
    Ok(state.backup_folder())
}

pub fn backup_export(state: &AppState) -> Result<String, String> {
    let turn = state.keeper.turn();
    let copy = {
        let conn = state.user.locked();
        turn.flush();
        backup::copy(&conn, backup::Kind::Manual)?
    };
    let written = backup::put(&copy, &state.app_dir)?;
    turn.worked(&written);
    Ok(written.path.to_string_lossy().into_owned())
}

/// Something to go in the place of the whole progress. The sessions being
/// played belong to what it replaces: they end, but not if it fails.
fn replace(
    state: &AppState,
    with: impl FnOnce(&mut Connection, &keeper::Turn) -> Result<(), String>,
) -> Result<(), String> {
    let turn = state.keeper.turn();
    let mut sessions = state.sessions.locked();
    let mut conn = state.user.locked();
    // a backup still on its way holds the progress of before
    turn.flush();
    with(&mut conn, &turn)?;
    state.replaced.fetch_add(1, Ordering::SeqCst);
    sessions.clear();
    state.finished.locked().clear();
    drop(sessions);
    settle(&mut conn, &state.content.locked());
    drop(turn);
    // So that there is a backup of what is there now: the newest one is the
    // safety copy of what it replaced. (Nothing, after a reset.)
    state.keeper.back_up(&conn);
    Ok(())
}

fn restore_from(state: &AppState, bytes: &[u8]) -> Result<(), String> {
    replace(state, |conn, turn| {
        if let Some(safety) = backup::restore(conn, &user_db_path(&state.app_dir), bytes, &state.app_dir)? {
            turn.worked(&safety);
        }
        Ok(())
    })
}

/// Restores a backup the player has as a file. `data` is the file in base64:
/// a list of numbers, which JSON would make of it otherwise, is four times as
/// much to send.
pub fn backup_import(state: &AppState, data: String) -> Result<(), String> {
    let bytes = base64::engine::general_purpose::STANDARD.decode(data).map_err(|_| "El archivo no ha llegado entero. Inténtalo otra vez.")?;
    restore_from(state, &bytes)
}

/// Restores one of the backups listed by `backup_folder`.
pub fn backup_restore(state: &AppState, path: String) -> Result<(), String> {
    let bytes = std::fs::read(&path).map_err(|e| format!("No se pudo leer la copia: {e}"))?;
    restore_from(state, &bytes)
}

pub fn progress_reset(state: &AppState) -> Result<(), String> {
    replace(state, |conn, turn| {
        let safety = backup::anything_in(conn)
            .then(|| backup::write(conn, &state.app_dir, backup::Kind::BeforeReset))
            .transpose()
            .map_err(|e| format!("No se pudo guardar una copia antes de reiniciar: {e}"))?;
        // One transaction, so a failure leaves everything as it was rather than
        // half-deleted. Backwards: a table that refers to another comes after it.
        let deleted = db::in_transaction(conn, |tx| {
            for (table, _) in db::TABLES.iter().rev() {
                tx.execute(&format!("DELETE FROM {table}"), [])?;
            }
            Ok(())
        });
        if let Err(e) = deleted {
            // Nothing was reset, so it is no copy "from before a reset", which
            // would stop a recovery from going further back.
            if let Some(safety) = safety {
                let _ = std::fs::remove_file(&safety.path);
            }
            return Err(db::user_error(&e));
        }
        if let Some(safety) = safety {
            turn.worked(&safety);
        }
        Ok(())
    })
}

/// What happened to the progress while Tilde was closed, until the player has
/// seen it.
pub fn notice_get(state: &AppState) -> Option<Notice> {
    recovery::notice(&state.app_dir)
}

pub fn notice_seen(state: &AppState) -> Result<(), String> {
    recovery::seen(&state.app_dir)
}

// ---------------------------------------------------------------------------
// Bootstrap
// ---------------------------------------------------------------------------

pub use recovery::open_progress;

/// Takes this data directory for one running Tilde. `Err` means another one
/// has it. `Ok(None)` means the lock couldn't be tried at all (some network
/// file systems can't): not a reason to refuse to start.
///
/// The single-instance plugin catches a second launch first, but only over
/// the session bus, and says nothing when there is none. Two Tildes on one
/// database must not happen: startup may rename the file, and sweeps
/// temporary files the other one could be writing.
// `()` is all there is to say: the shells word "already open" themselves.
#[allow(clippy::result_unit_err)]
pub fn lock_instance(app_dir: &Path) -> Result<Option<std::fs::File>, ()> {
    let path = app_dir.join("tilde.lock");
    let opened = std::fs::OpenOptions::new().create(true).truncate(false).write(true).open(&path);
    // One that somebody else made (Tilde was once started as the
    // administrator) can't be written, but locked all the same.
    let file = match opened.or_else(|e| std::fs::File::open(&path).map_err(|_| e)) {
        Ok(file) => file,
        Err(e) => {
            eprintln!("could not open the instance lock: {e}");
            return Ok(None);
        }
    };
    match file.try_lock() {
        Ok(()) => Ok(Some(file)),
        Err(std::fs::TryLockError::WouldBlock) => Err(()),
        Err(std::fs::TryLockError::Error(e)) => {
            eprintln!("could not lock this instance: {e}");
            Ok(None)
        }
    }
}
