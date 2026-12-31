//! What the player heard and typed in: finding it, and how it gets into the
//! sessions and stays there.

use super::*;
use tilde_core::types::OwnState;

fn look_up(app: &TestApp, text: &str) -> tilde_core::types::OwnLookup {
    own_lookup(app.state(), text.into())
}

fn lemmas(words: &[WordHit]) -> Vec<&str> {
    words.iter().map(|w| w.lemma.as_str()).collect()
}

pub(super) fn add(app: &TestApp, lemma: &str) -> i64 {
    let word_id = word_id(app, lemma);
    own_add_word(app.state(), word_id, None).unwrap();
    word_id
}

fn add_text(app: &TestApp, es: &str, en: &str) -> OwnWord {
    own_add_text(app.state(), es.into(), Some(en.into())).unwrap().word
}

fn state_of(app: &TestApp, es: &str) -> OwnState {
    own_list(app.state()).into_iter().find(|own| own.es == es).unwrap_or_else(|| panic!("no {es}")).state
}

fn text_card(app: &TestApp, es: &str) -> Option<deck::Card> {
    user(app, |conn| deck::load(conn, &session::phrases::subject(es))).unwrap()
}

/// A player who has met the commonest `n` words, none of them due.
pub(super) fn knows(app: &TestApp, n: usize) {
    let words: Vec<i64> = teachable(app)[..n].iter().map(|w| w.word_id).collect();
    user(app, |conn| words.iter().try_for_each(|id| deck::mark_known(conn, *id))).unwrap();
}

/// As if everything so far had happened this many days earlier.
pub(super) fn days_pass(app: &TestApp, days: f64) {
    let s = days * 86400.0;
    user(app, |conn| {
        for table in ["cards", "items"] {
            conn.execute(&format!("UPDATE {table} SET due_ts = due_ts - ?1, last_review_ts = last_review_ts - ?1"), [s])?;
        }
        conn.execute("UPDATE reviews SET ts = ts - ?1", [s])?;
        conn.execute("UPDATE own SET added_ts = added_ts - ?1", [s])
    })
    .unwrap();
}

/// Everything in a session about a text of the player's.
fn about<'a>(start: &'a SessionStart, es: &str) -> Vec<(usize, &'a Round)> {
    let is_about = |round: &Round| match round {
        Round::NewPhrase { phrase, .. }
        | Round::Choice { phrase: Some(phrase), .. }
        | Round::Cloze { phrase: Some(phrase), .. }
        | Round::Build { phrase: Some(phrase), .. }
        | Round::Write { phrase: Some(phrase), .. }
        | Round::ReviewCard { phrase: Some(phrase), .. } => phrase.es == es,
        _ => false,
    };
    start.rounds.iter().enumerate().filter(|(_, round)| is_about(round)).collect()
}

#[test]
fn a_word_is_found_as_it_was_heard() {
    with_app(|app| {
        for (heard, word) in [
            // as it is, with its article, one of its forms, and in English
            ("nevera", "nevera"),
            ("La nevera.", "nevera"),
            ("fuimos", "ir"),
            ("jamon", "jamón"),
            ("fridge", "heladera"),
        ] {
            let found = look_up(app, heard);
            assert!(found.exact && lemmas(&found.words).contains(&word), "{heard}: {:?}", lemmas(&found.words));
        }
        // as it sounded
        for (heard, word) in [
            ("apetese", "apetecer"),
            ("aora", "ahora"),
            ("kiero", "querer"),
            ("gerra", "guerra"),
            ("murselago", "murciélago"),
            ("cocodilo", "cocodrilo"),
            ("ayi", "allí"),
        ] {
            let found = look_up(app, heard);
            assert!(!found.exact, "{heard}");
            assert_eq!(found.words[0].lemma, word, "{heard}: {:?}", lemmas(&found.words));
        }
        // and one that sounds the same is offered beside the one that was typed
        assert_eq!(lemmas(&look_up(app, "ola").words), ["ola", "hola"]);
        // nobody can tell from "a" what else it could be
        assert_eq!(lemmas(&look_up(app, "a").words), ["a"]);
        assert!(look_up(app, " ¿? ").text.is_empty() && look_up(app, " ¿? ").words.is_empty());
    });
}

