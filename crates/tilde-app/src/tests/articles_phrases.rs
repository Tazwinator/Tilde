//! El or la, and set phrases: what an answer is a review of, and what it
//! isn't.

use super::*;

/// Every row of these tables, as text.
fn rows(app: &TestApp, tables: &[&str]) -> Vec<String> {
    user(app, |conn| {
        let mut all = Vec::new();
        for table in tables {
            let mut stmt = conn.prepare(&format!("SELECT * FROM {table} ORDER BY rowid")).unwrap();
            let columns = stmt.column_count();
            let mut rows = stmt.query([]).unwrap();
            while let Some(r) = rows.next().unwrap() {
                let row: Vec<rusqlite::types::Value> = (0..columns).map(|i| r.get(i).unwrap()).collect();
                all.push(format!("{table} {row:?}"));
            }
        }
        all
    })
}

/// A player who knows the 300 commonest words, and their session.
fn start(app: &TestApp) -> SessionStart {
    let words: Vec<i64> = teachable(app)[..300].iter().map(|w| w.word_id).collect();
    user(app, |conn| words.iter().try_for_each(|id| deck::mark_known(conn, *id))).unwrap();
    session_start(app.state(), SessionKind::ArticlesPhrases)
}

fn item(app: &TestApp, subject: deck::Subject) -> Option<deck::Card> {
    user(app, |conn| deck::load(conn, &subject)).unwrap()
}

/// What a round is a review of; nothing for a card.
fn subject(round: &Round) -> Option<deck::Subject> {
    match session::Grades::of(round) {
        session::Grades::One(subject) => Some(subject),
        _ => None,
    }
}

#[test]
fn no_answer_counts_for_or_against_the_words() {
    with_app(|app| {
        let start = start(app);
        let words = rows(app, &["cards", "reviews"]);
        let (mut kinds, mut missed) = (HashSet::new(), 0);
        for (i, round) in start.rounds.iter().enumerate() {
            let Some(subject) = subject(round) else {
                answer(app, &start, i, true);
                continue;
            };
            // right and wrong by turns
            answer(app, &start, i, i % 4 < 2);
            missed += i64::from(i % 4 >= 2);
            let card = item(app, subject.clone()).expect("a card of its own");
            assert_eq!((card.reps, card.lapses), (1, i64::from(i % 4 >= 2)), "{round:?}");
            let deck::Subject::Item { kind, .. } = subject else { panic!("{round:?} is about a word") };
            kinds.insert(kind);
        }
        assert_eq!(rows(app, &["cards", "reviews"]), words);
        assert_eq!(kinds, HashSet::from(["gender", "phrase"]));
        // and the next day what was missed is due again, which Home says
        user(app, |conn| conn.execute("UPDATE items SET due_ts = due_ts - 86400", [])).unwrap();
        let profile = profile_get(app.state());
        assert_eq!((profile.articles_phrases_due, profile.reviews_due), (missed, 0));
    });
}

#[test]
fn a_miss_on_one_can_be_taken_back() {
    with_app(|app| {
        let start = start(app);
        for (i, round) in start.rounds.iter().enumerate() {
            let Some(subject) = subject(round) else {
                answer(app, &start, i, true);
                continue;
            };
            let before = item(app, subject.clone());
            answer(app, &start, i, false);
            assert_ne!(item(app, subject.clone()), before);
            round_undo(app.state(), start.session_id, match_round_id(round), Some(UndoReason::AlsoRight)).unwrap();
            assert_eq!(item(app, subject), before, "{round:?}");
        }
        assert_eq!(disputed_list(app.state()).len(), 12);
    });
}

#[test]
fn a_new_phrase_is_kept_once_its_card_was_seen() {
    with_app(|app| {
        let start = start(app);
        let new: Vec<(usize, &str)> = start
            .rounds
            .iter()
            .enumerate()
            .filter_map(|(i, r)| if let Round::NewPhrase { phrase, .. } = r { Some((i, phrase.es.as_str())) } else { None })
            .collect();
        let [(first, learned), (second, known), (_, unseen)] = new[..] else { panic!("{new:?}") };
        let card = |es: &str| item(app, session::phrases::subject(es));
        assert!(card(learned).is_none());
        submit(app, &start, first, true, 1000, None).unwrap();
        // "Ya me la sé"
        submit(app, &start, second, true, 1000, Some(4)).unwrap();
        assert_eq!(card(learned).map(|c| (c.reps, c.state)), Some((0, 1)));
        assert!(card(known).is_some_and(|c| c.stability >= 100.0));
        assert!(card(unseen).is_none());
        // a card is no answer: it counts in neither the score nor the XP
        let summary = session_finish(app.state(), start.session_id);
        assert_eq!((summary.rounds, summary.xp), (0, 0));
        assert_eq!(summary.new_words, [learned]);
    });
}

#[test]
fn starting_over_with_a_word_starts_over_with_its_article() {
    with_app(|app| {
        let first = start(app);
        for i in 0..first.rounds.len() {
            answer(app, &first, i, true);
        }
        user(app, |conn| conn.execute("UPDATE items SET due_ts = 0", [])).unwrap();
        let gender = |round: &Round| if let Round::Article { word_id, .. } = round { Some(*word_id) } else { None };
        let asked: Vec<i64> = first.rounds.iter().filter_map(gender).collect();
        let due = profile_get(app.state()).articles_phrases_due;

        let (noun, left_over) = (asked[0], asked[1]);
        word_reset(app.state(), noun).unwrap();
        assert!(item(app, session::articles::subject(noun)).is_none());
        // as an earlier Tilde left it: the word gone, and its gender still due
        user(app, |conn| deck::reset(conn, left_over)).unwrap();
        assert!(item(app, session::articles::subject(left_over)).is_some());

        assert_eq!(profile_get(app.state()).articles_phrases_due, due - 2);
        for kind in [SessionKind::ArticlesPhrases, SessionKind::Deep] {
            let again = session_start(app.state(), kind);
            assert!(!again.rounds.iter().filter_map(gender).any(|id| id == noun || id == left_over), "{kind:?}");
        }
        // the other words' articles are as they were
        assert!(asked[2..].iter().all(|id| item(app, session::articles::subject(*id)).is_some()));
    });
}
