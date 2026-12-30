//! The grammar lessons: what is written in them, and playing one.

use super::progression::Forms;
use super::*;
use crate::lessons::{self as grammar, Lesson, Question};

/// How many of the commonest words a lesson may use.
const COMMON: usize = 1_500;

/// Words that grammar can't be explained without.
const GRAMMAR_WORDS: [&str; 1] = ["verbos"];

fn everything() -> impl Iterator<Item = (&'static Lesson, &'static Question)> {
    grammar::all().iter().flat_map(|lesson| lesson.questions.iter().map(move |q| (lesson, q)))
}

/// Makes a player who has met the `n` words that are taught first.
fn meet(app: &TestApp, n: usize) {
    let words: Vec<i64> = teachable(app)[..n].iter().map(|w| w.word_id).collect();
    insert_cards(app, &words, 2, deck::now() as i64 + 86_400 * 30);
}

fn note(round: &Round) -> Option<&tilde_core::types::GrammarNote> {
    match round {
        Round::Choice { grammar, .. } | Round::Cloze { grammar, .. } => grammar.as_ref(),
        _ => None,
    }
}

/// Plays a lesson's questions, answering right or wrong as given.
fn play(app: &TestApp, start: &SessionStart, right: impl Fn(usize) -> bool) -> SessionSummary {
    for i in 0..start.rounds.len() {
        answer(app, start, i, right(i));
    }
    session_finish(app.state(), start.session_id)
}

/// What is due of what the lessons teach.
fn due_points(app: &TestApp) -> Vec<String> {
    user(app, |conn| deck::due_items(conn, grammar::POINT))
}

// --- what is written in them ---

#[test]
fn every_lesson_is_whole() {
    let mut points = HashSet::new();
    let mut numbers = HashSet::new();
    let mut ids = HashSet::new();
    for lesson in grammar::all() {
        assert!(ids.insert(&lesson.id), "{} twice", lesson.id);
        // half a screen: a phone shows about this much
        let texts = lesson.parts.iter().map(|p| p.text.es.len() + p.examples.iter().map(|e| e.es.len()).sum::<usize>());
        let length: usize = texts.sum();
        assert!((200..700).contains(&length), "{}: {length} bytes of Spanish", lesson.id);
        assert!(lesson.questions.len() >= 2 * session::LESSON_ROUNDS, "{}: {} questions", lesson.id, lesson.questions.len());
        for point in lesson.points() {
            // it is the key of its reviews
            assert!(points.insert(point), "{point} is in two lessons");
            assert!(point.chars().all(|c| c.is_ascii_lowercase() || c == '-'), "{point}");
            let n = grammar::questions_about(point).count();
            assert!(n >= 6, "{point} comes back for years, and has {n} questions");
        }
        // the emphasis is closed where it was opened
        let spoken = lesson.questions.iter().map(|q| &q.why).chain(lesson.parts.iter().flat_map(|p| p.examples.iter().chain([&p.text])));
        for text in spoken {
            for text in [&text.es, &text.en] {
                assert!(text.matches('*').count() % 2 == 0 && !text.contains("**"), "{text}");
            }
        }
    }
    for (lesson, q) in everything() {
        assert!(numbers.insert(q.number), "{}: \"{}\" is asked twice", lesson.id, q.es);
        let mut options: HashSet<&str> = q.wrong.iter().map(String::as_str).collect();
        assert!(options.insert(q.right()) && options.len() == 4, "\"{}\": {:?} and {}", q.es, q.wrong, q.right());
        // the options are alike to look at: a capital gives nothing away
        let capital = |s: &str| s.starts_with(char::is_uppercase);
        assert!(options.iter().all(|o| capital(o) == capital(q.right())), "\"{}\": {options:?}", q.es);
    }
}