#[test]
fn a_phrase_is_found_with_what_it_is_made_of() {
    with_app(|app| {
        let phrases = |text| look_up(app, text).phrases.into_iter().map(|p| p.es).collect::<Vec<_>>();
        assert_eq!(phrases("echar de menos"), ["echar de menos"]);
        assert_eq!(phrases("Te echo de menos."), ["echar de menos"]);
        assert_eq!(phrases("of course")[..2], ["por supuesto", "desde luego"]);
        assert_eq!(look_up(app, "echar de menos").meaning.as_deref(), Some("to miss"));

        // a sentence that Tilde has comes with its English, however it is typed
        let beach = look_up(app, "vamos a la playa");
        assert_eq!(beach.meaning.as_deref(), Some("Let's go to the beach."));
        assert_eq!(lemmas(&beach.parts), ["ir", "playa"]);
        // without the words that are in the deck
        add(app, "ir");
        assert_eq!(lemmas(&look_up(app, "vamos a la playa").parts), ["playa"]);

        // English has no Spanish words in it
        let english = look_up(app, "the day before yesterday");
        assert!(english.parts.is_empty() && english.words.is_empty());
        // "la vi" is not the noun "vi"
        assert!(lemmas(&look_up(app, "la vi").parts).contains(&"ver"));
    });
}

#[test]
fn a_word_comes_up_as_something_new_in_the_next_session() {
    with_app(|app| {
        knows(app, 300);
        let word = add(app, "murciélago");
        assert_eq!(state_of(app, "murciélago"), OwnState::Waiting);
        let hit = &word_search(app.state(), "murciélago".into(), 1)[0];
        assert!(hit.own && hit.in_deck && !hit.known);
        // it is new, and no review
        assert_eq!(profile_get(app.state()).reviews_due, 0);
        assert!(session_start(app.state(), SessionKind::ReviewOnly).rounds.is_empty());

        let start = session_start(app.state(), SessionKind::Quick);
        let Round::NewWord { word: card, own: true, .. } = &start.rounds[0] else { panic!("{:?}", start.rounds[0]) };
        assert_eq!(card.word_id, word);
        assert_eq!(quizzed(&start.rounds[1]), [word]);
        // seen and not yet answered, it is still to come
        answer(app, &start, 0, true);
        assert_eq!(state_of(app, "murciélago"), OwnState::Waiting);
        answer(app, &start, 1, true);
        assert_eq!(state_of(app, "murciélago"), OwnState::Learning);
        let next = session_start(app.state(), SessionKind::Quick);
        assert!(!next.rounds.iter().any(|round| matches!(round, Round::NewWord { own: true, .. })));
        // and from now on it is a word like any other
        days_pass(app, 3.0);
        assert_eq!(profile_get(app.state()).reviews_due, 1);
        let review = session_start(app.state(), SessionKind::ReviewOnly);
        assert_eq!(quizzed(&review.rounds[0]), [word]);
    });
}

#[test]
fn a_word_that_is_known_can_be_seen_again() {
    with_app(|app| {
        knows(app, 300);
        let word = add(app, "casa");
        assert_eq!(state_of(app, "casa"), OwnState::Waiting);
        let start = session_start(app.state(), SessionKind::Quick);
        assert!(matches!(&start.rounds[0], Round::NewWord { word: card, own: true, .. } if card.word_id == word));
        answer(app, &start, 0, true);
        answer(app, &start, 1, true);
        // what was known of it was kept
        assert_eq!(state_of(app, "casa"), OwnState::Known);
        // asked for once more, it waits once more, and is on the list once
        own_add_word(app.state(), word, Some("mi casa".into())).unwrap();
        let list = own_list(app.state());
        assert_eq!((list.len(), list[0].es.as_str(), list[0].state), (1, "mi casa", OwnState::Waiting));
        // "Ya me la sé" is an answer too
        let start = session_start(app.state(), SessionKind::Quick);
        submit(app, &start, 0, true, 1000, Some(4)).unwrap();
        assert_eq!(state_of(app, "mi casa"), OwnState::Known);
    });
}

