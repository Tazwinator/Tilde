//! Taking back a miss, and the list of questions the player found unfair.

use super::*;

/// Every row of the tables that hold what the player has learned and how
/// they did, as text. `events` isn't one: XP and time are kept.
fn learned(app: &TestApp) -> Vec<String> {
    user(app, |conn| {
        ["cards", "items", "reviews", "round_log"]
            .iter()
            .flat_map(|table| {
                let mut stmt = conn.prepare(&format!("SELECT * FROM {table} ORDER BY rowid")).unwrap();
                let columns = stmt.column_count();
                stmt.query_map([], |r| {
                    let row: Vec<_> = (0..columns).map(|i| r.get::<_, rusqlite::types::Value>(i)).collect::<Result<_, _>>()?;
                    Ok(format!("{table} {row:?}"))
                })
                .unwrap()
                .map(|r| r.unwrap())
                .collect::<Vec<_>>()
            })
            .collect()
    })
}

/// Gives the player a deck: `n` words met, of which some were reviewed three
/// days ago, and some of those have stuck: words for every kind of round.
fn with_deck(app: &TestApp, n: usize) {
    let words = teachable(app);
    user(app, |conn| {
        for (i, w) in words.iter().take(n).enumerate() {
            deck::introduce(conn, w.word_id).unwrap();
            if i % 4 != 0 {
                deck::grade(conn, deck::Subject::Word(w.word_id), 3, None).unwrap();
            }
            if i % 4 > 1 {
                conn.execute("UPDATE cards SET stability = 6 WHERE word_id = ?1", [w.word_id]).unwrap();
            }
        }
        conn.execute_batch(
            "UPDATE cards SET due_ts = due_ts - 3 * 86400, last_review_ts = last_review_ts - 3 * 86400;
             UPDATE reviews SET ts = ts - 3 * 86400;",
        )
        .unwrap();
    });
}

