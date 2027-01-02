//! Progress made with an older word database, in which some words had entries
//! that are forms of others now ("nuestras", "santa"): see `crate::moved`.

use super::*;
use crate::deck::{grade, load, mark_known, Card, Subject};
use crate::moved::carry_over;
use crate::own::add_word;
use crate::session::{articles, phrases};

/// Opens Tilde again on this progress, as a start does.
fn again(app: TestApp) -> TestApp {
    let dir = app.0.app_dir.clone();
    drop(app);
    let user = db::open(&user_db_path(&dir)).unwrap();
    let silent = tts::Tts::off(&dir);
    mock_app_over(dir, user, silent)
}

/// Words that are part of another now, each with that one, and no two with
/// the same.
fn pairs(app: &TestApp) -> Vec<(i64, i64)> {
    let mut seen = HashSet::new();
    let mut all = app.state().content.lock().unwrap().merged().unwrap();
    all.retain(|(_, new)| seen.insert(*new));
    all
}

fn card_of(app: &TestApp, subject: impl Into<Subject>) -> Option<Card> {
    user(app, |conn| load(conn, &subject.into()).unwrap())
}

fn reviews_of(app: &TestApp, word: i64) -> i64 {
    user(app, |conn| conn.query_row("SELECT COUNT(*) FROM reviews WHERE word_id = ?1", [word], |r| r.get(0)).unwrap())
}

#[test]
fn what_was_known_of_a_word_is_known_of_the_one_it_is_part_of() {
    with_app(|app| {
        let content = app.state().content.lock().unwrap();
        let merged = content.merged().unwrap();
        assert!(merged.len() > 300);
        let old: HashSet<i64> = merged.iter().map(|(old, _)| *old).collect();
        assert!(merged.iter().all(|(old, new)| !content.has_word(*old) && content.has_word(*new)), "one step leads to a word that is there");
        assert_eq!(old.len(), merged.len());
    });
    let app = mock_app();
    let pairs = pairs(&app);
    let [learned, taken, both, known, missed] = pairs[..5].try_into().unwrap();
    user(&app, |conn| {
        for _ in 0..3 {
            grade(conn, learned.0.into(), 3, None).unwrap();
        }
        grade(conn, articles::subject(learned.0), 3, None).unwrap();
        mark_known(conn, taken.0).unwrap();
        // both were answered: what was answered about the word itself stands
        grade(conn, both.0.into(), 4, None).unwrap();
        grade(conn, both.1.into(), 1, None).unwrap();
        // the old one was learned, and the other only taken as known
        grade(conn, known.0.into(), 1, None).unwrap();
        mark_known(conn, known.1).unwrap();
        // the old one was taken as known, and the other was missed
        mark_known(conn, missed.0).unwrap();
        grade(conn, missed.1.into(), 1, None).unwrap();
        add_word(conn, &app.state().content.lock().unwrap().word(taken.1).unwrap(), Some("oído en la calle")).unwrap();
        conn.execute("UPDATE own SET word_id = ?1", [taken.0]).unwrap();
        conn.execute("DELETE FROM cards WHERE word_id = ?1", [taken.1]).unwrap();
        conn.execute("INSERT INTO mined(id, es, created_at) VALUES (1, 'una frase', 0)", []).unwrap();
        for word in [learned.0, learned.1, both.0] {
            conn.execute("INSERT INTO mined_words(mined_id, word_id) VALUES (1, ?1)", [word]).unwrap();
        }
    });
    let was = |word: i64| card_of(&app, word).unwrap();
    let (learned_was, taken_was, both_was, known_was, missed_was) = (was(learned.0), was(taken.0), was(both.1), was(known.0), was(missed.1));
    let gender_was = card_of(&app, articles::subject(learned.0)).unwrap();
    let answers = |app: &TestApp| user(app, |conn| conn.query_row("SELECT COUNT(*) FROM reviews", [], |r| r.get::<_, i64>(0)).unwrap());
    let answered = answers(&app);

    let app = again(app);
    assert_eq!(card_of(&app, learned.1), Some(learned_was.clone()));
    assert_eq!(card_of(&app, articles::subject(learned.1)), Some(gender_was));
    assert_eq!(card_of(&app, taken.1), Some(taken_was));
    assert_eq!(card_of(&app, both.1), Some(both_was));
    assert_eq!(card_of(&app, known.1), Some(known_was));
    assert_eq!(card_of(&app, missed.1), Some(missed_was));
    for (old, _) in [learned, taken, both, known, missed] {
        assert!(card_of(&app, old).is_none() && reviews_of(&app, old) == 0);
    }
    // every answer is still there
    assert_eq!((reviews_of(&app, learned.1), reviews_of(&app, both.1)), (3, 2));
    assert_eq!(answers(&app), answered);
    let own = own_list(app.state()).remove(0);
    assert_eq!((own.word.unwrap().word_id, own.es.as_str()), (taken.1, "oído en la calle"));
    let mined: Vec<i64> = user(&app, |conn| {
        let mut stmt = conn.prepare("SELECT word_id FROM mined_words ORDER BY word_id").unwrap();
        stmt.query_map([], |r| r.get(0)).unwrap().map(Result::unwrap).collect()
    });
    let mut both_words = vec![learned.1, both.1];
    both_words.sort();
    assert_eq!(mined, both_words);

    // done once, it is done: a word that the player starts over with is new,
    // whatever was known of the other
    word_reset(app.state(), learned.1).unwrap();
    let app = again(app);
    assert!(card_of(&app, learned.1).is_none());
    let mut conn = app.state().user.lock().unwrap();
    let content = app.state().content.lock().unwrap();
    assert_eq!(db::in_transaction(&mut conn, |tx| carry_over(tx, &content)).unwrap(), 0);
}

#[test]
fn a_backup_from_before_brings_what_was_known_over_too() {
    with_app(|app| {
        let (old, new) = pairs(app)[0];
        user(app, |conn| grade(conn, old.into(), 3, None).unwrap());
        let backup = backup_export(app.state()).unwrap();
        progress_reset(app.state()).unwrap();
        assert!(card_of(app, new).is_none());
        backup_restore(app.state(), backup).unwrap();
        assert!(card_of(app, new).is_some() && card_of(app, old).is_none());
    });
}

#[test]
fn a_phrase_that_is_worded_anew_keeps_its_dates() {
    let app = mock_app();
    user(&app, |conn| grade(conn, phrases::subject("tengo hambre"), 3, None).unwrap());
    let was = card_of(&app, phrases::subject("tengo hambre"));
    let app = again(app);
    assert_eq!(card_of(&app, phrases::subject("tener hambre")), was);
    assert!(was.is_some() && card_of(&app, phrases::subject("tengo hambre")).is_none());

    // but a text that the player wrote is their own
    let app = mock_app();
    own_add_text(app.state(), "en torno".into(), Some("around".into())).unwrap();
    user(&app, |conn| grade(conn, phrases::subject("en torno"), 3, None).unwrap());
    let app = again(app);
    assert!(card_of(&app, phrases::subject("en torno")).is_some() && card_of(&app, phrases::subject("en torno a")).is_none());
}