#[test]
fn the_common_words_keep_a_place_beside_theirs() {
    with_app(|app| {
        knows(app, 100);
        for lemma in ["nevera", "murciélago", "cuchara", "cocodrilo", "apetecer", "jamón", "madrugar"] {
            add(app, lemma);
        }
        let new_words = |kind| -> Vec<(String, bool)> {
            let rounds = session_start(app.state(), kind).rounds;
            rounds.into_iter().filter_map(|r| if let Round::NewWord { word, own, .. } = r { Some((word.lemma, own)) } else { None }).collect()
        };
        let new = new_words(SessionKind::Standard);
        // the last one first, which is what they have in mind; then those that
        // have waited longest
        assert_eq!(new[..2], [("madrugar".to_string(), true), ("nevera".to_string(), true)]);
        assert_eq!(new.iter().map(|(_, own)| *own).collect::<Vec<_>>(), [true, true, false]);
        assert_eq!(new_words(SessionKind::Deep).iter().filter(|(_, own)| *own).count(), 4);
        // Home promises as many as there are
        let promised = profile_get(app.state()).new_words_by_kind;
        assert_eq!((promised["standard"], promised["deep"]), (3, 6));
        // none of them is played with before it has been shown
        let theirs: HashSet<i64> = own_list(app.state()).iter().filter_map(|own| Some(own.word.as_ref()?.word_id)).collect();
        for kind in [SessionKind::Standard, SessionKind::Deep, SessionKind::Sidecar] {
            let mut shown = HashSet::new();
            for round in session_start(app.state(), kind).rounds {
                if let Round::NewWord { word, .. } = &round {
                    shown.insert(word.word_id);
                }
                assert!(quizzed(&round).iter().all(|word| !theirs.contains(word) || shown.contains(word)), "{round:?}");
            }
        }
    });
}

#[test]
fn a_text_of_their_own_is_asked_about_until_it_can_be_written() {
    for (es, en, last) in [("¡qué guay!", "how cool!", "write"), ("estoy hasta las narices", "I'm fed up", "build")] {
        with_app(move |app| {
            knows(app, 300);
            let own = add_text(app, es, en);
            assert_eq!((own.state, own.word.is_none(), own.en.as_deref()), (OwnState::Waiting, true, Some(en)));
            let start = session_start(app.state(), SessionKind::Quick);
            assert!(matches!(&start.rounds[0], Round::NewPhrase { phrase, own: true, .. } if phrase.es == es && phrase.en == en));
            assert_eq!(about(&start, es).len(), 2);
            answer(app, &start, 0, true);
            answer(app, &start, 1, true);
            assert_eq!(state_of(app, es), OwnState::Learning);
            assert_eq!(text_card(app, es).unwrap().reps, 1);

            // it was right on an earlier day, so now it is theirs to write
            days_pass(app, 3.0);
            assert_eq!(profile_get(app.state()).reviews_due, 1);
            let ask = || session_start(app.state(), SessionKind::ReviewOnly);
            let review = ask();
            let kind = |round: &Round| serde_json::to_value(round).unwrap()["type"].as_str().unwrap().to_string();
            assert_eq!(kind(about(&review, es)[0].1), last);
            answer(app, &review, 0, true);
            assert_eq!((profile_get(app.state()).reviews_due, text_card(app, es).unwrap().reps), (0, 2));
            // forgotten, it is a card to turn over again
            user(app, |conn| deck::grade(conn, session::phrases::subject(es), 1, None)).unwrap();
            user(app, |conn| conn.execute("UPDATE items SET stability = 0.4", [])).unwrap();
            days_pass(app, 5.0);
            let again = ask();
            assert_eq!(kind(about(&again, es)[0].1), "review_card");
            submit(app, &again, 0, true, 1000, Some(3)).unwrap();
            assert_eq!(text_card(app, es).unwrap().reps, 4);
            // no word was graded for any of it
            assert_eq!(count(app, "reviews"), 0);
        });
    }
}

