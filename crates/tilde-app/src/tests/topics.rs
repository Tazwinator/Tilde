//! The topics a player picks, through the commands the page uses.

use super::own::{add, knows};
use super::*;
use tilde_core::types::{TopicInfo, TopicShare};

/// The new words of a session: each with the topic that brought it.
fn new_words(start: &SessionStart) -> Vec<(String, Option<String>)> {
    let new = start.rounds.iter().filter_map(|round| match round {
        Round::NewWord { word, topic, .. } => Some((word.lemma.clone(), topic.as_ref().map(|topic| topic.es.clone()))),
        _ => None,
    });
    new.collect()
}

fn choose(app: &TestApp, on: &[&str], share: TopicShare) {
    let chosen = topics_choose(app.state(), on.iter().map(|key| key.to_string()).collect(), share).unwrap();
    let are_on: Vec<&str> = chosen.topics.iter().filter(|t| t.on).map(|t| t.key.as_str()).collect();
    assert_eq!(are_on.len(), on.len());
}

fn topic(app: &TestApp, key: &str) -> TopicInfo {
    topics_list(app.state()).topics.into_iter().find(|t| t.key == key).unwrap()
}

#[test]
fn none_is_on_until_the_player_says_so() {
    with_app(|app| {
        knows(app, 300);
        assert!(topics_list(app.state()).topics.iter().all(|topic| !topic.on));
        let new = new_words(&session_start(app.state(), SessionKind::Deep));
        assert!(!new.is_empty() && new.iter().all(|(_, topic)| topic.is_none()));
    });
}

#[test]
fn topics_share_the_places_and_leave_some_to_the_commonest() {
    with_app(|app| {
        knows(app, 300);
        let brought = |share: TopicShare, on: &[&str]| {
            choose(app, on, share);
            let new = new_words(&session_start(app.state(), SessionKind::Deep));
            let topics: Vec<String> = new.iter().filter_map(|(_, topic)| topic.clone()).collect();
            (new.len(), topics)
        };
        let (all, little) = brought(TopicShare::Little, &["comida"]);
        let (_, half) = brought(TopicShare::Half, &["comida"]);
        let (_, most) = brought(TopicShare::Most, &["comida"]);
        assert!(!little.is_empty() && little.len() < half.len() && half.len() < most.len() && most.len() < all, "{all}: {little:?} {half:?} {most:?}");
        assert!(most.iter().all(|topic| topic == "🍳 Comida y cocina"));

        // several at once: each has its turn
        let (_, mixed) = brought(TopicShare::Most, &["comida", "casa", "cotilleo"]);
        let each: HashSet<&String> = mixed.iter().collect();
        assert_eq!(each.len(), mixed.len().min(3), "{mixed:?}");

        // and off again
        let (_, none) = brought(TopicShare::Most, &[]);
        assert!(none.is_empty());
    });
}

#[test]
fn switching_topics_changes_nothing_that_was_learned() {
    with_app(|app| {
        knows(app, 50);
        choose(app, &["casa"], TopicShare::Most);
        let start = session_start(app.state(), SessionKind::Quick);
        let from_casa = new_words(&start).into_iter().filter(|(_, topic)| topic.is_some()).count();
        assert!(from_casa > 0);
        let before = topic(app, "casa").met;
        for i in 0..start.rounds.len() {
            answer(app, &start, i, true);
        }
        assert_eq!(topic(app, "casa").met, before + from_casa);

        let cards = |app: &TestApp| {
            let conn = app.state().user.locked();
            let mut stmt = conn.prepare("SELECT word_id, stability, due_ts, reps FROM cards ORDER BY word_id").unwrap();
            let rows = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, f64>(1)?, r.get::<_, f64>(2)?, r.get::<_, i64>(3)?))).unwrap();
            rows.map(Result::unwrap).collect::<Vec<_>>()
        };
        let learned = cards(app);
        choose(app, &["viajes", "salud"], TopicShare::Little);
        choose(app, &[], TopicShare::Half);
        let word = topic_get(app.state(), "casa".into()).unwrap().words[0].word_id;
        topic_set_word(app.state(), "casa".into(), word, false).unwrap();
        assert_eq!(cards(app), learned);
    });
}

#[test]
fn a_word_taken_out_of_a_topic_is_not_brought_by_it() {
    with_app(|app| {
        knows(app, 300);
        choose(app, &["cotilleo"], TopicShare::Most);
        let first = new_words(&session_start(app.state(), SessionKind::Quick)).into_iter().find(|(_, topic)| topic.is_some()).unwrap().0;
        let word = word_id(app, &first);
        let changed = topic_set_word(app.state(), "cotilleo".into(), word, false).unwrap();
        assert_eq!(changed.left_out.iter().map(|w| w.word_id).collect::<Vec<_>>(), [word]);
        for _ in 0..3 {
            let new = new_words(&session_start(app.state(), SessionKind::Deep));
            assert!(!new.iter().any(|(lemma, topic)| *lemma == first && topic.is_some()));
        }
        let back = topic_set_word(app.state(), "cotilleo".into(), word, true).unwrap();
        assert!(back.left_out.is_empty() && back.words.iter().any(|w| w.word_id == word));
    });
}

#[test]
fn a_topic_of_their_own_works_like_any_other() {
    with_app(|app| {
        knows(app, 300);
        assert!(topic_create(app.state(), "  ".into(), "🐶".into()).is_err());
        let mine = topic_create(app.state(), " Mi  perro ".into(), "🐶".into()).unwrap().topic;
        assert_eq!((mine.title.es.as_str(), mine.on, mine.own, mine.total), ("Mi perro", true, true, 0));
        // with no words yet it takes no place
        assert!(new_words(&session_start(app.state(), SessionKind::Quick)).iter().all(|(_, topic)| topic.is_none()));

        topic_set_word(app.state(), mine.key.clone(), word_id(app, "ladrar"), true).unwrap();
        let new = new_words(&session_start(app.state(), SessionKind::Quick));
        assert!(new.contains(&("ladrar".into(), Some("🐶 Mi perro".into()))), "{new:?}");

        let renamed = topic_rename(app.state(), mine.key.clone(), "Toby".into(), "🦴".into()).unwrap();
        assert_eq!((renamed.topic.title.es.as_str(), renamed.words.len()), ("Toby", 1));
        topic_delete(app.state(), mine.key.clone()).unwrap();
        assert!(topic_get(app.state(), mine.key.clone()).is_err() && topic_delete(app.state(), mine.key).is_err());
        assert!(topics_list(app.state()).topics.iter().all(|topic| !topic.own));
        // Tilde's own can't be deleted
        topic_delete(app.state(), "casa".into()).unwrap();
        assert_eq!(topic(app, "casa").key, "casa");
    });
}

#[test]
fn what_they_typed_in_comes_before_their_topics() {
    with_app(|app| {
        knows(app, 300);
        choose(app, &["comida"], TopicShare::Most);
        add(app, "murciélago");
        let start = session_start(app.state(), SessionKind::Deep);
        assert!(matches!(&start.rounds[0], Round::NewWord { word, own: true, topic: None, .. } if word.lemma == "murciélago"));
        assert!(new_words(&start).iter().any(|(_, topic)| topic.is_some()));
    });
}
