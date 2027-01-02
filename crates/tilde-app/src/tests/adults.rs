//! The words and the sentences that are only for adults: taught in sessions of
//! their own, and in no others.

use super::own::{add, days_pass, knows};
use super::speaking::silent_voice;
use super::*;
use crate::adults;
use crate::content::ContentDb;
use tilde_core::types::{Round, TopicShare, WordCard};

/// A session, on a page with a microphone.
fn start(app: &TestApp, kind: SessionKind) -> SessionStart {
    super::super::session_start(app.state(), kind, Some(true))
}

/// The words that the sessions for adults teach: the ones to use, and slurs.
fn adult_words(app: &TestApp) -> (Vec<WordCard>, Vec<WordCard>) {
    let words = app.state().content.lock().unwrap().adult_words();
    words.into_iter().partition(|word| !adults::is_slur(&word.lemma))
}

/// A player who has met all of these, and is to be asked about them now.
fn has_met(app: &TestApp, words: &[WordCard]) {
    user(app, |conn| words.iter().try_for_each(|word| deck::introduce(conn, word.word_id))).unwrap();
}

/// Every Spanish text of a round.
fn spanish(round: &Round) -> Vec<String> {
    let some = |texts: &[&Option<String>]| texts.iter().filter_map(|text| (*text).clone()).collect::<Vec<_>>();
    match round {
        Round::NewWord { word, example_es, .. } => [vec![word.lemma.clone()], some(&[example_es])].concat(),
        Round::NewPhrase { phrase, example_es, .. } => [vec![phrase.es.clone()], some(&[example_es])].concat(),
        Round::TrickyWord { word, example_es, synonyms, mixed_up, .. } => {
            let other = mixed_up.iter().flat_map(|other| [vec![other.word.lemma.clone()], some(&[&other.example_es])].concat()).collect();
            [vec![word.lemma.clone()], some(&[example_es]), synonyms.clone(), other].concat()
        }
        Round::Choice { prompt, prompt_lang, options, .. } => if prompt_lang == "es" { vec![prompt.clone()] } else { options.clone() },
        Round::Article { noun, .. } => vec![noun.clone()],
        Round::Match { pairs, .. } => pairs.iter().map(|pair| pair.es.clone()).collect(),
        Round::Listen { es, options, .. } => [vec![es.clone()], options.clone()].concat(),
        Round::ListenType { sentence_es, .. } | Round::Build { sentence_es, .. } | Round::Speak { sentence_es, .. } => vec![sentence_es.clone()],
        Round::Cloze { sentence_es, options, .. } => [vec![sentence_es.clone()], options.clone()].concat(),
        Round::Conjugation { verb, answer, .. } => vec![verb.clone(), answer.clone()],
        Round::Write { answer, sentence_es, .. } => [vec![answer.clone()], some(&[sentence_es])].concat(),
        Round::ReviewCard { es, example_es, .. } => [vec![es.clone()], some(&[example_es])].concat(),
    }
}

/// What in these rounds is only for adults.
fn rude(app: &TestApp, start: &SessionStart) -> Vec<String> {
    let content = app.state().content.lock().unwrap();
    start.rounds.iter().flat_map(spanish).filter(|text| adults::is_text(&content, text)).collect()
}

fn new_words(start: &SessionStart) -> Vec<&str> {
    start.rounds.iter().filter_map(|round| if let Round::NewWord { word, .. } = round { Some(word.lemma.as_str()) } else { None }).collect()
}

fn plays(app: &TestApp, start: &SessionStart) {
    for i in 0..start.rounds.len() {
        answer(app, start, i, true);
    }
}

const OTHERS: [SessionKind; 8] = [
    SessionKind::Quick,
    SessionKind::Standard,
    SessionKind::Deep,
    SessionKind::Sidecar,
    SessionKind::ReviewOnly,
    SessionKind::ArticlesPhrases,
    SessionKind::Speaking,
    SessionKind::TrickyWords,
];