#[test]
fn a_long_text_stays_a_card_to_turn_over() {
    with_app(|app| {
        knows(app, 300);
        let es = "a quien madruga Dios le ayuda, pero yo no madrugo ni aunque me lo pida toda la familia";
        add_text(app, es, "the early bird catches the worm, but not me");
        let start = session_start(app.state(), SessionKind::Quick);
        assert!(matches!(about(&start, es)[..], [(0, Round::NewPhrase { .. }), (1, Round::Choice { .. })]));
        answer(app, &start, 0, true);
        answer(app, &start, 1, true);
        for days in [3.0, 30.0] {
            days_pass(app, days);
            let review = session_start(app.state(), SessionKind::ReviewOnly);
            assert!(matches!(about(&review, es)[..], [(0, Round::ReviewCard { .. })]));
            submit(app, &review, 0, true, 1000, Some(3)).unwrap();
        }
    });
}

#[test]
fn their_texts_share_the_reviews_with_the_words() {
    with_app(|app| {
        knows(app, 300);
        for i in 0..5 {
            let es = ["qué guay", "venga ya", "menudo lío", "ni de broma", "al loro"][i];
            add_text(app, es, &format!("meaning {i}"));
            user(app, |conn| deck::grade(conn, session::phrases::subject(es), 3, None)).unwrap();
        }
        let shares = |kind| {
            let rounds = session_start(app.state(), kind).rounds;
            let count = |theirs: bool| rounds.iter().filter(|r| matches!(r, Round::ReviewCard { word_id, .. } if (*word_id == 0) == theirs)).count();
            // two words or fewer are written once they have stuck
            (count(true) + rounds.iter().filter(|r| matches!(r, Round::Write { word_id: 0, .. } | Round::Build { word_id: 0, .. })).count(), count(false))
        };
        // nothing but theirs is due
        days_pass(app, 10.0);
        assert_eq!((shares(SessionKind::Standard), shares(SessionKind::ReviewOnly)), ((5, 0), (5, 0)));
        // everything is: half at most, and all of them where there is room
        days_pass(app, 300.0);
        assert_eq!((shares(SessionKind::Standard), shares(SessionKind::ReviewOnly)), ((4, 3), (5, 15)));
    });
}

#[test]
fn a_phrase_that_the_dictionary_has_joins_the_others() {
    with_app(|app| {
        knows(app, 300);
        // as it was typed, it is the dictionary's
        let own = add_text(app, "¡Echar de menos!", "to miss someone");
        assert_eq!(own.es, "echar de menos");
        let start = session_start(app.state(), SessionKind::Standard);
        assert!(matches!(&start.rounds[0], Round::NewPhrase { own: true, .. }));
        assert_eq!(about(&start, "echar de menos").len(), 2);
        answer(app, &start, 0, true);
        answer(app, &start, 1, true);
        days_pass(app, 3.0);
        // it is due with the set phrases, and counted once
        let profile = profile_get(app.state());
        assert_eq!((profile.articles_phrases_due, profile.reviews_due), (1, 0));
        assert_eq!(about(&session_start(app.state(), SessionKind::ArticlesPhrases), "echar de menos").len(), 1);
    });
}

#[test]
fn a_text_without_a_meaning_waits_for_one() {
    with_app(|app| {
        knows(app, 300);
        let own = own_add_text(app.state(), "sobremesa".into(), Some("  ".into())).unwrap().word;
        assert_eq!((own.state, own.en), (OwnState::NoMeaning, None));
        let start = session_start(app.state(), SessionKind::Quick);
        assert!(about(&start, "sobremesa").is_empty());
        let edited = own_edit_text(app.state(), own.id, "la sobremesa".into(), Some("the chat after a meal".into())).unwrap();
        assert_eq!((edited.id, edited.es.as_str(), edited.state), (own.id, "la sobremesa", OwnState::Waiting));
        assert_eq!(about(&session_start(app.state(), SessionKind::Quick), "la sobremesa").len(), 2);

        // what has been learned stays with a text that is corrected
        let start = session_start(app.state(), SessionKind::Quick);
        answer(app, &start, 0, true);
        answer(app, &start, 1, true);
        own_edit_text(app.state(), own.id, "¡la sobremesa!".into(), edited.en).unwrap();
        assert!(text_card(app, "la sobremesa").is_none() && text_card(app, "¡la sobremesa!").unwrap().reps == 1);
        // one text is on the list once, and one that is no longer there can't be changed
        let other = add_text(app, "qué guay", "how cool");
        assert!(own_edit_text(app.state(), other.id, "La sobremesa".into(), None).is_err());
        assert_eq!(add_text(app, "¡Qué guay!", "how cool!").id, other.id);
        own_remove(app.state(), other.id).unwrap();
        assert!(own_edit_text(app.state(), other.id, "qué guay".into(), None).is_err());
        assert!(own_add_text(app.state(), " ¡! ".into(), Some("nothing".into())).is_err());
        assert_eq!(count(app, "own"), 1);
    });
}