/// A session of the given rounds.
fn session_of(app: &TestApp, rounds: Vec<(Round, &'static str)>) -> SessionStart {
    let start = session_start(app.state(), SessionKind::Standard);
    let (rounds, round_types): (Vec<_>, Vec<_>) = rounds.into_iter().unzip();
    let mut sessions = app.state().sessions.lock().unwrap();
    let session = sessions.get_mut(&start.session_id).unwrap();
    session.grades = rounds.iter().map(Grades::of).collect();
    session.rounds = rounds.clone();
    session.round_types = round_types;
    SessionStart { rounds, ..start }
}

fn choice(id: i64, word_id: i64) -> (Round, &'static str) {
    let round = Round::Choice {
        id,
        word_id,
        prompt: "casa".into(),
        prompt_lang: "es".into(),
        options: vec!["house".into(), "dog".into()],
        answer_index: 0,
        audio_base64: Some("UklGRg==".into()),
        grammar: None,
        phrase: None,
    };
    (round, "choice")
}

fn dictation(id: i64, word_id: i64) -> (Round, &'static str) {
    let es = "Ella comió pan.".to_string();
    let round = Round::ListenType {
        id,
        word_id,
        sentence_es: es.clone(),
        sentence_en: Some("She ate bread.".into()),
        form: "comió".into(),
        audio_base64: Some("UklGRg==".into()),
        answer: es,
    };
    (round, "listen_type")
}

fn build(id: i64, word_id: i64) -> (Round, &'static str) {
    let round = Round::Build {
        id,
        word_id,
        sentence_es: "Ella come pan.".into(),
        sentence_en: "She eats bread.".into(),
        tiles: vec!["pan.".into(), "Ella".into(), "come".into()],
        answer: "Ella come pan.".into(),
        phrase: None,
    };
    (round, "build")
}

fn cloze(id: i64, word_id: i64) -> (Round, &'static str) {
    let round = Round::Cloze {
        id,
        word_id,
        sentence_es: "Ella ___ pan.".into(),
        sentence_en: "She eats bread.".into(),
        options: vec!["come".into(), "bebe".into(), "mira".into()],
        answer_index: 0,
        grammar: None,
        phrase: None,
    };
    (round, "cloze")
}

fn write(id: i64, word_id: i64) -> (Round, &'static str) {
    let round = Round::Write {
        id,
        word_id,
        meaning: "to eat".into(),
        sentence_es: Some("Quiero ___.".into()),
        sentence_en: Some("I want to eat.".into()),
        answer: "comer".into(),
        hint: "c____".into(),
        audio_base64: Some("UklGRg==".into()),
        phrase: None,
    };
    (round, "write")
}

fn conjugation(id: i64, word_id: i64) -> (Round, &'static str) {
    let round = Round::Conjugation {
        id,
        word_id,
        verb: "comer".into(),
        verb_en: Some("to eat".into()),
        tense: "presente".into(),
        person: "yo".into(),
        answer: "como".into(),
        hint: "c___".into(),
        twins: vec![],
    };
    (round, "conjugation")
}

fn pairs(id: i64, words: &[i64]) -> (Round, &'static str) {
    let pairs = words
        .iter()
        .map(|w| tilde_core::types::MatchPair { word_id: *w, es: format!("es{w}"), en: format!("en{w}") })
        .collect();
    (Round::Match { id, pairs }, "match")
}

fn give(app: &TestApp, start: &SessionStart, index: usize, result: RoundResult) -> RoundFeedback {
    let result = RoundResult { round_index: index, ..result };
    round_submit(app.state(), start.session_id, match_round_id(&start.rounds[index]), result).unwrap()
}

fn result(correct: bool) -> RoundResult {
    RoundResult {
        round_index: 0,
        correct,
        duration_ms: 1000,
        quality: None,
        missed_word_ids: vec![],
        given: None,
        word_correct: None,
    }
}

fn undo(app: &TestApp, start: &SessionStart, index: usize, reason: Option<UndoReason>) -> Result<RoundFeedback, String> {
    round_undo(app.state(), start.session_id, match_round_id(&start.rounds[index]), reason)
}

/// (right, asked, combo, best combo, XP) of a session being played.
fn score(app: &TestApp, start: &SessionStart) -> (i64, i64, i32, i32, i64) {
    let sessions = app.state().sessions.lock().unwrap();
    let s = &sessions[&start.session_id];
    (s.correct, s.total_graded, s.combo, s.best_combo, s.xp)
}

fn deck_words(app: &TestApp, n: usize) -> Vec<i64> {
    teachable(app).iter().take(n).map(|w| w.word_id).collect()
}

#[test]
fn a_miss_taken_back_leaves_everything_as_it_was_in_every_kind_of_round() {
    with_app(|app| {
        with_deck(app, 40);
        let mut kinds = HashSet::new();
        // sidecar too, and enough sessions to see nearly every kind there is
        // without a voice
        for kind in [SessionKind::Deep, SessionKind::Deep, SessionKind::Deep, SessionKind::Sidecar, SessionKind::ReviewOnly] {
            let start = session_start(app.state(), kind);
            for (i, round) in start.rounds.iter().enumerate() {
                // every third one is right, so that the next starts with
                // something to lose
                if matches!(round, Round::NewWord { .. } | Round::NewPhrase { .. }) || i % 3 == 0 {
                    answer(app, &start, i, true);
                    continue;
                }
                let before = (learned(app), score(app, &start));
                let missed_word_ids = match round {
                    Round::Match { pairs, .. } => pairs.iter().map(|p| p.word_id).collect(),
                    _ => vec![],
                };
                let quality = matches!(round, Round::ReviewCard { .. }).then_some(1);
                let feedback = give(app, &start, i, RoundResult { missed_word_ids, quality, ..result(false) });
                let after = undo(app, &start, i, None).unwrap();
                assert_eq!(after.combo, before.1 .2);
                assert_eq!(learned(app), before.0, "{round:?}");
                let (right, asked, combo, best, xp) = before.1;
                assert_eq!(score(app, &start), (right, asked, combo, best, xp + i64::from(feedback.xp_gained)));
                kinds.insert(app.state().sessions.lock().unwrap()[&start.session_id].round_types[i]);
            }
            session_finish(app.state(), start.session_id);
        }
        // then those that chance can leave out, on a card with a past and on
        // one without
        let words = deck_words(app, 60);
        for word in [words[0], words[59]] {
            let several = pairs(0, &[word, words[1], words[2]]);
            for round in [choice(0, word), cloze(0, word), dictation(0, word), build(0, word), write(0, word), conjugation(0, word), several] {
                let start = session_of(app, vec![round]);
                let before = learned(app);
                give(app, &start, 0, RoundResult { missed_word_ids: vec![word, words[1], words[2]], ..result(false) });
                undo(app, &start, 0, None).unwrap();
                assert_eq!(learned(app), before);
                kinds.insert(app.state().sessions.lock().unwrap()[&start.session_id].round_types[0]);
            }
        }
        for kind in ["choice", "match", "cloze", "build", "write", "conjugation", "review_card", "listen_type"] {
            assert!(kinds.contains(kind), "no {kind} round was missed: {kinds:?}");
        }
    });
}

#[test]
fn a_run_of_right_answers_goes_on_after_a_miss_that_is_taken_back() {
    with_app(|app| {
        let words = deck_words(app, 6);
        let start = session_of(app, words.iter().enumerate().map(|(i, w)| choice(i as i64, *w)).collect());
        for i in 0..3 {
            answer(app, &start, i, true);
        }
        assert_eq!(answer(app, &start, 3, false).combo, 0);
        assert_eq!(undo(app, &start, 3, None).unwrap().combo, 3);
        assert_eq!(answer(app, &start, 4, true).combo, 4);
        // and the round isn't asked for again: it was answered
        assert_eq!(answer(app, &start, 3, true).xp_gained, 0);

        let summary = session_finish(app.state(), start.session_id);
        assert_eq!((summary.correct, summary.rounds, summary.best_combo), (4, 4, 4));
        assert_eq!(summary.accuracy, 1.0);
        assert_eq!(stats_get(app.state()).accuracy_all_time, Some(1.0));
        let xp: i64 = user(app, |conn| conn.query_row("SELECT xp FROM events", [], |r| r.get(0))).unwrap();
        assert_eq!(xp, summary.xp);
        assert!(summary.minutes > 0.0);
    });
}

#[test]
fn a_match_round_is_forgiven_the_missed_words_only() {
    with_app(|app| {
        let words = deck_words(app, 4);
        let grades = |app: &TestApp| -> Vec<(i64, i64)> {
            user(app, |conn| {
                let mut stmt = conn.prepare("SELECT word_id, grade FROM reviews ORDER BY id").unwrap();
                let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
                rows.map(|r| r.unwrap()).collect()
            })
        };
        // two slips: the round is a miss
        let start = session_of(app, vec![pairs(0, &words)]);
        give(app, &start, 0, RoundResult { missed_word_ids: vec![words[1], words[3]], ..result(false) });
        undo(app, &start, 0, None).unwrap();
        assert_eq!(grades(app), [(words[0], 3), (words[2], 3)]);
        assert_eq!((card(app, words[1]), count(app, "round_log")), (None, 0));
        assert_eq!(score(app, &start).1, 0);

        // one slip: the round counts as right, before the undo and after
        let start = session_of(app, vec![pairs(0, &words)]);
        give(app, &start, 0, RoundResult { missed_word_ids: vec![words[1]], ..result(true) });
        let before = score(app, &start);
        undo(app, &start, 0, None).unwrap();
        assert_eq!(card(app, words[1]), None);
        assert_eq!((score(app, &start), count(app, "round_log")), (before, 1));
        assert_eq!(before.0, 1);
    });
}

#[test]
fn only_the_miss_just_shown_can_be_taken_back() {
    with_app(|app| {
        let words = deck_words(app, 4);
        let start = session_of(app, words.iter().enumerate().map(|(i, w)| choice(i as i64, *w)).collect());
        let refused = |index: usize| {
            let before = learned(app);
            let error = undo(app, &start, index, Some(UndoReason::AlsoRight)).unwrap_err();
            assert!(error.contains("ya no se puede"), "{error}");
            assert_eq!(learned(app), before);
        };
        refused(0); // not answered yet
        answer(app, &start, 0, true);
        refused(0); // right
        answer(app, &start, 1, false);
        refused(0); // another round than the last
        answer(app, &start, 2, false);
        refused(1); // a later round has been answered
        undo(app, &start, 2, None).unwrap(); // refusing took nothing away
        answer(app, &start, 3, false);
        refused(2);
        session_finish(app.state(), start.session_id);
        refused(3); // the summary has been shown
        assert_eq!(count(app, "disputed"), 0);
    });
}

#[test]
fn an_undo_repeated_changes_nothing_more_and_may_bring_the_reason() {
    with_app(|app| {
        let words = deck_words(app, 2);
        let start = session_of(app, vec![choice(0, words[0]), choice(1, words[1])]);
        answer(app, &start, 0, true);
        give(app, &start, 1, RoundResult { given: Some("dog".into()), ..result(false) });
        undo(app, &start, 1, None).unwrap();
        assert!(disputed_list(app.state()).is_empty());
        let after = (learned(app), score(app, &start));

        for reason in [None, Some(UndoReason::AlsoRight), Some(UndoReason::AlsoRight), Some(UndoReason::NotHeard)] {
            undo(app, &start, 1, reason).unwrap();
            assert_eq!((learned(app), score(app, &start)), after);
        }
        let disputed = disputed_list(app.state());
        assert_eq!(disputed.len(), 1, "one question, once in the list");
        let d = &disputed[0];
        assert_eq!((d.reason.as_str(), d.round_type.as_str(), d.given.as_deref()), ("also_right", "choice", Some("dog")));
        assert_eq!(d.question["prompt"], "casa");
        assert_eq!(d.question["type"], "choice");
        assert!(d.question.get("audioBase64").is_none(), "the list holds audio");
        assert!((deck::now() as i64 - d.at).abs() < 60);
    });
}

#[test]
fn unfair_questions_stay_listed_until_they_are_removed() {
    with_app(|app| {
        let words = deck_words(app, 3);
        for (w, reason) in words.iter().zip([UndoReason::NotHeard, UndoReason::Slip, UndoReason::AlsoRight]) {
            let start = session_of(app, vec![dictation(0, *w)]);
            answer(app, &start, 0, false);
            undo(app, &start, 0, Some(reason)).unwrap();
            session_finish(app.state(), start.session_id);
        }
        // a slip of the finger says nothing about the question
        let listed = disputed_list(app.state());
        assert_eq!(listed.iter().map(|d| d.reason.as_str()).collect::<Vec<_>>(), ["also_right", "not_heard"]);
        disputed_remove(app.state(), listed[0].id).unwrap();
        disputed_remove(app.state(), 9_999).unwrap();
        assert_eq!(disputed_list(app.state()).len(), 1);
        progress_reset(app.state()).unwrap();
        assert!(disputed_list(app.state()).is_empty());
    });
}

#[test]
fn an_undo_that_cannot_be_saved_can_be_tried_again() {
    with_app(|app| {
        let words = deck_words(app, 2);
        let start = session_of(app, vec![choice(0, words[0]), choice(1, words[1])]);
        answer(app, &start, 0, true);
        answer(app, &start, 1, false);
        let before = (learned(app), score(app, &start));
        user(app, |conn| conn.execute_batch("PRAGMA query_only = 1")).unwrap();
        assert!(undo(app, &start, 1, Some(UndoReason::AlsoRight)).is_err());
        user(app, |conn| conn.execute_batch("PRAGMA query_only = 0")).unwrap();
        assert_eq!((learned(app), score(app, &start)), before, "half undone");
        assert_eq!(undo(app, &start, 1, Some(UndoReason::AlsoRight)).unwrap().combo, 1);
        assert_eq!(count(app, "disputed"), 1);
    });
}

#[test]
fn a_card_that_has_changed_since_the_miss_is_left_as_it_is() {
    with_app(|app| {
        let word = deck_words(app, 1)[0];
        let start = session_of(app, vec![choice(0, word)]);
        answer(app, &start, 0, false);
        word_mark_known(app.state(), word).unwrap(); // in another window
        undo(app, &start, 0, None).unwrap();
        assert_eq!(profile_get(app.state()).words_known, 1);
        assert_eq!((count(app, "reviews"), count(app, "round_log")), (0, 0));
    });
}

#[test]
fn dictation_grades_the_practised_word_and_not_the_rest_of_the_sentence() {
    with_app(|app| {
        let words = deck_words(app, 3);
        let start = session_of(app, words.iter().enumerate().map(|(i, w)| dictation(i as i64, *w)).collect());
        let wrong = |word_correct| RoundResult { word_correct, given: Some("ella comió van".into()), ..result(false) };
        assert_eq!(give(app, &start, 0, wrong(Some(true))).combo, 0);
        give(app, &start, 1, wrong(Some(false)));
        give(app, &start, 2, wrong(None)); // from a page of the last version
        let grades: Vec<(i64, Option<String>)> = user(app, |conn| {
            let mut stmt = conn.prepare("SELECT grade, given FROM reviews ORDER BY id").unwrap();
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            rows.map(|r| r.unwrap()).collect()
        });
        let given = Some("ella comió van".to_string());
        assert_eq!(grades, [(3, given.clone()), (1, given.clone()), (1, given)]);
        // the sentence was wrong all the same
        assert_eq!(score(app, &start).0, 0);
        assert_eq!(stats_get(app.state()).accuracy_all_time, Some(0.0));
    });
}

#[test]
fn tiles_in_another_order_are_not_held_against_the_word() {
    with_app(|app| {
        let words = deck_words(app, 2);
        let start = session_of(app, vec![build(0, words[0]), build(1, words[1])]);
        answer(app, &start, 0, false);
        assert_eq!((card(app, words[0]), count(app, "reviews")), (None, 0));
        answer(app, &start, 1, true);
        assert!(card(app, words[1]).is_some());
        assert_eq!(stats_get(app.state()).accuracy_all_time, Some(0.5));
    });
}

#[test]
fn what_is_learned_apart_from_words_is_graded_and_taken_back_the_same_way() {
    with_app(|app| {
        let word = deck_words(app, 1)[0];
        let start = session_of(app, vec![choice(0, word), choice(1, word)]);
        let subject = deck::Subject::Item { kind: "phrase", key: "sin embargo".into() };
        for grades in &mut app.state().sessions.lock().unwrap().get_mut(&start.session_id).unwrap().grades {
            *grades = Grades::One(subject.clone());
        }
        let item = || user(app, |conn| deck::load(conn, &subject)).unwrap();
        answer(app, &start, 0, true);
        let learned_once = item().expect("a row in `items`");
        assert_eq!((learned_once.reps, learned_once.state), (1, 2));
        assert!(learned_once.due_ts > deck::now());
        answer(app, &start, 1, false);
        assert_eq!(item().unwrap().lapses, 1);
        undo(app, &start, 1, None).unwrap();
        assert_eq!(item(), Some(learned_once));
        // the word on the screen was not what was asked about
        assert_eq!((count(app, "cards"), count(app, "reviews")), (0, 0));
    });
}

#[test]
fn a_round_is_answered_if_it_grades_something_and_only_then() {
    with_app(|app| {
        with_deck(app, 40);
        for kind in [SessionKind::Deep, SessionKind::Sidecar, SessionKind::ReviewOnly, SessionKind::Speaking] {
            let start = session_start(app.state(), kind);
            let sessions = app.state().sessions.lock().unwrap();
            let s = &sessions[&start.session_id];
            assert_eq!(s.grades.len(), s.rounds.len());
            for (ty, grades) in s.round_types.iter().zip(&s.grades) {
                assert_eq!(session::is_answered(ty), *grades != Grades::Nothing, "{ty}");
            }
        }
        // and the statistics leave out the same ones
        user(app, |conn| {
            for ty in ["new_word", "speak", "choice", "match", "review_card"] {
                let counted: bool = conn
                    .query_row(&format!("SELECT {} FROM (SELECT ?1 AS round_type)", session::answered_sql()), [ty], |r| r.get(0))
                    .unwrap();
                assert_eq!(counted, session::is_answered(ty), "{ty}");
            }
        });
    });
}