#[test]
fn nothing_for_adults_is_in_any_other_session_nor_counted_on_home() {
    let app = mock_app_speaking(silent_voice);
    let app = &app;
    knows(app, 300);
    let plain = profile_get(app.state());
    // one who has met every one of these words: some are known, some are due,
    // and some were missed again and again
    let (words, slurs) = adult_words(app);
    let all = [words, slurs].concat();
    has_met(app, &all);
    user(app, |conn| {
        for (i, word) in all.iter().enumerate() {
            match i % 3 {
                0 => deck::mark_known(conn, word.word_id).unwrap(),
                1 => (0..3).for_each(|_| drop(deck::grade(conn, deck::Subject::Word(word.word_id), 1, None).unwrap())),
                _ => {}
            }
        }
    });
    days_pass(app, 5.0);
    // who typed some in, and has a topic of them that is on
    add(app, "joder");
    own_add_text(app.state(), "¡Menudo coñazo de día!".into(), Some("What a drag of a day!".into())).unwrap();
    let topic = topic_create(app.state(), "Bares".into(), "🍻".into()).unwrap().topic.key;
    for lemma in ["mierda", "puta", "cerveza"] {
        topic_set_word(app.state(), topic.clone(), word_id(app, lemma), true).unwrap();
    }
    topics_choose(app.state(), vec![topic], TopicShare::Most).unwrap();

    for kind in OTHERS {
        for _ in 0..3 {
            let start = start(app, kind);
            assert_eq!(rude(app, &start), Vec::<String>::new(), "{kind:?}");
            assert!(start.rounds.iter().all(|round| !matches!(round, Round::NewWord { adult_note: Some(_), .. } | Round::ReviewCard { adult_note: Some(_), .. })));
        }
    }
    let home = profile_get(app.state());
    assert_eq!((home.words_known, home.words_learning), (plain.words_known, plain.words_learning));
    // the 300 are due by now or not, but none of the others is among them
    let due = user(app, |conn| deck::due_card_ids(conn, app.state().content.lock().unwrap().word_ids(), usize::MAX).len());
    assert_eq!((home.reviews_due, home.tricky_words), (due as i64, 0));
    assert!(home.adults_due > 10, "{}", home.adults_due);
    let progress = progress_get(app.state());
    let content = app.state().content.lock().unwrap();
    assert!(!progress.sentences.is_empty() && progress.sentences.iter().all(|s| !adults::is_text(&content, &s.es)));
}

#[test]
fn a_session_for_adults_teaches_three_and_asks_about_them_again() {
    let app = &mock_app_speaking(silent_voice);
    let home = profile_get(app.state());
    assert_eq!((home.adults_due, home.new_words_by_kind["adults"]), (0, 3));

    // for one who starts with it too
    let first = start(app, SessionKind::Adults);
    let taught: Vec<String> = new_words(&first).into_iter().map(String::from).collect();
    let (words, _) = adult_words(app);
    assert_eq!(taught, words[..3].iter().map(|word| word.lemma.clone()).collect::<Vec<_>>());
    for (i, round) in first.rounds[..6].iter().enumerate() {
        match round {
            Round::NewWord { adult_note, example_es, example_en, own: false, topic: None, .. } => {
                assert!(i % 2 == 0 && adult_note.is_some() && example_es.is_some() && example_en.is_some(), "{round:?}");
            }
            Round::Choice { prompt, options, .. } => assert!(*prompt == taught[i / 2] && options.len() == 4, "{round:?}"),
            _ => panic!("{round:?}"),
        }
    }
    plays(app, &first);
    let home = profile_get(app.state());
    assert_eq!((home.words_known, home.words_learning, home.reviews_due, home.adults_due), (0, 0, 0, 0));
    assert!(home.xp > 0);

    days_pass(app, 4.0);
    let home = profile_get(app.state());
    assert_eq!((home.reviews_due, home.adults_due), (0, 3));
    let second = start(app, SessionKind::Adults);
    let asked = |lemma: &String| second.rounds.iter().any(|round| matches!(round, Round::ReviewCard { es, adult_note: Some(_), .. } if es == lemma));
    assert!(taught.iter().all(asked));
    assert!(new_words(&second).iter().all(|lemma| !taught.contains(&lemma.to_string())));
}

