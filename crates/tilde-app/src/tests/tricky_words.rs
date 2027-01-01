//! The words the player keeps missing, and the session that goes over them.

use super::*;
use tilde_core::types::WordCard;

const DAY: i64 = 86_400;

/// Answers about a word, each so many days ago: its grade, and what was
/// answered.
fn answers(app: &TestApp, word: &WordCard, answers: &[(i64, i32, Option<&str>)]) {
    user(app, |conn| {
        deck::introduce(conn, word.word_id).unwrap();
        for (days, grade, given) in answers {
            let ts = deck::now() as i64 - days * DAY;
            conn.execute("INSERT INTO reviews(word_id, ts, grade, given) VALUES (?1, ?2, ?3, ?4)", rusqlite::params![word.word_id, ts, grade, given])
                .unwrap();
        }
    });
}

fn tricky(app: &TestApp) -> Vec<i64> {
    let words = user(app, |conn| session::tricky::words(conn, app.state().content.lock().unwrap().word_ids()));
    assert_eq!(profile_get(app.state()).tricky_words, words.len() as i64);
    words
}

/// Every card in the session: the word, and the one next to it.
fn cards(start: &SessionStart) -> Vec<(&str, Option<&str>)> {
    let mut cards = Vec::new();
    for round in &start.rounds {
        if let Round::TrickyWord { word, mixed_up, .. } = round {
            cards.push((word.lemma.as_str(), mixed_up.as_ref().map(|other| other.word.lemma.as_str())));
        }
    }
    cards
}

#[test]
fn a_word_is_tricky_when_missed_twice_in_two_months_and_not_known() {
    with_app(|app| {
        let w = teachable(app);
        assert!(tricky(app).is_empty());
        assert!(session_start(app.state(), SessionKind::TrickyWords).rounds.is_empty());

        answers(app, &w[0], &[(9, 1, None), (8, 3, None), (3, 1, None)]);
        answers(app, &w[1], &[(9, 1, None), (8, 2, None)]); // once
        answers(app, &w[2], &[(70, 1, None), (61, 1, None), (3, 1, None)]); // once in two months
        answers(app, &w[3], &[(5, 1, None), (4, 1, None), (2, 1, None)]);
        answers(app, &w[4], &[(5, 1, None), (4, 1, None)]);
        // known by now, and no longer in the deck
        answers(app, &w[5], &[(9, 1, None), (8, 1, None)]);
        answers(app, &w[6], &[(9, 1, None), (8, 1, None)]);
        user(app, |conn| deck::mark_known(conn, w[5].word_id).and_then(|()| deck::reset(conn, w[6].word_id))).unwrap();
        // the most missed first, and of those that are even the latest
        assert_eq!(tricky(app), [w[3].word_id, w[0].word_id, w[4].word_id]);
        // what has gone well today can wait
        answers(app, &w[3], &[(0, 3, None)]);
        assert_eq!(tricky(app), [w[0].word_id, w[4].word_id, w[3].word_id]);
        // and ten are plenty
        for word in &w[10..30] {
            answers(app, word, &[(5, 1, None), (4, 1, None), (2, 1, None), (1, 1, None)]);
        }
        let ten = tricky(app);
        assert_eq!(ten.len(), 10);
        assert!(ten.iter().all(|id| w[10..30].iter().any(|word| word.word_id == *id)));
    });
}

#[test]
fn a_miss_that_was_taken_back_does_not_count() {
    with_app(|app| {
        let words = teachable(app);
        for word in &words[..12] {
            answers(app, word, &[(3, 1, None)]);
        }
        let start = session_start(app.state(), SessionKind::ReviewOnly);
        for (i, round) in start.rounds.iter().enumerate() {
            submit(app, &start, i, false, 1000, Some(1)).unwrap();
            let missed = quizzed(round);
            assert_eq!(tricky(app), missed);
            round_undo(app.state(), start.session_id, match_round_id(round), None).unwrap();
            assert!(tricky(app).is_empty());
        }
    });
}

#[test]
fn each_word_is_shown_and_then_asked_in_two_ways() {
    with(|| mock_app_speaking(|dir| tts::Tts::with_espeak(dir, "/bin/true".into())), |app| {
        let words = &teachable(app)[..60];
        for (i, word) in words.iter().enumerate() {
            // every sixth one is tricky, and on one rung or another
            let misses: &[_] = if i % 6 == 0 { &[(9, 3, None), (5, 1, None), (4, 1, None)] } else { &[(4, 3, None)] };
            answers(app, word, misses);
            user(app, |conn| conn.execute("UPDATE cards SET stability = ?1, state = 2 WHERE word_id = ?2", rusqlite::params![[0.5, 2.0, 5.0, 12.0][i / 6 % 4], word.word_id]))
                .unwrap();
        }
        for _ in 0..5 {
            let start = session_start(app.state(), SessionKind::TrickyWords);
            assert_eq!(start.rounds.len(), 30);
            // saying it aloud would ask nothing about it
            assert!(!start.rounds.iter().any(|round| matches!(round, Round::Speak { .. })));
            assert_eq!(start.rounds.iter().map(match_round_id).collect::<HashSet<_>>().len(), 30);
            for word in words.iter().step_by(6) {
                let shown = start.rounds.iter().position(|r| matches!(r, Round::TrickyWord { word: w, .. } if w.word_id == word.word_id));
                let asked: Vec<usize> = (0..30).filter(|i| quizzed(&start.rounds[*i]) == [word.word_id]).collect();
                let [first, second] = asked[..] else { panic!("{}: {asked:?}", word.lemma) };
                assert!(shown.unwrap() < first && second - first > 5, "{}: {shown:?} {asked:?}", word.lemma);
                let way = |i: usize| {
                    let round = serde_json::to_value(&start.rounds[i]).unwrap();
                    (round["type"].to_string(), round["promptLang"].to_string())
                };
                assert_ne!(way(first), way(second), "{}", word.lemma);
            }
        }
    });
}