#[test]
fn every_question_is_a_sentence_of_the_dictionary() {
    with_app(|app| {
        let content = app.state().content.lock().unwrap();
        let ids = content.by_tatoeba_number(everything().map(|(_, q)| q.number));
        // a word database that was built again may have dropped one, or have
        // its text anew: change the question, or ask another
        for (_, q) in everything() {
            let id = ids.get(&q.number).unwrap_or_else(|| panic!("the dictionary has no {} \"{}\"", q.number, q.es));
            let there: (String, String, String) = content
                .conn
                .query_row("SELECT es, en, author FROM sentences WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .unwrap();
            assert_eq!(there, (q.es.clone(), q.en.clone(), q.author.clone()), "sentence {}", q.number);
        }
    });
}

#[test]
fn a_wrong_answer_is_a_form_that_exists() {
    with_app(|app| {
        let content = app.state().content.lock().unwrap();
        let mut form = content.conn.prepare("SELECT 1 FROM forms WHERE form = ?1").unwrap();
        for (_, q) in everything().filter(|(_, q)| q.gap.is_some()) {
            for option in q.wrong.iter().map(String::as_str).chain([q.right()]) {
                assert!(form.exists([option.to_lowercase()]).unwrap(), "\"{}\": {option}", q.es);
            }
        }
    });
}

#[test]
fn the_spanish_of_a_lesson_is_simple() {
    with_app(|app| {
        let forms = Forms::read(app);
        let common: HashSet<i64> = teachable(app)[..COMMON].iter().map(|w| w.word_id).collect();
        let mut open: HashSet<String> = HashSet::from(["presente".into()]);
        let mut hard = Vec::new();
        for lesson in grammar::all() {
            open.extend(lesson.opens.map(|tense| tense.key.into()));
            let explained = lesson.parts.iter().flat_map(|p| p.examples.iter().chain([&p.text])).chain(lesson.questions.iter().map(|q| &q.why));
            for es in explained.map(|text| &text.es).chain(lesson.questions.iter().map(|q| &q.es)) {
                // what is quoted from English is no Spanish
                let spanish = es.replace("«to be»", "").replace("«How are you?»", "");
                let unknown = forms.unknown_in(&spanish, &common, &open).into_iter().filter(|word| !GRAMMAR_WORDS.contains(&word.as_str()));
                hard.extend(unknown.map(|word| (word, es)));
            }
        }
        assert!(hard.is_empty(), "{hard:#?}");
    });
}

#[test]
fn a_lesson_file_says_where_it_is_wrong() {
    let whole = "# Uno\n= One\n\nHola.\n= Hello.\n\n## a\n? Yo [soy] yo.\n= I am me.\nx es / está / son\n@ 7 ana\n! Sí.\n= Yes.\n";
    let lesson = grammar::parse("uno", whole).unwrap();
    let q = &lesson.questions[0];
    assert_eq!((q.es.as_str(), q.right(), q.number, q.author.as_str()), ("Yo soy yo.", "soy", 7, "ana"));
    for (from, to, error) in [
        ("# Uno\n= One\n", "", "it has no title"),
        ("= Hello.\n", "", "line 4: the English (\"= \") is missing below it"),
        ("## a\n", "", "line 7: a question about nothing"),
        ("[soy]", "[soy", "line 8: a gap is [one word]"),
        ("[soy]", "[]", "line 8: a gap is [one word]"),
        ("x es / está / son\n", "", "line 8: the wrong answers (\"x \") is missing below it"),
        ("@ 7 ana", "@ siete ana", "line 8: \"siete\" is no number"),
        ("! Sí.\n= Yes.\n", "! Sí.\n", "line 8: why, in English, (\"= \") is missing below it"),
        ("Hola.\n= Hello.\n", "opens: plusvalía\n", "line 4: there is no tense \"plusvalía\""),
        ("! Sí.\n= Yes.\n", "! Sí.\n= Yes.\nY más.\n", "line 14: what is \"Y más.\"?"),
    ] {
        assert!(whole.contains(from), "{from}");
        assert_eq!(grammar::parse("uno", &whole.replacen(from, to, 1)).unwrap_err(), error);
    }
}

// --- playing one ---

#[test]
fn a_lesson_is_read_and_then_practised() {
    with_app(|app| {
        meet(app, 300);
        let text = lesson_get(app.state(), "ser-estar".into()).unwrap();
        assert_eq!((text.title.es.as_str(), text.questions), ("Ser o estar: qué es y cómo está", 10));
        assert!(text.parts.iter().any(|p| !p.examples.is_empty()) && !text.authors.is_empty());

        let start = lesson_start(app.state(), "ser-estar".into()).unwrap();
        assert_eq!(start.rounds.len(), 10);
        let mut asked: HashMap<String, usize> = HashMap::new();
        let mut sentences = HashSet::new();
        for (i, round) in start.rounds.iter().enumerate() {
            assert_eq!(match_round_id(round), i as i64);
            let note = note(round).expect("every question has its why");
            assert!(!note.why.es.is_empty() && !note.why.en.is_empty());
            *asked.entry(note.point.clone()).or_default() += 1;
            // the answer it says is right is the one of the file
            let (shown, options, answer_index) = match round {
                Round::Cloze { sentence_es, options, answer_index, .. } => {
                    (sentence_es.replace("___", &options[*answer_index as usize]), options, answer_index)
                }
                Round::Choice { prompt, options, answer_index, .. } => (prompt.clone(), options, answer_index),
                _ => panic!("{round:?}"),
            };
            let (_, question) = everything().find(|(_, q)| q.es == shown).unwrap();
            assert_eq!((options.len(), options[*answer_index as usize].as_str()), (4, question.right()));
            assert!(sentences.insert(shown));
        }
        // about each point in turn
        assert!(asked.len() == 4 && asked.values().all(|n| (2..=3).contains(n)), "{asked:?}");

        let summary = play(app, &start, |i| i > 1);
        let done = summary.lesson.unwrap();
        assert_eq!((done.id.as_str(), done.opened), ("ser-estar", None));
        assert_eq!((summary.rounds, summary.correct), (10, 8));
        let score: f64 = user(app, |conn| conn.query_row("SELECT score FROM finished WHERE kind = 'lesson'", [], |r| r.get(0))).unwrap();
        assert_eq!(score, 0.8);
        // it was about grammar: each point has its card, and no word changed
        assert_eq!((count(app, "items"), count(app, "reviews"), count(app, "cards")), (4, 0, 300));
        assert!(lessons_list(app.state())[0].finished);

        assert!(lesson_get(app.state(), "por-para".into()).unwrap_err().contains("por-para"));
        assert!(lesson_start(app.state(), "por-para".into()).is_err());
    });
}

#[test]
fn a_lesson_left_half_way_is_not_finished() {
    with_app(|app| {
        let start = lesson_start(app.state(), "ser-estar".into()).unwrap();
        for i in 0..9 {
            answer(app, &start, i, true);
        }
        assert!(session_finish(app.state(), start.session_id).lesson.is_none());
        assert!(!lessons_list(app.state())[0].finished);
        // what was answered counts all the same
        assert_eq!(count(app, "items"), 4);

        // however badly it goes, one played to the end is
        let start = lesson_start(app.state(), "ser-estar".into()).unwrap();
        assert!(play(app, &start, |_| false).lesson.is_some());
        assert!(lessons_list(app.state())[0].finished);
        // and an ordinary session finishes none
        let start = session_start(app.state(), SessionKind::Quick);
        assert!(play(app, &start, |_| true).lesson.is_none());
    });
}

#[test]
fn a_miss_in_a_lesson_can_be_taken_back() {
    with_app(|app| {
        let start = lesson_start(app.state(), "ser-estar".into()).unwrap();
        answer(app, &start, 0, false);
        assert_eq!(count(app, "items"), 1);
        round_undo(app.state(), start.session_id, 0, Some(UndoReason::AlsoRight)).unwrap();
        assert_eq!(count(app, "items"), 0);
        let disputed = disputed_list(app.state()).remove(0);
        assert_eq!(disputed.question["grammar"]["point"], note(&start.rounds[0]).unwrap().point);
        // each one, to the last: there is nothing left to have a score of
        for i in 1..10 {
            answer(app, &start, i, false);
            round_undo(app.state(), start.session_id, i as i64, None).unwrap();
        }
        assert!(session_finish(app.state(), start.session_id).lesson.is_some());
        let score: f64 = user(app, |conn| conn.query_row("SELECT score FROM finished WHERE kind = 'lesson'", [], |r| r.get(0))).unwrap();
        assert_eq!(score, 0.0);
    });
}

#[test]
fn a_lesson_is_ready_once_its_words_are_met() {
    with_app(|app| {
        let readable = |app: &TestApp| lessons_list(app.state())[0].readable;
        assert_eq!(readable(app), 0);
        let words: Vec<i64> = teachable(app)[..160].iter().map(|w| w.word_id).collect();
        let far = deck::now() as i64 + 86_400 * 30;
        insert_cards(app, &words[..60], 2, far);
        assert!((1..10).contains(&readable(app)), "{}", readable(app));
        insert_cards(app, &words[60..], 2, far);
        assert_eq!(readable(app), 10);

        // then it asks nothing else, however often it is taken
        let forms = Forms::read(app);
        let (met, open) = (words.into_iter().collect(), HashSet::from(["presente".to_string()]));
        for _ in 0..5 {
            for round in lesson_start(app.state(), "ser-estar".into()).unwrap().rounds {
                let sentence = match &round {
                    Round::Cloze { sentence_es, options, answer_index, .. } => sentence_es.replace("___", &options[*answer_index as usize]),
                    Round::Choice { prompt, .. } => prompt.clone(),
                    _ => panic!("{round:?}"),
                };
                assert_eq!(forms.unknown_in(&sentence, &met, &open), Vec::<String>::new(), "{sentence}");
            }
        }
    });
}

#[test]
fn what_a_lesson_taught_comes_back_when_it_is_due() {
    with_app(|app| {
        meet(app, 300);
        let grammar_rounds = |start: &SessionStart| start.rounds.iter().filter_map(note).cloned().collect::<Vec<_>>();
        // nobody is asked about what they haven't been taught
        assert!(grammar_rounds(&session_start(app.state(), SessionKind::Deep)).is_empty());
        let start = lesson_start(app.state(), "ser-estar".into()).unwrap();
        play(app, &start, |_| true);
        assert!(due_points(app).is_empty() && grammar_rounds(&session_start(app.state(), SessionKind::Deep)).is_empty());

        user(app, |conn| conn.execute("UPDATE items SET due_ts = 0 WHERE key IN ('estar-cosa', 'ser-que-es')", [])).unwrap();
        let start = session_start(app.state(), SessionKind::Deep);
        let mut points: Vec<String> = grammar_rounds(&start).into_iter().map(|n| n.point).collect();
        points.sort();
        assert_eq!(points, ["estar-cosa", "ser-que-es"]);
        for (i, round) in start.rounds.iter().enumerate() {
            if note(round).is_some_and(|n| n.point == "estar-cosa") {
                answer(app, &start, i, true);
            }
        }
        assert_eq!(due_points(app), ["ser-que-es"]);
        // a short session has room for one
        user(app, |conn| conn.execute("UPDATE items SET due_ts = 0", [])).unwrap();
        assert_eq!(grammar_rounds(&session_start(app.state(), SessionKind::Quick)).len(), 1);
    });
}

#[test]
fn a_point_waits_for_a_question_the_player_can_read() {
    with_app(|app| {
        // the lesson was opened early, by someone who has met nothing
        let start = lesson_start(app.state(), "ser-estar".into()).unwrap();
        play(app, &start, |_| true);
        user(app, |conn| conn.execute("UPDATE items SET due_ts = 0", [])).unwrap();
        let start = session_start(app.state(), SessionKind::Deep);
        assert!(start.rounds.iter().all(|round| note(round).is_none()));
    });
}

#[test]
fn a_lesson_about_a_tense_opens_it() {
    with_app(|app| {
        let text = "# Ya ha pasado\n= It has happened\nopens: perfecto\n\nHola.\n= Hello.\n\n## ya\n? Lo [he] visto.\n= I have seen it.\nx has / ha / han\n@ 1 nadie\n! Yo.\n= I.\n";
        let lesson: &'static Lesson = Box::leak(Box::new(grammar::parse("perfecto", text).unwrap()));
        let practise = |right: bool| {
            let state = app.state();
            let generated = session::lesson(&state.content.lock().unwrap(), &state.user.lock().unwrap(), &state.tts, lesson);
            let start = begin(state, SessionKind::Quick, None, Some(lesson), generated);
            play(app, &start, |_| right).lesson.unwrap().opened
        };
        let open = |key: &str| tenses_list(app.state()).tenses.iter().any(|t| t.key == key && t.open);
        assert!(!open("perfecto"));
        // not for having got it right: for having read it
        assert_eq!(practise(false).as_deref(), Some("perfecto"));
        assert!(open("perfecto"));
        assert_eq!(practise(true), None);
    });
}
