//! Opening the verb tenses: by their check, or because the player says so.

use super::*;

fn open_now(app: &TestApp) -> Vec<String> {
    tenses_list(app.state()).tenses.into_iter().filter(|t| t.open).map(|t| t.key).collect()
}

/// Plays the check of a tense, answering right or wrong as given, and says
/// whether it was passed.
fn check(app: &TestApp, key: &str, answers: &[bool]) -> bool {
    let start = tense_check_start(app.state(), key.into()).unwrap();
    assert_eq!(start.rounds.len(), 5);
    for (i, right) in answers.iter().enumerate() {
        answer(app, &start, i, *right);
    }
    let checked = session_finish(app.state(), start.session_id).tense_check.expect("the session was a check");
    assert_eq!(checked.key, key);
    checked.passed
}

#[test]
fn only_the_present_is_open_at_first() {
    with_app(|app| {
        let list = tenses_list(app.state());
        let keys: Vec<&str> = list.tenses.iter().map(|t| t.key.as_str()).collect();
        assert_eq!(keys, ["presente", "perfecto", "pretérito", "imperfecto", "futuro", "condicional", "imperativo", "subjuntivo"]);
        assert_eq!((list.words_met, open_now(app)), (0, vec!["presente".to_string()]));

        let three: Vec<i64> = teachable(app)[..3].iter().map(|w| w.word_id).collect();
        insert_cards(app, &three, 1, 0);
        assert_eq!(tenses_list(app.state()).words_met, 3);
    });
}

#[test]
fn a_check_opens_its_tense_if_it_goes_well() {
    with_app(|app| {
        assert!(!check(app, "futuro", &[true, true, false, true, false]));
        // one that is left before the end opens nothing
        assert!(!check(app, "futuro", &[true, true, true, true]));
        assert!(!check(app, "futuro", &[]));
        assert_eq!(open_now(app), ["presente"]);
        assert!(check(app, "futuro", &[true, false, true, true, true]));
        assert_eq!(open_now(app), ["presente", "futuro"]);
        let score: f64 = user(app, |conn| conn.query_row("SELECT score FROM finished WHERE id = 'futuro'", [], |r| r.get(0))).unwrap();
        assert_eq!(score, 0.8);

        // it is a test, not practice: no word and no tense is graded, but
        // the time and the XP count
        assert_eq!((count(app, "cards"), count(app, "items"), count(app, "reviews")), (0, 0, 0));
        assert!(profile_get(app.state()).xp > 0);

        // a session of any other kind checks nothing
        let start = session_start(app.state(), SessionKind::Quick);
        answer(app, &start, 0, true);
        assert!(session_finish(app.state(), start.session_id).tense_check.is_none());
        // nor does one that was already finished
        assert!(session_finish(app.state(), start.session_id).tense_check.is_none());
    });
}

#[test]
fn a_miss_that_was_taken_back_does_not_fail_a_check() {
    with_app(|app| {
        let start = tense_check_start(app.state(), "pretérito".into()).unwrap();
        for i in 0..5 {
            answer(app, &start, i, i > 1);
            if i == 0 {
                round_undo(app.state(), start.session_id, match_round_id(&start.rounds[0]), None).unwrap();
            }
        }
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!((summary.rounds, summary.correct), (4, 3));
        assert!(summary.tense_check.unwrap().passed);
        assert_eq!(open_now(app), ["presente", "pretérito"]);
    });
}

#[test]
fn a_tense_is_opened_and_closed_at_will() {
    with_app(|app| {
        let state = app.state();
        // out of order too: nothing is locked for good
        let list = tense_open(state, "subjuntivo".into(), true).unwrap();
        assert!(list.tenses.last().unwrap().open);
        tense_open(state, "subjuntivo".into(), true).unwrap();
        assert_eq!((open_now(app).len(), count(app, "finished")), (2, 1));
        tense_open(state, "subjuntivo".into(), false).unwrap();
        tense_open(state, "subjuntivo".into(), false).unwrap();
        assert_eq!(open_now(app), ["presente"]);
        // the present stays, and there is no other
        let list = tense_open(state, "presente".into(), false).unwrap();
        assert!(list.tenses[0].open);
        assert!(tense_open(state, "gerundio".into(), true).is_err());
        assert!(tense_check_start(state, "".into()).is_err());

        // if it can't be saved, the player is told
        sql(app, "CREATE TEMP TRIGGER no_finished BEFORE INSERT ON main.finished BEGIN SELECT RAISE(ABORT, 'disk on fire'); END;");
        assert!(tense_open(state, "futuro".into(), true).is_err());
        let start = tense_check_start(state, "futuro".into()).unwrap();
        (0..5).for_each(|i| drop(answer(app, &start, i, true)));
        assert!(super::super::session_finish(state, start.session_id).is_err());
        assert_eq!(open_now(app), ["presente"]);
        // and the check isn't lost: it can be finished again
        sql(app, "DROP TRIGGER no_finished");
        assert!(session_finish(state, start.session_id).tense_check.unwrap().passed);
        assert_eq!(open_now(app), ["presente", "futuro"]);
    });
}

#[test]
fn starting_over_closes_every_tense() {
    with_app(|app| {
        tense_open(app.state(), "perfecto".into(), true).unwrap();
        progress_reset(app.state()).unwrap();
        assert_eq!(open_now(app), ["presente"]);
    });
}