#[test]
fn the_cards_are_no_answers_and_the_questions_are_about_the_words() {
    with_app(|app| {
        let words = &teachable(app)[..3];
        for word in words {
            answers(app, word, &[(5, 1, None), (4, 1, None)]);
        }
        let start = session_start(app.state(), SessionKind::TrickyWords);
        let before = count(app, "reviews");
        for i in 0..3 {
            assert!(matches!(start.rounds[i], Round::TrickyWord { .. }));
            assert_eq!(answer(app, &start, i, true).xp_gained, 0);
        }
        assert_eq!(count(app, "reviews"), before);
        for i in 3..9 {
            assert!(answer(app, &start, i, true).xp_gained > 0);
        }
        assert_eq!(count(app, "reviews"), before + 6);
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!((summary.rounds, summary.new_words.len()), (6, 0));
        // still tricky: two right answers in one day are not yet knowing it
        assert_eq!(tricky(app).len(), 3);
    });
}

#[test]
fn two_words_taken_for_each_other_are_shown_side_by_side() {
    with_app(|app| {
        // A session after these answers to the first word and the other one,
        // on top of two misses that say nothing.
        let after = |words: [&WordCard; 2], given: [&[&str]; 2]| {
            user(app, |conn| conn.execute_batch("DELETE FROM reviews; DELETE FROM cards;")).unwrap();
            for (word, given) in words.into_iter().zip(given) {
                answers(app, word, &[(9, 1, None), (8, 1, Some("ni idea"))]);
                for (i, given) in given.iter().enumerate() {
                    answers(app, word, &[(i as i64, 1, Some(given))]);
                }
            }
            session_start(app.state(), SessionKind::TrickyWords)
        };
        for lemma in ["perro", "comer"] {
            let (word, other, form) = {
                let content = app.state().content.lock().unwrap();
                let word = content.word(content.word_ids_by_lemma(lemma)[0]).unwrap();
                // the first wrong answer that a question about it offers
                let other = content.distractor_candidates(&word, 1).remove(0);
                let form = content.forms_of(other.word_id).into_iter().map(|(form, _)| form).find(|form| *form != other.lemma).unwrap();
                (word, other, form)
            };
            let (word, other) = (&word, &other);
            let (gloss, other_gloss) = (word.gloss_en.as_deref().unwrap(), other.gloss_en.as_deref().unwrap());
            let mixed_up = |start: &SessionStart| cards(start).iter().any(|(_, next_to)| next_to.is_some());
            // never, and once
            assert!(!mixed_up(&after([word, other], [&[], &[]])));
            assert!(!mixed_up(&after([word, other], [&[other_gloss], &[]])));
            // twice: for its meaning, by its name or by one of its forms, and
            // whichever of the two was asked
            let taken: [[&[&str]; 2]; 4] =
                [[&[other_gloss, &other.lemma], &[]], [&[&form, &other.lemma], &[]], [&[&other.lemma], &[gloss]], [&[], &[gloss, &word.lemma]]];
            for given in taken {
                let start = after([word, other], given);
                let shown = cards(&start);
                let [(one, Some(two))] = shown[..] else { panic!("{lemma}, {given:?}: {shown:?}") };
                assert_eq!(HashSet::from([one, two]), HashSet::from([word.lemma.as_str(), other.lemma.as_str()]));
                // a single card for the two, and both are asked about
                assert_eq!(start.rounds.len(), 5);
            }
        }
    });
}

#[test]
fn a_word_written_for_another_is_recognised_whatever_it_is() {
    with_app(|app| {
        let card = |lemma: &str| {
            let content = app.state().content.lock().unwrap();
            content.word(content.word_ids_by_lemma(lemma)[0]).unwrap()
        };
        // what stands next to a word whose misses were these
        let next_to = |lemma: &str, given: &[&str]| {
            user(app, |conn| conn.execute_batch("DELETE FROM reviews; DELETE FROM cards;")).unwrap();
            for (i, given) in given.iter().enumerate() {
                answers(app, &card(lemma), &[(i as i64 + 1, 1, Some(given))]);
            }
            let start = session_start(app.state(), SessionKind::TrickyWords);
            let shown = cards(&start);
            assert!(shown.iter().any(|(word, other)| *word == lemma || *other == Some(lemma)), "{lemma}: {shown:?}");
            shown.iter().find_map(|(word, other)| other.map(|other| if *word == lemma { other } else { word }.to_string()))
        };
        // far from it in the list, or another kind of word, and as it was
        // written: a form of it, with its article, or without its accent
        for (asked, given, other) in [
            ("hombre", ["hambre", "el hambre"], "hambre"),
            ("cansado", ["casado", "casados"], "casado"),
            ("caballo", ["cabello", "cabellos"], "cabello"),
            ("carrera", ["carretera", "Carretera"], "carretera"),
        ] {
            assert_eq!(next_to(asked, &given).as_deref(), Some(other), "{asked}, {given:?}");
        }
        // no word at all, the word itself, and another that means the same
        for (asked, given) in [("caballo", ["caballlo", "cabalo"]), ("caballo", ["caballos", "los caballos"]), ("empezar", ["comenzar", "comenzar"])] {
            assert_eq!(next_to(asked, &given), None, "{asked}, {given:?}");
        }
    });
}
