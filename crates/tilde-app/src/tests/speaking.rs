//! Sentences said aloud: when they come, and that nobody is marked for them.

use super::*;

/// A voice that is there and says nothing.
pub(super) fn silent_voice(app_dir: &Path) -> tts::Tts {
    tts::Tts::with_espeak(app_dir, "/bin/true".into())
}

/// A player with a voice to compare with, who knows the `n` commonest words.
fn player_who_knows(n: usize) -> TestApp {
    let app = mock_app_speaking(silent_voice);
    let words: Vec<i64> = teachable(&app)[..n].iter().map(|w| w.word_id).collect();
    user(&app, |conn| words.iter().try_for_each(|id| deck::mark_known(conn, *id))).unwrap();
    app
}

fn with_player<T: Send + 'static>(n: usize, f: impl FnOnce(&TestApp) -> T + Send + 'static) -> T {
    with(move || player_who_knows(n), f)
}

/// The sentences of a session that are to be said, with the word each is for.
fn to_say(start: &SessionStart) -> Vec<(i64, String)> {
    let said = start.rounds.iter().filter_map(|round| match round {
        Round::Speak { word_id, sentence_es, .. } => Some((*word_id, sentence_es.clone())),
        _ => None,
    });
    said.collect()
}

#[test]
fn an_ordinary_session_asks_for_one_or_two_and_only_with_a_microphone() {
    with_player(300, |app| {
        let count = |kind, can_record| to_say(&super::super::session_start(app.state(), kind, can_record)).len();
        for (kind, most) in [(SessionKind::Quick, 1), (SessionKind::Standard, 1), (SessionKind::Deep, 2)] {
            let counts: Vec<usize> = (0..12).map(|_| count(kind, Some(true))).collect();
            assert!(counts.iter().all(|n| *n <= most) && counts.contains(&most), "{kind:?}: {counts:?}");
            for none in [None, Some(false)] {
                assert!((0..4).all(|_| count(kind, none) == 0), "{kind:?} without a microphone");
            }
        }
        // a film is on, or the cards are all there is
        for kind in [SessionKind::Sidecar, SessionKind::ReviewOnly] {
            assert_eq!(count(kind, Some(true)), 0, "{kind:?}");
        }
    });
}

#[test]
fn it_can_be_switched_off_but_not_for_who_asks_for_it() {
    with_player(300, |app| {
        let settings = settings_get(app.state());
        assert!(settings.speaking_enabled, "on until it is switched off");
        let saved = settings_set(app.state(), Settings { speaking_enabled: false, ..settings }).unwrap();
        assert!(!saved.speaking_enabled && !settings_get(app.state()).speaking_enabled);
        let start = |kind| super::super::session_start(app.state(), kind, Some(true));
        assert!((0..8).all(|_| to_say(&start(SessionKind::Deep)).is_empty()));
        assert_eq!(to_say(&start(SessionKind::Speaking)).len(), 8);
        // an older page, still open, doesn't know of the setting
        let old = r#"{"definitionLang":"en","sessionLength":"quick","soundEnabled":true,"targetLang":"es"}"#;
        assert!(serde_json::from_str::<Settings>(old).unwrap().speaking_enabled);
    });
}

#[test]
fn a_session_of_speaking_has_eight_sentences_of_eight_words() {
    with_player(300, |app| {
        let start = session_start(app.state(), SessionKind::Speaking);
        let said = to_say(&start);
        assert_eq!((said.len(), start.rounds.len()), (8, 8));
        let words: HashSet<i64> = said.iter().map(|(word, _)| *word).collect();
        let sentences: HashSet<&String> = said.iter().map(|(_, sentence)| sentence).collect();
        assert_eq!((words.len(), sentences.len()), (8, 8));
        assert!(sentences.iter().all(|s| s.chars().count() <= 80), "{sentences:?}");
        // another time, others
        let again: Vec<_> = (0..4).map(|_| to_say(&session_start(app.state(), SessionKind::Speaking))).collect();
        assert!(again.iter().any(|other| *other != said));
    });
}