/// "joder" is "damn!" on its card, and somebody who knew better said that it
/// was wrong there: the example next to it has to be of what the card says.
#[test]
fn the_example_on_a_card_means_what_the_card_says() {
    let app = &mock_app_speaking(silent_voice);
    let first = start(app, SessionKind::Adults);
    let example = |lemma: &str| {
        first.rounds.iter().find_map(|round| match round {
            Round::NewWord { word, example_en, .. } if word.lemma == lemma => example_en.clone(),
            _ => None,
        })
    };
    let joder = example("joder").expect("it is among the first three");
    assert!(joder.contains("Damn") || joder.contains("Fuck"), "{joder}");

    let mut looked_at = 0;
    for _ in 0..8 {
        let session = start(app, SessionKind::Adults);
        let mut met = Vec::new();
        for round in &session.rounds {
            let Round::NewWord { word, example_es: Some(example), .. } = round else { continue };
            met.push(word.clone());
            let content = app.state().content.lock().unwrap();
            let mut shown = content.conn.prepare(
                "SELECT s.es FROM sentences s JOIN sentence_links l ON l.sentence_id = s.id WHERE l.word_id = ?1 AND l.quality = 0",
            ).unwrap();
            let shown: Vec<String> = shown.query_map([word.word_id], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
            // one of a single word is no example
            let shown: Vec<&String> = shown.iter().filter(|es| es.trim().contains(' ')).collect();
            looked_at += usize::from(!shown.is_empty());
            assert!(shown.is_empty() || shown.contains(&example), "{} ({:?}): {example}", word.lemma, word.gloss_en);
        }
        has_met(app, &met);
    }
    assert!(looked_at >= 15, "only {looked_at}");
}

#[test]
fn its_sentences_are_rude_and_are_not_graded() {
    let app = &mock_app_speaking(silent_voice);
    knows(app, 800);
    let mut seen: HashSet<String> = HashSet::new();
    for _ in 0..6 {
        let start = start(app, SessionKind::Adults);
        let mut asked = 0;
        for (i, round) in start.rounds.iter().enumerate() {
            let Round::Choice { word_id: 0, prompt, prompt_lang, options, answer_index, .. } = round else { continue };
            asked += 1;
            seen.insert(prompt.clone());
            let content = app.state().content.lock().unwrap();
            let id: i64 = content.conn.query_row("SELECT id FROM sentences WHERE es = ?1", [prompt], |r| r.get(0)).unwrap();
            assert!(prompt_lang == "es" && adults::sentences(&content.conn).unwrap().contains(&id), "{prompt}");
            assert_eq!(options.iter().collect::<HashSet<_>>().len(), 4, "{options:?}");
            let en: Vec<String> = content.conn.prepare("SELECT en FROM sentences WHERE es = ?1").unwrap().query_map([prompt], |r| r.get(0)).unwrap().map(Result::unwrap).collect();
            assert!(en.contains(&options[*answer_index as usize]), "{prompt}: {en:?}");
            drop(content);
            let (cards, items) = (count(app, "reviews"), count(app, "items"));
            answer(app, &start, i, false);
            assert_eq!((count(app, "reviews"), count(app, "items")), (cards, items));
        }
        assert_eq!(asked, 3);
        assert!(matches!(start.rounds.last(), Some(Round::Choice { word_id: 0, .. })), "one to end with");
    }
    assert!(seen.len() > 10, "not the same ones again and again: {seen:?}");
}

#[test]
fn a_slur_is_explained_and_never_practised() {
    let app = &mock_app_speaking(silent_voice);
    knows(app, 1000);
    let (words, slurs) = adult_words(app);
    let is_slur = |id: i64| slurs.iter().any(|slur| slur.word_id == id);
    // none while there are others to learn
    assert!((0..3).all(|_| new_words(&start(app, SessionKind::Adults)).iter().all(|lemma| !adults::is_slur(lemma))));
    has_met(app, &words);
    // then one at a time, and it says who it hurts
    let first = start(app, SessionKind::Adults);
    let Round::NewWord { word, adult_note: Some(note), example_es: None, .. } = &first.rounds[0] else { panic!("{:?}", first.rounds[0]) };
    assert!(is_slur(word.word_id) && note.against.is_some() && note.strength.is_none());
    assert_eq!(new_words(&first).len(), 1);
    assert_eq!(profile_get(app.state()).new_words_by_kind["adults"], 1);

    // for one who has met them all and knows them well, so that any game may come
    let all = [words.clone(), slurs.clone()].concat();
    user(app, |conn| all.iter().try_for_each(|word| deck::mark_known(conn, word.word_id))).unwrap();
    let lemmas: HashSet<&str> = slurs.iter().map(|slur| slur.lemma.as_str()).collect();
    let mut cards = 0;
    for round in 0..12 {
        if round == 6 {
            user(app, |conn| slurs.iter().try_for_each(|slur| deck::reset(conn, slur.word_id).and_then(|_| deck::introduce(conn, slur.word_id)))).unwrap();
        }
        for round in &start(app, SessionKind::Adults).rounds {
            match round {
                Round::ReviewCard { word_id, example_es, adult_note, .. } if is_slur(*word_id) => {
                    cards += 1;
                    assert!(example_es.is_none() && adult_note.as_ref().is_some_and(|note| note.against.is_some()));
                }
                round => {
                    let content = app.state().content.lock().unwrap();
                    let said = spanish(round);
                    let words = said.iter().flat_map(|text| tilde_core::srt::tokenize_es(text));
                    let ids = words.flat_map(|word| tilde_core::srt::WordMatcher::lookup(&*content, &word));
                    let slur = ids.filter_map(|id| content.word(id)).find(|word| lemmas.contains(word.lemma.as_str()));
                    assert!(slur.is_none(), "{slur:?} in {round:?}");
                }
            }
        }
    }
    assert!(cards > 0, "they come back to be remembered");
}

#[test]
fn what_the_player_typed_in_waits_for_its_own_kind_of_session() {
    let app = &mock_app_speaking(silent_voice);
    knows(app, 100);
    let culo = add(app, "joder");
    let casa = add(app, "murciélago");
    own_add_text(app.state(), "¡Menudo coñazo!".into(), Some("What a drag!".into())).unwrap();
    let mine = |es: &str| own_list(app.state()).into_iter().find(|own| own.es == es).unwrap();
    assert!(mine("joder").adult && mine("¡Menudo coñazo!").adult && !mine("murciélago").adult);
    assert!(mine("joder").word.unwrap().adult);

    let ordinary = start(app, SessionKind::Quick);
    assert!(matches!(&ordinary.rounds[0], Round::NewWord { word, own: true, .. } if word.word_id == casa));
    assert_eq!(rude(app, &ordinary), Vec::<String>::new());

    let theirs = start(app, SessionKind::Adults);
    assert!(matches!(&theirs.rounds[0], Round::NewPhrase { phrase, own: true, .. } if phrase.es == "¡Menudo coñazo!"));
    assert!(matches!(&theirs.rounds[2], Round::NewWord { word, own: true, adult_note: Some(_), .. } if word.word_id == culo));
    assert_eq!(new_words(&theirs).len(), 2, "with what they typed in there are three");
    assert!(!new_words(&theirs).contains(&"murciélago"));
    plays(app, &theirs);
    days_pass(app, 4.0);
    assert_eq!(profile_get(app.state()).adults_due, 3);
}

#[test]
fn the_dictionary_has_them_with_what_to_know() {
    let app = &mock_app();
    let detail = word_detail(app.state(), word_id(app, "cabrón")).unwrap();
    assert!(detail.word.adult && detail.adult_note.is_some_and(|note| note.strength == Some(2)) && !detail.sentences.is_empty());
    let detail = word_detail(app.state(), word_id(app, "perro")).unwrap();
    assert!(!detail.word.adult && detail.adult_note.is_none());
    // found by whoever looks for one, and by nobody else
    assert!(word_search(app.state(), "mierda".into(), 5)[0].adult);
    assert!(word_search(app.state(), String::new(), 2000).iter().all(|hit| !hit.adult));
    // what a harmless word is used in is harmless too
    let content = app.state().content.lock().unwrap();
    let perro = content.word_ids_by_lemma("perro")[0];
    assert!(content.sentences_for_word(perro, usize::MAX).iter().all(|s| !adults::is_text(&content, &s.es)));
    drop(content);
    // and marking one as known works as with any other
    let id = word_id(app, "mierda");
    word_mark_known(app.state(), id).unwrap();
    assert!(word_detail(app.state(), id).unwrap().word.known);
}

/// The bundled dictionary with sentences and set phrases that are marked
/// themselves, as a later build has them.
#[test]
fn what_the_dictionary_marks_is_for_adults_whatever_its_words() {
    let dir = fresh_app_dir();
    let path = dir.join("content.db");
    std::fs::copy(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db"), &path).unwrap();
    let edit = rusqlite::Connection::open(&path).unwrap();
    for table in ["sentences", "phrases"] {
        // there already, in a build that has marks
        let _ = edit.execute(&format!("ALTER TABLE {table} ADD COLUMN register TEXT"), []);
    }
    edit.execute("UPDATE sentences SET register = 'vulgar' WHERE es = 'Hay otra forma.'", []).unwrap();
    edit.execute("UPDATE phrases SET register = 'vulgar' WHERE es = 'echar de menos'", []).unwrap();
    drop(edit);

    let content = ContentDb::open(&path).unwrap();
    let index = content.reading();
    let everything: HashSet<i64> = content.word_ids().union(content.adult_ids()).copied().collect();
    let open = crate::tenses::TenseSet::ALL;
    let reads = |reader: &crate::reading::Reader, es: &str| {
        let id: i64 = content.conn.query_row("SELECT id FROM sentences WHERE es = ?1", [es], |r| r.get(0)).unwrap();
        content.word_ids().iter().any(|word| reader.examples(*word).iter().any(|s| s.sentence_id == id))
    };
    let (ordinary, adults) = (crate::reading::Reader::new(&index, everything.clone(), open), crate::reading::Reader::for_adults(&index, everything, open));
    assert!(reads(&adults, "Hay otra forma.") && !reads(&ordinary, "Hay otra forma."));
    assert!(reads(&ordinary, "Ayúdame, por favor."));
    let has = |reader: &crate::reading::Reader, es: &str| reader.phrases().any(|phrase| phrase.phrase.es == es);
    assert!(has(&adults, "echar de menos") && !has(&ordinary, "echar de menos") && has(&ordinary, "tener razón"));
    assert!(index.phrases().iter().all(|phrase| phrase.adult == adults::is_text(&content, &phrase.phrase.es)));
    let echar = content.word_ids_by_lemma("echar")[0];
    assert!(content.phrases_of(echar, usize::MAX).iter().all(|phrase| phrase.es != "echar de menos"));
    assert!(adults::is_text(&content, "echar de menos"));
}