#[test]
fn taking_something_off_the_list_forgets_nothing() {
    with_app(|app| {
        knows(app, 300);
        let word = add(app, "murciélago");
        add_text(app, "qué guay", "how cool");
        let id = |es: &str| own_list(app.state()).into_iter().find(|own| own.es == es).unwrap().id;
        // never asked about: gone, as if it had never been typed in
        own_remove(app.state(), id("murciélago")).unwrap();
        assert!(!word_detail(app.state(), word).unwrap().word.in_deck);
        // asked about: the word stays in the deck, and the text is remembered
        // if it comes back
        add(app, "murciélago");
        let start = session_start(app.state(), SessionKind::Quick);
        for i in 0..4 {
            answer(app, &start, i, true);
        }
        own_remove(app.state(), id("murciélago")).unwrap();
        own_remove(app.state(), id("qué guay")).unwrap();
        let hit = word_detail(app.state(), word).unwrap().word;
        assert!(hit.in_deck && !hit.own);
        assert_eq!(text_card(app, "qué guay").unwrap().reps, 1);
        days_pass(app, 5.0);
        assert!(about(&session_start(app.state(), SessionKind::ReviewOnly), "qué guay").is_empty());
        // twice is no error
        own_remove(app.state(), 1).unwrap();
        // "Reiniciar" starts a word over, and it is still theirs
        add(app, "murciélago");
        word_reset(app.state(), word).unwrap();
        assert_eq!(state_of(app, "murciélago"), OwnState::Waiting);
        let start = session_start(app.state(), SessionKind::Quick);
        assert!(matches!(&start.rounds[0], Round::NewWord { word: card, own: true, .. } if card.word_id == word));
        // a new start for everything takes the list too
        progress_reset(app.state()).unwrap();
        assert!(own_list(app.state()).is_empty());
    });
}

#[test]
fn the_first_one_earns_a_badge() {
    with_app(|app| {
        let first = own_add_text(app.state(), "qué guay".into(), None).unwrap();
        assert_eq!(first.new_badges.iter().map(|b| b.id.as_str()).collect::<Vec<_>>(), ["own-first"]);
        assert!(own_add_word(app.state(), word_id(app, "casa"), None).unwrap().new_badges.is_empty());
    });
}

#[test]
fn their_texts_are_said_aloud_once_they_have_stuck() {
    let with_a_voice = || mock_app_speaking(speaking::silent_voice);
    with(with_a_voice, |app| {
        knows(app, 300);
        for (es, en) in [("estoy hasta las narices", "I'm fed up"), ("qué guay", "how cool")] {
            add_text(app, es, en);
        }
        let own_said = |kind| {
            let start = super::super::session_start(app.state(), kind, Some(true));
            start.rounds.iter().filter(|r| matches!(r, Round::Speak { word_id: 0, .. })).count()
        };
        assert_eq!(own_said(SessionKind::Speaking), 0);
        let start = session_start(app.state(), SessionKind::Quick);
        for i in 0..4 {
            answer(app, &start, i, true);
        }
        days_pass(app, 1.0);
        assert_eq!(own_said(SessionKind::Speaking), 2);
        // now and then in an ordinary session, and never without a microphone
        assert!((0..40).any(|_| own_said(SessionKind::Quick) == 1));
        let quiet = session_start(app.state(), SessionKind::Quick);
        assert!(!quiet.rounds.iter().any(|r| matches!(r, Round::Speak { .. })));
    });
}