#[test]
fn whoever_knows_little_can_speak_too_and_whoever_knows_nothing_cannot_yet() {
    with(|| mock_app_speaking(silent_voice), |app| {
        assert!(session_start(app.state(), SessionKind::Speaking).rounds.is_empty());
        // forty words met today: nothing is recognised yet, but there are
        // sentences to read
        let words: Vec<i64> = teachable(app)[..40].iter().map(|w| w.word_id).collect();
        user(app, |conn| words.iter().try_for_each(|id| deck::introduce(conn, *id).map(|_| ()))).unwrap();
        for _ in 0..8 {
            assert!(to_say(&super::super::session_start(app.state(), SessionKind::Deep, Some(true))).is_empty());
        }
        let said = to_say(&session_start(app.state(), SessionKind::Speaking));
        assert_eq!(said.len(), 8);
        assert!(said.iter().all(|(word, _)| words.contains(word)));
    });
    // without a voice there is nothing to compare with
    with_app(|app| {
        let words: Vec<i64> = teachable(app)[..100].iter().map(|w| w.word_id).collect();
        user(app, |conn| words.iter().try_for_each(|id| deck::mark_known(conn, *id))).unwrap();
        assert!(session_start(app.state(), SessionKind::Speaking).rounds.is_empty());
        assert!(to_say(&super::super::session_start(app.state(), SessionKind::Deep, Some(true))).is_empty());
    });
}

#[test]
fn a_sentence_said_earns_xp_and_no_mark() {
    with_player(100, |app| {
        let start = session_start(app.state(), SessionKind::Speaking);
        let cards = |app: &TestApp| user(app, |conn| {
            let mut stmt = conn.prepare("SELECT word_id, stability, due_ts, reps FROM cards ORDER BY word_id").unwrap();
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?))).unwrap();
            rows.map(|r| r.unwrap()).collect::<Vec<(i64, f64, f64, i64)>>()
        });
        let before = cards(app);
        for i in 0..3 {
            let feedback = answer(app, &start, i, true);
            assert_eq!((feedback.xp_gained, feedback.combo, feedback.correct_answer), (10, 0, None));
        }
        // the page sends no round that was skipped, and one can't be said twice
        assert_eq!(answer(app, &start, 2, true).xp_gained, 0);
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!((summary.spoken, summary.xp), (3, 30));
        assert_eq!((summary.rounds, summary.correct, summary.best_combo), (0, 0, 0));
        assert_eq!(cards(app), before);
        assert_eq!(user(app, |conn| conn.query_row("SELECT COUNT(*) FROM reviews", [], |r| r.get::<_, i64>(0))).unwrap(), 0);
        let stats = stats_get(app.state());
        assert_eq!(stats.accuracy_all_time, None);
        assert!(stats.game_mix.is_empty());
        // it was a session all the same
        assert_eq!(profile_get(app.state()).sessions_total, 1);
        assert!(earned(app).contains(&"first-session".to_string()));
    });
}

#[test]
fn saying_a_sentence_leaves_a_run_of_right_answers_as_it_was() {
    with_player(300, |app| {
        // a session that has a sentence after at least one other answer
        let (start, at) = (0..50)
            .find_map(|_| {
                let start = super::super::session_start(app.state(), SessionKind::Standard, Some(true));
                let at = start.rounds.iter().position(|r| matches!(r, Round::Speak { .. }))?;
                start.rounds[..at].iter().any(|r| !matches!(r, Round::NewWord { .. })).then_some((start, at))
            })
            .expect("a sentence to say");
        let mut combo = 0;
        for i in 0..=at {
            combo = match (i == at, answer(app, &start, i, true).combo) {
                (true, after) => {
                    assert_eq!(after, combo);
                    after
                }
                (false, after) => after,
            };
        }
        assert!(combo > 0);
        assert_eq!(session_finish(app.state(), start.session_id).spoken, 1);
    });
}

#[test]
fn without_a_recogniser_nobody_says_what_was_understood() {
    with_player(0, |app| {
        assert!(!hearing_wake(app.state()));
        // nothing understood would be an answer; that nobody listened is none
        for recording in ["", "no base64!", "UklGRg=="] {
            assert_eq!(hearing_listen(app.state(), "Buenos días".into(), recording.into()), None);
        }
    });
}
