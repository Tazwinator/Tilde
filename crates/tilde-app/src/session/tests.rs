use super::conjugation::accent_twins;
use super::options::*;
use super::placement::*;
use super::rounds::*;
use super::*;
use crate::content::gloss_parts;
use crate::tenses::TENSES;
use std::collections::HashMap;

mod readme;

fn content() -> ContentDb {
    ContentDb::open(std::path::Path::new(concat!(
        env!("CARGO_MANIFEST_DIR"),
        "/../../src-tauri/resources/content.db"
    )))
    .unwrap()
}

/// A directory that is removed again when the test is done with it.
struct Scratch(std::path::PathBuf);

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

/// A new, empty progress database in a directory of its own. Bind the
/// directory first, as returned, so that it outlives the connection.
fn fresh_user() -> (Scratch, Connection) {
    static NEXT: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);
    let n = NEXT.fetch_add(1, std::sync::atomic::Ordering::SeqCst);
    let dir = std::env::temp_dir().join(format!("tilde_session_test_{}_{n}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let user = crate::db::open(&dir.join("tilde_user.db")).unwrap();
    (Scratch(dir), user)
}

fn with_ctx<T>(f: impl FnOnce(&mut GenCtx) -> T) -> T {
    with_ctx_in("en", Tts::off, f)
}

/// A voice that is there but never asked to speak: generating rounds
/// only looks in the audio cache.
fn voice(dir: &std::path::Path) -> Tts {
    Tts::with_espeak(dir, "/bin/true".into())
}

fn with_ctx_speaking<T>(tts: impl FnOnce(&std::path::Path) -> Tts, f: impl FnOnce(&mut GenCtx) -> T) -> T {
    with_ctx_in("en", tts, f)
}

/// A context with definitions in `lang` ("en", or "es" for Español primero).
fn with_ctx_in<T>(lang: &str, tts: impl FnOnce(&std::path::Path) -> Tts, f: impl FnOnce(&mut GenCtx) -> T) -> T {
    with_ctx_over(&content(), lang, tts, f)
}

/// The same over a dictionary the test chose: the bundled one, or one it made.
fn with_ctx_over<T>(content: &ContentDb, lang: &str, tts: impl FnOnce(&std::path::Path) -> Tts, f: impl FnOnce(&mut GenCtx) -> T) -> T {
    let (dir, user) = fresh_user();
    let tts = tts(&dir.0);
    let index = content.reading();
    f(&mut GenCtx::new(content, &index, &user, &tts, lang))
}

fn word(content: &ContentDb, lemma: &str) -> WordCard {
    let id = content.word_ids_by_lemma(lemma)[0];
    content.word(id).unwrap()
}

/// A card for a word that was answered right three days ago, and how long it
/// is remembered: two days for a word on the second rung, from four on for one
/// on the third.
fn give_card(user: &Connection, word_id: i64, stability: f64) {
    let then = deck::now() - 3.0 * 86400.0;
    user.execute(
        "INSERT OR REPLACE INTO cards(word_id, stability, difficulty, due_ts, last_review_ts, reps, lapses, state)
         VALUES (?1, ?2, 5.0, ?3, ?4, 1, 0, 2)",
        rusqlite::params![word_id, stability, then + stability * 86400.0, then],
    )
    .unwrap();
    user.execute("INSERT INTO reviews(word_id, ts, grade) VALUES (?1, ?2, 3)", rusqlite::params![word_id, then as i64]).unwrap();
}

/// An example sentence as the dictionary hands it over: `form` is the
/// token it is linked to its word by.
fn example(es: &str, en: Option<&str>, form: &str) -> Example {
    Example { id: 0, es: es.into(), en: en.map(String::from), form: form.into(), credit: None }
}

#[test]
fn cloze_blanks_the_inflected_form_with_distractors_in_the_same_form() {
    with_ctx(|ctx| {
        let tener = word(ctx.content, "tener");
        let dog = example("Yo tengo un perro muy grande.", Some("I have a very big dog."), "tengo");
        let (round, _) = cloze_round(ctx, 0, &tener, &dog).unwrap();
        let Round::Cloze { sentence_es, options, answer_index, .. } = round else {
            panic!("not a cloze round")
        };
        assert_eq!(sentence_es, "Yo ___ un perro muy grande.");
        assert_eq!(options[answer_index as usize], "tengo");
        for o in &options {
            let same_form: bool = ctx
                .content
                .conn
                .query_row(
                    "SELECT EXISTS(SELECT 1 FROM forms WHERE form = ?1 AND tag = 'presente|yo')",
                    [o],
                    |r| r.get(0),
                )
                .unwrap();
            assert!(same_form, "{o} is not a presente/yo form: {options:?}");
        }
        // no gap without the linked token in the sentence, or for a token
        // that is no form of the word
        let nothing = |form| example("No hay nada aquí.", Some("There is nothing here."), form);
        assert!(cloze_round(ctx, 0, &tener, &nothing("tengo")).is_none());
        assert!(cloze_round(ctx, 0, &tener, &nothing("hay")).is_none());
        assert!(cloze_round(ctx, 0, &tener, &nothing("")).is_none());
    });
}

#[test]
fn cloze_blanks_the_linked_token() {
    // As older dictionaries had it: a noun's masculine listed among its
    // forms, so that "padre" is a form of "madre".
    let family = [(1, "madre", "padre", "mother"), (2, "tía", "tío", "aunt"), (3, "hermana", "hermano", "sister"), (4, "abuela", "abuelo", "grandmother")];
    let mut rows = String::new();
    for (id, lemma, masculine, gloss) in family {
        rows += &format!(
            "INSERT INTO words(id, lemma, lemma_key, pos, rank, gloss_en) VALUES ({id}, '{lemma}', '{lemma}', 'noun', {id}, '{gloss}');
             INSERT INTO forms(form, word_id, tag) VALUES ('{lemma}', {id}, ''), ('{lemma}s', {id}, 'plural'), ('{masculine}', {id}, 'masculine');"
        );
    }
    rows += "INSERT INTO sentences(id, es, en, source, reference) VALUES
               (1, 'Mi padre y mi madre.', 'My father and my mother.', 'tatoeba', '101'),
               (2, 'Los padres y las madres.', 'The fathers and the mothers.', 'tatoeba', '102');
             INSERT INTO sentence_links(sentence_id, word_id, form, quality) VALUES (1, 1, 'madre', 0), (2, 1, 'madres', 0);";
    let content = ContentDb::scratch(&rows);
    with_ctx_over(&content, "en", Tts::off, |ctx| {
        let madre = word(ctx.content, "madre");
        let gaps: Vec<(String, String)> = ctx
            .content
            .sentences_for_word(madre.word_id, 4)
            .iter()
            .map(|example| {
                let (round, _) = cloze_round(ctx, 0, &madre, example).expect("a cloze for each example");
                let Round::Cloze { sentence_es, options, answer_index, .. } = round else { panic!("not a cloze round") };
                (sentence_es, options[answer_index as usize].clone())
            })
            .collect();
        // the gap is the word on the card, not the first token listed with it
        let these = |gaps: [(&str, &str); 2]| gaps.map(|(es, answer)| (es.to_string(), answer.to_string())).to_vec();
        assert_eq!(gaps, these([("Mi padre y mi ___.", "madre"), ("Los padres y las ___.", "madres")]));
    });
}

/// (verb, tense, person, answer) of a conjugation round.
fn asked(round: &Round) -> (&str, &str, &str, &str) {
    let Round::Conjugation { verb, tense, person, answer, .. } = round else { panic!("not a conjugation round") };
    (verb, tense, person, answer)
}

#[test]
fn conjugation_rounds_ask_the_open_tenses_of_verbs_that_have_stuck() {
    let content = content();
    let index = content.reading();
    let (dir, user) = fresh_user();
    let tts = Tts::off(&dir.0);
    let practice = |n: usize| -> Vec<Round> {
        let ctx = GenCtx::new(&content, &index, &user, &tts, "en");
        conjugation::practice(&ctx, 7, n).into_iter().map(|(round, _)| round).collect()
    };
    // a verb the player has only just met, and one that is never asked about
    give_card(&user, word(&content, "hablar").word_id, 2.3);
    give_card(&user, word(&content, "haber").word_id, 30.0);
    assert!(practice(3).is_empty());

    for verb in ["decir", "tener", "saber"] {
        give_card(&user, word(&content, verb).word_id, 5.0);
    }
    let (mut verbs, mut persons) = (HashSet::new(), HashSet::new());
    for _ in 0..40 {
        // as many as there are verbs, each of them once
        let rounds = practice(5);
        assert_eq!(rounds.len(), 3);
        for (i, round) in rounds.iter().enumerate() {
            let Round::Conjugation { id, hint, answer, .. } = round else { panic!() };
            assert_eq!((*id, hint.chars().count(), hint.chars().next()), (7 + i as i64, answer.chars().count(), answer.chars().next()));
            let (verb, tense, person, answer) = asked(round);
            // only the present is open, and it starts with three persons
            assert_eq!(tense, "presente");
            let table = content.conjugations(word(&content, verb).word_id);
            assert!(table.iter().any(|r| r.tense == tense && r.person == person && r.form == answer));
            verbs.insert(verb.to_string());
            persons.insert(person.to_string());
            assert_eq!(Grades::of(round), Grades::One(deck::Subject::Item { kind: "tense", key: "presente".into() }));
        }
    }
    let these = |list: &[&str]| -> HashSet<String> { list.iter().map(|s| s.to_string()).collect() };
    assert_eq!(verbs, these(&["decir", "tener", "saber"]));
    assert_eq!(persons, these(&["yo", "tú", "él/ella/usted"]));

    // once the tense has stuck, every person is asked
    let memory = |key: &str, stability: f64, due_in_days: f64| {
        user.execute(
            "INSERT OR REPLACE INTO items(kind, key, stability, difficulty, due_ts, last_review_ts, reps, lapses, state)
             VALUES ('tense', ?1, ?2, 5.0, ?3, 0, 2, 0, 2)",
            rusqlite::params![key, stability, deck::now() + due_in_days * 86400.0],
        )
        .unwrap()
    };
    memory("presente", 5.0, 5.0);
    let persons: HashSet<String> = (0..60).flat_map(|_| practice(1)).map(|r| asked(&r).2.to_string()).collect();
    assert_eq!(persons.len(), 6);

    // a tense that was never asked comes before one that isn't due, and when
    // both are due it is one or the other
    tenses::set_open(&user, tenses::by_key("perfecto").unwrap(), None).unwrap();
    for _ in 0..20 {
        let rounds = practice(2);
        assert_eq!([asked(&rounds[0]).1, asked(&rounds[1]).1], ["pretérito perfecto", "presente"]);
    }
    memory("presente", 5.0, -1.0);
    let first: HashSet<String> = (0..60).map(|_| asked(&practice(1)[0]).1.to_string()).collect();
    assert_eq!(first.len(), 2);

    // nobody says "saber" as a command
    tenses::set_open(&user, tenses::by_key("imperativo").unwrap(), None).unwrap();
    for round in (0..60).flat_map(|_| practice(3)) {
        let (verb, tense, person, _) = asked(&round);
        assert!(tense != "imperativo" || (verb != "saber" && ["tú", "usted"].contains(&person)), "{verb} {person}");
    }
}

#[test]
fn every_tense_can_be_asked_and_checked() {
    let content = content();
    let (_dir, user) = fresh_user();
    let check = |tense: &Tense| tense_check(&content, &user, tense);
    for tense in &TENSES {
        let g = check(tense);
        assert_eq!((g.rounds.len(), &g.grades), (5, &vec![Grades::Nothing; 5]), "{}", tense.key);
        assert!(g.round_types.iter().all(|ty| *ty == "conjugation"));
        let of = |i: usize| g.rounds.iter().map(asked).map(|(verb, _, person, _)| [verb, person][i]).collect::<HashSet<_>>();
        assert_eq!((of(0).len(), of(1).len()), (5, 5), "{}: a verb or a person is asked twice", tense.key);
        for round in &g.rounds {
            let (verb, shown, person, answer) = asked(round);
            assert_eq!(tenses::by_shown(shown).map(|t| t.key), Some(tense.key));
            let table = content.conjugations(word(&content, verb).word_id);
            // each form is one of the table's, the perfecto's participle too
            let form = answer.split(' ').next_back().unwrap();
            assert!(table.iter().any(|r| r.form == form && (r.tense == shown || tense.key == "perfecto")), "{verb} {person}: {answer}");
        }
    }
    // "he dicho", "has puesto"
    for round in (0..10).flat_map(|_| check(tenses::by_key("perfecto").unwrap()).rounds) {
        let Round::Conjugation { person, answer, hint, .. } = &round else { panic!() };
        let haber = match person.as_str() {
            "yo" => "he",
            "tú" => "has",
            "él/ella/usted" => "ha",
            "nosotros" => "hemos",
            "vosotros" => "habéis",
            _ => "han",
        };
        assert!(answer.starts_with(&format!("{haber} ")), "{person}: {answer}");
        assert!(hint.starts_with("h_") && hint.split(' ').count() == 2, "{hint}");
    }
    // the player's own verbs come first
    let theirs = ["comer", "leer", "abrir", "escribir"];
    for lemma in theirs {
        deck::introduce(&user, word(&content, lemma).word_id).unwrap();
    }
    let g = check(tenses::by_key("futuro").unwrap());
    assert_eq!(g.rounds.iter().filter(|r| theirs.contains(&asked(r).0)).count(), 4);
}

#[test]
fn a_check_forgives_one_miss() {
    assert!(check_passed(5, 5) && check_passed(4, 5));
    assert!(!check_passed(3, 5));
    // answers that were taken back count neither way, but some must be left
    assert!(check_passed(4, 4) && check_passed(3, 4) && check_passed(3, 3));
    assert!(!check_passed(2, 2) && !check_passed(2, 3) && !check_passed(0, 0));
}

#[test]
fn a_form_knows_the_ones_that_only_an_accent_tells_from_it() {
    let content = content();
    let twins = |lemma: &str, form: &str| {
        let table = content.conjugations(word(&content, lemma).word_id);
        assert!(table.iter().any(|r| r.form == form), "{form} isn't a form of {lemma}");
        accent_twins(form, &table)
    };
    // "hablo" is I speak, "habló" is they spoke; "hable" and "hablé" too
    assert_eq!(twins("hablar", "habló"), ["hablo"]);
    assert_eq!(twins("hablar", "hablo"), ["habló"]);
    assert_eq!(twins("hablar", "hablé"), ["hable"]);
    // nothing else of the verb is written like these: a slip is a slip
    assert_eq!(twins("hablar", "hablábamos"), [""; 0]);
    assert_eq!(twins("comer", "comió"), [""; 0]);
}

#[test]
fn only_real_verbs_are_drilled_and_flagged_words_are_not_introduced() {
    let content = content();
    assert!(content.is_verb(word(&content, "tener").word_id));
    for noun in ["mujer", "lugar", "ayer"] {
        assert!(!content.is_verb(word(&content, noun).word_id), "{noun}");
    }
    let flagged: i64 = content
        .conn
        .query_row(
            "SELECT COUNT(*) FROM words WHERE register IS NOT NULL OR region IS NOT NULL",
            [],
            |r| r.get(0),
        )
        .unwrap();
    assert!(flagged > 0);
    let taught = content.new_candidates(12_000, &HashSet::new());
    // vulgar words, and one that Spain has another word for
    for lemma in ["mierda", "joder", "computadora", "puto", "coño", "follar", "carajo"] {
        // (by rank: a failing test is no place to print these)
        let rank = word(&content, lemma).rank;
        assert!(!taught.iter().chain(&content.verbs(2_000)).any(|w| w.lemma == lemma), "the flagged word of rank {rank} is taught");
    }
    // and two that were once taken for Latin American, and are said in Spain
    for lemma in ["herir", "arrojar"] {
        assert!(taught.iter().any(|w| w.lemma == lemma), "{lemma} is never taught");
    }
}

#[test]
fn distractors_never_mean_the_same_thing() {
    let content = content();
    let lemmas = |w: &str| -> Vec<String> {
        content.similar_words(&word(&content, w), 12).into_iter().map(|d| d.lemma).collect()
    };
    assert!(!lemmas("ser").iter().any(|l| l == "estar" || l == "haber"), "{:?}", lemmas("ser"));
    assert!(!lemmas("tu").iter().any(|l| l == "su"), "{:?}", lemmas("tu"));
    // "they, them" and "to them, for them": the "to" doesn't make it another meaning
    assert!(!lemmas("ellos").iter().any(|l| l == "les"), "{:?}", lemmas("ellos"));

    let parts = |g: &Option<String>| -> HashSet<String> {
        g.as_deref()
            .unwrap_or("")
            .split([';', ','])
            .map(|p| p.trim().to_lowercase())
            .map(|p| p.strip_prefix("to ").unwrap_or(&p).to_string())
            .filter(|p| !p.is_empty())
            .collect()
    };
    for w in content.words_by_rank(1, 300) {
        for d in content.similar_words(&w, 8).iter().chain(&content.distractor_candidates(&w, 40)) {
            assert!(parts(&w.gloss_en).is_disjoint(&parts(&d.gloss_en)), "{} / {}: {:?} vs {:?}", w.lemma, d.lemma, w.gloss_en, d.gloss_en);
        }
    }
}

#[test]
fn wrong_answers_are_words_that_could_be_taught() {
    let content = content();
    let teachable: HashSet<i64> = content.new_candidates(usize::MAX, &HashSet::new()).iter().map(|w| w.word_id).collect();
    // Words that are never taught (used only outside Spain, or vulgar),
    // each next to its nearest neighbour of the same class: where it
    // would be offered first, if it were offered at all.
    let mut left_out: Vec<WordCard> = content
        .word_ids()
        .iter()
        .filter(|id| !teachable.contains(id))
        .filter_map(|id| content.word(*id))
        .filter(|w| w.rank <= 3000)
        .collect();
    left_out.sort_by_key(|w| w.rank);
    assert!(!left_out.is_empty());
    for outsider in &left_out {
        let Some(neighbour) = content.similar_words(outsider, 1).pop() else { continue };
        let same_class = content.similar_words(&neighbour, 12_000);
        let any_class = content.distractor_candidates(&neighbour, 12_000);
        assert!(same_class.len() > 3 && any_class.len() > same_class.len(), "{}", neighbour.lemma);
        for d in same_class.iter().chain(&any_class) {
            assert!(teachable.contains(&d.word_id), "rank {} is offered as a wrong answer for {}", d.rank, neighbour.lemma);
        }
        // own class first, then the rest; nearest in frequency first in each
        let own: Vec<bool> = any_class.iter().map(|d| d.pos == neighbour.pos).collect();
        assert!(own.windows(2).all(|p| p[0] || !p[1]), "{}: a word of another class before one of its own", neighbour.lemma);
        let distance = |d: &WordCard| (d.rank - neighbour.rank).abs();
        assert!(any_class.windows(2).all(|p| (p[0].pos == neighbour.pos) != (p[1].pos == neighbour.pos) || distance(&p[0]) <= distance(&p[1])));
    }
}

fn options_of(round: &Round) -> (&[String], usize) {
    match round {
        Round::Choice { options, answer_index, .. }
        | Round::Listen { options, answer_index, .. }
        | Round::Cloze { options, answer_index, .. } => (options, *answer_index as usize),
        _ => panic!("a round without options"),
    }
}

fn assert_four_that_read_differently(options: &[String], what: &str) {
    assert_eq!(options.len(), 4, "{what}: {options:?}");
    let read: HashSet<String> = options.iter().map(|o| o.trim().to_lowercase()).collect();
    assert_eq!(read.len(), 4, "{what}: two options read the same: {options:?}");
}

/// Every teachable word, by lemma.
fn dictionary(content: &ContentDb) -> HashMap<String, WordCard> {
    content.new_candidates(usize::MAX, &HashSet::new()).into_iter().map(|w| (w.lemma.clone(), w)).collect()
}

#[test]
fn every_multiple_choice_round_has_four_distinct_options() {
    for lang in ["en", "es"] {
        with_ctx_in(lang, voice, |ctx| {
            let words = dictionary(ctx.content);
            // the commonest words: the articles, "sí", "del" and "al" are
            // among them, which have few or no words of their own class
            for w in ctx.content.words_by_rank(1, 600) {
                let what = format!("{} ({lang})", w.lemma);
                let meanings = gloss_parts(w.gloss_en.as_deref());

                let (round, _) = choice_round(ctx, 0, &w, Shown::Meaning);
                let (options, answer) = options_of(&round);
                assert_four_that_read_differently(options, &what);
                assert_eq!(options[answer], gloss_of(&w, lang), "{what}");

                let (round, _) = choice_round(ctx, 1, &w, Shown::Word);
                let (options, answer) = options_of(&round);
                assert_four_that_read_differently(options, &what);
                assert_eq!(options[answer], w.lemma, "{what}");
                // real words that mean something else, not padding
                for other in options.iter().filter(|o| **o != w.lemma) {
                    let d = words.get(other).unwrap_or_else(|| panic!("{what}: {other} is no word that is taught"));
                    assert!(gloss_parts(d.gloss_en.as_deref()).is_disjoint(&meanings), "{what}: {other} means the same");
                }

                let (round, ty) = listen_round(ctx, 2, &w).unwrap();
                assert_eq!(ty, "listen");
                let (options, answer) = options_of(&round);
                assert_four_that_read_differently(options, &what);
                assert_eq!(options[answer], w.lemma, "{what}");
            }
        });
    }
}

#[test]
fn listening_options_never_sound_alike() {
    for (a, b) in [("el", "él"), ("si", "sí"), ("vaca", "baca"), ("hola", "ola"), ("valla", "vaya"), ("hecho", "echo"), ("Tuvo", "tubo")] {
        assert_eq!(sound_key(a), sound_key(b), "{a} / {b}");
    }
    for (a, b) in [("una", "uña"), ("coche", "coce"), ("pero", "perro"), ("casa", "caza")] {
        assert_ne!(sound_key(a), sound_key(b), "{a} / {b}");
    }

    with_ctx_speaking(voice, |ctx| {
        // words that sound like another word, as the ear has it
        let mut alike: HashMap<String, Vec<WordCard>> = HashMap::new();
        for w in dictionary(ctx.content).into_values() {
            alike.entry(sound_key(&w.lemma)).or_default().push(w);
        }
        let mut with_a_twin = 0;
        for w in ctx.content.words_by_rank(1, 600) {
            let (round, _) = listen_round(ctx, 0, &w).unwrap();
            let (options, answer) = options_of(&round);
            assert_four_that_read_differently(options, &w.lemma);
            assert_eq!(options[answer], w.lemma);
            let sounds: HashSet<String> = options.iter().map(|o| sound_key(o)).collect();
            assert_eq!(sounds.len(), 4, "{}: two options sound the same: {options:?}", w.lemma);

            // sidecar says the word and shows meanings: the meaning of a
            // word that sounds the same is as right as the answer
            let (meanings, _) = options_for(ctx.content, &w, Shown::HeardMeaning, "en");
            assert_four_that_read_differently(&meanings, &w.lemma);
            for twin in alike[&sound_key(&w.lemma)].iter().filter(|t| t.gloss_en != w.gloss_en) {
                with_a_twin += 1;
                assert!(!meanings.contains(&gloss_in(twin, "en")), "{}: offers the meaning of {}", w.lemma, twin.lemma);
            }
        }
        assert!(with_a_twin > 0, "no common word sounds like another: nothing was tested");

        // even a twin that is the first word to come to mind
        for (heard, twin) in [("sí", "si"), ("el", "él"), ("quien", "quién")] {
            let w = word(ctx.content, heard);
            let mut candidates = vec![word(ctx.content, twin)];
            candidates.extend(ctx.content.distractor_candidates(&w, 40));
            let (options, answer) = options_from(&w, candidates, Shown::Heard, "en");
            assert_eq!((options.len(), options[answer as usize].as_str()), (4, heard));
            assert!(!options.iter().any(|o| o == twin), "{heard}: {options:?}");
        }
    });
}

#[test]
fn spanish_first_meaning_rounds_use_one_language() {
    let content = content();
    let glosses = |column: &str| -> HashSet<String> {
        let mut stmt = content.conn.prepare(&format!("SELECT {column} FROM words WHERE {column} IS NOT NULL")).unwrap();
        let rows = stmt.query_map([], |r| r.get(0)).unwrap();
        rows.map(|r| r.unwrap()).collect()
    };
    let (spanish, english) = (glosses("gloss_es"), glosses("gloss_en"));
    let mut common = content.words_by_rank(1, 600);
    // Nearly all of those have a Spanish definition; the commonest words
    // that have none are further down, so both kinds are looked at.
    let seen: HashSet<i64> = common.iter().map(|w| w.word_id).collect();
    let undefined = content.new_candidates(usize::MAX, &seen).into_iter().filter(|w| w.gloss_es.is_none());
    common.extend(undefined.take(40));
    let defined = common.iter().filter(|w| w.gloss_es.is_some()).count();
    assert!(defined >= 300, "only {defined} of the words looked at have a Spanish definition");
    assert!(common.len() - defined >= 40, "only {} of the words looked at have no Spanish definition", common.len() - defined);

    with_ctx_in("es", voice, |ctx| {
        let words = dictionary(ctx.content);
        for w in &common {
            let definition = gloss_parts(w.gloss_es.as_deref());
            let (round, _) = choice_round(ctx, 0, w, Shown::Meaning);
            let shown = [
                options_of(&round).0.to_vec(),
                // as sidecar builds them
                options_for(ctx.content, w, Shown::Meaning, "es").0,
                options_for(ctx.content, w, Shown::HeardMeaning, "es").0,
            ];
            for options in &shown {
                assert_eq!(options.len(), 4, "{}", w.lemma);
                for o in options {
                    if let Some(own) = &w.gloss_es {
                        assert!(spanish.contains(o), "{}: \"{o}\" among Spanish definitions", w.lemma);
                        assert!(o == own || gloss_parts(Some(o)).is_disjoint(&definition), "{}: \"{o}\" defines it too", w.lemma);
                    } else {
                        assert!(english.contains(o), "{}: \"{o}\" among English meanings", w.lemma);
                    }
                }
            }

            // from a Spanish definition to the word: only one word it defines
            let (round, _) = choice_round(ctx, 1, w, Shown::Word);
            let Round::Choice { prompt, options, .. } = &round else { panic!() };
            assert_eq!(*prompt, gloss_of(w, "es"));
            if w.gloss_es.is_some() {
                for other in options.iter().filter(|o| **o != w.lemma) {
                    assert!(gloss_parts(words[other].gloss_es.as_deref()).is_disjoint(&definition), "{}: \"{prompt}\" defines {other} too", w.lemma);
                }
            }
        }

    });
}

/// A word nobody has to look up in the dictionary to test a rule with.
fn made_up(id: i64, lemma: &str, gloss_en: &str, gloss_es: Option<&str>) -> WordCard {
    WordCard {
        word_id: id,
        lemma: lemma.into(),
        pos: Some("noun".into()),
        rank: id,
        gloss_en: Some(gloss_en.into()),
        gloss_es: gloss_es.map(String::from),
        article: None,
        gender: None,
        ipa: None,
    }
}

#[test]
fn an_option_that_would_be_right_too_is_left_out() {
    let vaca = made_up(1, "vaca", "cow", Some("Hembra del toro"));
    let candidates = vec![
        // sounds like the word asked about
        made_up(2, "baca", "roof rack", Some("Soporte que se coloca en el techo")),
        // is defined partly as it is
        made_up(3, "res", "head of cattle", Some("Animal vacuno, hembra del toro")),
        // reads like it, and its meaning like the one before last
        made_up(4, "Vaca", " Roof rack ", None),
        made_up(5, "toro", "bull", Some("Macho de la vaca")),
        made_up(6, "valla", "fence", Some("Cerca")),
        // sounds like the one before
        made_up(7, "vaya", "wow", None),
        made_up(8, "cerdo", "pig", Some("Mamífero doméstico")),
        made_up(9, "pato", "duck", Some("Ave acuática")),
    ];
    // (the right option, the wrong ones in alphabetical order)
    let offered = |w: &WordCard, from: &[WordCard], shown: Shown, lang: &str| {
        let (options, answer) = options_from(w, from.to_vec(), shown, lang);
        let right = options[answer as usize].clone();
        let mut wrong: Vec<String> = options.into_iter().filter(|o| *o != right).collect();
        wrong.sort();
        (right, wrong)
    };
    let all = |shown: Shown, lang: &str| offered(&vaca, &candidates, shown, lang);
    let these = |right: &str, wrong: [&str; 3]| (right.to_string(), wrong.map(String::from).to_vec());

    // the first three, but no two that read the same on the buttons
    assert_eq!(all(Shown::Meaning, "en"), these("cow", ["bull", "head of cattle", "roof rack"]));
    assert_eq!(all(Shown::Word, "en"), these("vaca", ["baca", "res", "toro"]));
    // only heard: nothing that sounds like the word, whatever is shown...
    assert_eq!(all(Shown::Heard, "en"), these("vaca", ["res", "toro", "valla"]));
    assert_eq!(all(Shown::Heard, "es"), these("vaca", ["res", "toro", "valla"]));
    assert_eq!(all(Shown::HeardMeaning, "en"), these("cow", ["bull", "fence", "head of cattle"]));
    // ...and no two words that sound like each other
    assert_eq!(offered(&vaca, &candidates[4..], Shown::Heard, "en"), these("vaca", ["cerdo", "pato", "valla"]));
    // Spanish definitions: only from words that have one, and none that
    // also defines the word asked about
    assert_eq!(
        all(Shown::Meaning, "es"),
        these("Hembra del toro", ["Cerca", "Macho de la vaca", "Soporte que se coloca en el techo"])
    );
    assert_eq!(all(Shown::HeardMeaning, "es"), these("Hembra del toro", ["Cerca", "Macho de la vaca", "Mamífero doméstico"]));
    // words to pick for a Spanish definition: any that it doesn't define
    assert_eq!(all(Shown::Word, "es"), these("vaca", ["baca", "toro", "valla"]));

    // a word with no Spanish definition is asked about in English throughout
    let vaya = &candidates[5];
    assert_eq!(offered(vaya, &candidates[..5], Shown::Meaning, "es"), these("wow", ["bull", "head of cattle", "roof rack"]));

    // with too few words to offer, the round has what there is
    let (options, answer) = options_from(&vaca, candidates[..2].to_vec(), Shown::Meaning, "en");
    assert_eq!((options.len(), options[answer as usize].as_str()), (3, "cow"));
    assert_eq!(options_from(&vaca, vec![], Shown::Heard, "en"), (vec!["vaca".to_string()], 0));
}

#[test]
fn no_two_wrong_answers_say_the_same() {
    let la = made_up(1, "la", "the; her, it", None);
    let candidates = vec![
        made_up(2, "una", "a, an; one", None),
        // each says what an option before it says: "a", "one", "her"
        made_up(3, "un", "a, an", None),
        made_up(4, "uno", "one", None),
        made_up(5, "le", "to him, to her", None),
        made_up(6, "unos", "some; a few", None),
        made_up(7, "mi", "my", None),
    ];
    let offered = |shown: Shown| {
        let (options, answer) = options_from(&la, candidates.clone(), shown, "en");
        let right = options[answer as usize].clone();
        let mut wrong: Vec<String> = options.into_iter().filter(|o| *o != right).collect();
        wrong.sort();
        (right, wrong)
    };
    let these = |right: &str, wrong: [&str; 3]| (right.to_string(), wrong.map(String::from).to_vec());
    assert_eq!(offered(Shown::Meaning), these("the; her, it", ["a, an; one", "my", "some; a few"]));
    // words on the buttons are different words, whatever they mean
    assert_eq!(offered(Shown::Word), these("la", ["un", "una", "uno"]));
}

/// Two common words whose English glosses have nothing in common, but
/// whose Spanish definitions share a part.
fn defined_alike(content: &ContentDb) -> (WordCard, WordCard) {
    let common = content.words_by_rank(1, 1500);
    let en = |w: &WordCard| gloss_parts(w.gloss_en.as_deref());
    let es = |w: &WordCard| gloss_parts(w.gloss_es.as_deref());
    for (i, b) in common.iter().enumerate() {
        if let Some(a) = common[..i].iter().find(|a| en(a).is_disjoint(&en(b)) && !es(a).is_disjoint(&es(b))) {
            return (a.clone(), b.clone());
        }
    }
    panic!("no two common words share a Spanish definition only");
}

#[test]
fn match_chunks_never_hold_two_words_that_mean_the_same() {
    let content = content();
    let mut pool: Vec<WordCard> =
        ["ahí", "allí", "aquí", "acá", "eso", "ese", "esto", "este", "casa", "perro", "comer", "grande", "ayer", "libro"]
            .iter()
            .map(|lemma| word(&content, lemma))
            .collect();
    let (one, other) = defined_alike(&content);
    pool.extend([one, other]);
    // the commonest word that has no Spanish definition
    pool.extend(content.new_candidates(usize::MAX, &HashSet::new()).into_iter().find(|w| w.gloss_es.is_none()));
    let en = |w: &WordCard| gloss_parts(w.gloss_en.as_deref());
    let es = |w: &WordCard| gloss_parts(w.gloss_es.as_deref());
    // What the pool is made of: words that share an English meaning, two
    // that share only their Spanish definition, and one that has none.
    let pairs = || pool.iter().enumerate().flat_map(|(i, a)| pool[i + 1..].iter().map(move |b| (a, b)));
    assert!(pairs().filter(|(a, b)| !en(a).is_disjoint(&en(b))).count() >= 4, "the pool's words no longer mean the same");
    assert!(pool.iter().any(|w| w.gloss_es.is_none()), "every word of the pool has a Spanish definition now");

    for lang in ["en", "es"] {
        for _ in 0..200 {
            let chunks = match_chunks(&pool, lang, 2);
            assert!(!chunks.is_empty() && chunks.len() <= 2, "{lang}: {} chunks", chunks.len());
            let mut dealt = HashSet::new();
            for chunk in &chunks {
                assert_eq!(chunk.len(), 4);
                for (i, a) in chunk.iter().enumerate() {
                    assert!(dealt.insert(a.word_id), "{} is in two rounds", a.lemma);
                    assert!(lang == "en" || a.gloss_es.is_some(), "{} has no Spanish definition to show", a.lemma);
                    for b in &chunk[i + 1..] {
                        assert_ne!(a.lemma, b.lemma);
                        assert!(en(a).is_disjoint(&en(b)), "{lang}: {} and {} mean the same", a.lemma, b.lemma);
                        assert!(lang == "en" || es(a).is_disjoint(&es(b)), "{} and {} are defined the same", a.lemma, b.lemma);
                    }
                }
            }
        }
    }

    // too few words that can share a round make none, not a bad one
    let alike: Vec<WordCard> = pool[..6].to_vec();
    assert!(match_chunks(&alike, "en", 2).is_empty());
    assert!(match_chunks(&pool, "en", 0).is_empty());
    assert!(match_chunks(&[], "en", 2).is_empty());
    // and a word given twice is still one word
    let twice: Vec<WordCard> = pool[8..12].iter().chain(&pool[8..12]).cloned().collect();
    assert_eq!(match_chunks(&twice, "en", 2).len(), 1);
}

#[test]
fn build_tiles_are_never_dealt_solved() {
    // as `norm` in grading.ts: what the round is graded on
    assert_eq!(graded_as("  ¡Hola — ¿Qué   tal, tío?"), "hola qué tal tío");
    assert_eq!(graded_as("ese pa\u{ad}quete pesado\u{200b}."), "ese paquete pesado");

    // duplicate words and a tile that is only punctuation: orders other
    // than the original that are graded as right
    for sentence in ["Tengo un perro.", "Hola — ¿qué tal?", "No, no lo sé.", "Te quiero.", "Sí, claro, sí."] {
        let mut words: Vec<&str> = sentence.split_whitespace().collect();
        words.sort();
        for _ in 0..300 {
            let tiles = build_tiles(sentence).unwrap();
            assert_ne!(graded_as(&tiles.join(" ")), graded_as(sentence), "{sentence}: dealt as {tiles:?}");
            let mut dealt: Vec<&str> = tiles.iter().map(String::as_str).collect();
            dealt.sort();
            assert_eq!(dealt, words);
        }
    }
    // no order of these is wrong
    for sentence in ["Sí, sí.", "¡Hola!", "No... no, ¡no!", ""] {
        assert!(build_tiles(sentence).is_none(), "{sentence}");
    }
}

/// The options of a cloze round for `w` in a sentence that has it as
/// `form`, and the right one.
fn cloze_options(ctx: &mut GenCtx, w: &WordCard, es: &str, en: &str, form: &str) -> Option<(Vec<String>, String)> {
    cloze_round(ctx, 0, w, &example(es, Some(en), form)).map(|(round, _)| {
        let (options, answer) = options_of(&round);
        (options.to_vec(), options[answer].clone())
    })
}

#[test]
fn cloze_needs_a_translation_and_skips_distractors_it_names() {
    with_ctx(|ctx| {
        let tener = word(ctx.content, "tener");
        let es = "Yo tengo un perro muy grande.";
        assert!(cloze_round(ctx, 0, &tener, &example(es, None, "tengo")).is_none());
        assert!(cloze_round(ctx, 0, &tener, &example(es, Some("  "), "tengo")).is_none());
        let Some((Round::Cloze { sentence_en, .. }, _)) = cloze_round(ctx, 0, &tener, &example(es, Some("I have a very big dog."), "tengo")) else {
            panic!("no cloze with a translation")
        };
        assert_eq!(sentence_en, "I have a very big dog.");

        // "inmediatamente" would fit as well, and the translation says so
        let rapidamente = word(ctx.content, "rápidamente");
        let es = "Vino rápidamente a casa.";
        let (unnamed, answer) = cloze_options(ctx, &rapidamente, es, "He came home at speed.", "rápidamente").unwrap();
        assert_eq!(answer, "rápidamente");
        assert!(unnamed.iter().any(|o| o == "inmediatamente"), "inmediatamente is no distractor of rápidamente any more: pick another pair");
        let named = cloze_options(ctx, &rapidamente, es, "He came home immediately.", "rápidamente");
        assert!(!named.unwrap().0.iter().any(|o| o == "inmediatamente"));

        // the same for whichever words are offered: name one, and it goes
        for lemma in ["totalmente", "casa", "grande", "comer"] {
            let w = word(ctx.content, lemma);
            let es = format!("Dicen que {lemma} es la palabra.");
            let (options, _) = cloze_options(ctx, &w, &es, "Zzz.", lemma).unwrap();
            for d in options.iter().filter(|o| **o != lemma) {
                let meaning = gloss_parts(word(ctx.content, d).gloss_en.as_deref())
                    .into_iter()
                    .next()
                    .unwrap();
                // as a whole word or phrase, whatever is around it...
                let en = format!("They say \"{}\"; is that the word?", meaning.to_uppercase());
                let left = cloze_options(ctx, &w, &es, &en, lemma).map(|(options, _)| options).unwrap_or_default();
                assert!(!left.contains(d), "{lemma}: {d} is offered though the translation says \"{meaning}\"");
                // ...but not as a piece of another word
                let en = format!("They say x{meaning}x.");
                assert!(cloze_options(ctx, &w, &es, &en, lemma).unwrap().0.contains(d), "{lemma}: {d}");
            }
        }

        // a translation that settles it already costs no options
        let me = word(ctx.content, "me");
        let (options, answer) = cloze_options(ctx, &me, "No me sorprende.", "It doesn't surprise me.", "me").unwrap();
        assert_eq!(answer, "me");
        assert!(options.len() >= 3);
    });
}

#[test]
fn cloze_never_blanks_an_untagged_inflected_form() {
    with_ctx(|ctx| {
        let dar = word(ctx.content, "dar");
        assert!(cloze_options(ctx, &dar, "Dame tu dinero.", "Give me your money.", "dame").is_none());
        // the word itself is still a gap, with other words as they are
        let (options, answer) = cloze_options(ctx, &dar, "Te quiero dar un regalo.", "I want to give you a present.", "dar").unwrap();
        assert_eq!(answer, "dar");
        for o in &options {
            assert!(!ctx.content.word_ids_by_lemma(o).is_empty(), "{o} is not a dictionary form: {options:?}");
        }

        // any spelling listed with a common word without saying which of
        // its forms it is
        let listed: Vec<(String, String)> = {
            let mut stmt = ctx
                .content
                .conn
                .prepare(
                    "SELECT f.form, w.lemma FROM forms f JOIN words w ON w.id = f.word_id
                     WHERE f.form != w.lemma AND w.rank <= 300 AND w.register IS NULL
                     GROUP BY f.form, f.word_id HAVING MAX(f.tag != '') = 0
                     ORDER BY w.rank, f.form",
                )
                .unwrap();
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            rows.map(|r| r.unwrap()).collect()
        };
        assert!(listed.len() > 100, "{} such forms", listed.len());
        for (form, lemma) in &listed {
            let w = word(ctx.content, lemma);
            let es = format!("{form} zzz zzz zzz.");
            assert!(cloze_options(ctx, &w, &es, "Zzz zzz zzz.", form).is_none(), "\"{form}\" was blanked for {lemma}");
        }
    });
}

#[test]
fn placement_asks_fair_questions_and_not_always_the_same() {
    let content = content();
    let mut asked = HashSet::new();
    for _ in 0..5 {
        let quiz = placement_quiz(&content);
        let items = &quiz.items;
        assert_eq!((items.len(), quiz.stop_after_misses), (18, 3));
        for item in items {
            assert_four_that_read_differently(&item.options, &item.lemma);
            let w = content.word(item.word_id).unwrap();
            assert_eq!(item.options.get(item.answer_index as usize), w.gloss_en.as_ref(), "{}", item.lemma);
            assert!(!looks_english(&w), "{}", item.lemma);
        }
        // from the commonest on, and past where the quiz stops counting
        let ranks: Vec<i64> = items.iter().map(|item| content.word(item.word_id).unwrap().rank).collect();
        assert!(ranks.is_sorted() && ranks[0] < 70 && ranks[17] > PLACEMENT_MAX_CUT, "{ranks:?}");
        asked.extend(items.iter().map(|item| item.word_id));
    }
    // LEARN-01: it used to be the same ten words for everybody, every time
    assert!(asked.len() > 45, "{} different words in five quizzes", asked.len());
}

#[test]
fn a_word_that_reads_as_english_is_no_question() {
    let content = content();
    // LEARN-01: five of the first quiz's ten questions, and some more
    for lemma in ["natural", "ofender", "ninja", "temporalmente", "holográfico", "teléfono", "foto", "nación", "programa", "doctor", "atacar", "clase", "máquina"] {
        assert!(looks_english(&word(&content, lemma)), "{lemma}");
    }
    for lemma in ["mesa", "silla", "querer", "perro", "bueno", "hacer", "ventana", "cuchara", "lluvia", "mariposa", "desarrollar"] {
        assert!(!looks_english(&word(&content, lemma)), "{lemma}");
    }
}

#[test]
fn generated_sessions_keep_what_each_round_promises() {
    let content = content();
    let (dir, user) = fresh_user();
    let tts = voice(&dir.0);
    // a deck with words that are easily taken for one another, which are due,
    // and with some that have stuck
    for lemma in ["ahí", "allí", "aquí", "acá", "eso", "ese", "esto", "este", "empezar", "comenzar", "sí", "si", "el", "él", "la", "los", "del", "al"] {
        give_card(&user, word(&content, lemma).word_id, 2.3);
    }
    for w in content.new_candidates(60, &deck::card_ids(&user)) {
        give_card(&user, w.word_id, 5.0);
    }
    // twice right, which is what a question on the gender takes
    user.execute("INSERT INTO reviews(word_id, ts, grade) SELECT word_id, ts, grade FROM reviews", []).unwrap();
    let parts = |word_id: i64, lang: &str| {
        let w = content.word(word_id).unwrap();
        gloss_parts(if lang == "es" { w.gloss_es.as_deref() } else { w.gloss_en.as_deref() })
    };
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for lang in ["en", "es"] {
        for kind in [SessionKind::Standard, SessionKind::Deep, SessionKind::Deep, SessionKind::Sidecar, SessionKind::ArticlesPhrases] {
            let g = generate(kind, false, &content, &user, &tts, lang);
            for (round, ty) in g.rounds.iter().zip(&g.round_types) {
                *seen.entry(ty).or_default() += 1;
                match round {
                    Round::Choice { options, .. } | Round::Listen { options, .. } => {
                        assert_four_that_read_differently(options, ty);
                    }
                    Round::Cloze { options, sentence_en, .. } => {
                        assert!(options.len() >= 3 && !sentence_en.trim().is_empty());
                    }
                    Round::Article { article, gender, gloss, .. } => {
                        assert!(["el", "la"].contains(&article.as_str()) && ["m", "f"].contains(&gender.as_str()) && !gloss.is_empty());
                    }
                    Round::NewPhrase { phrase, example_es, .. } => {
                        assert!(example_es.is_some(), "{}", phrase.es);
                    }
                    Round::Build { tiles, answer, .. } => {
                        assert_ne!(graded_as(&tiles.join(" ")), graded_as(answer), "dealt solved: {tiles:?}");
                    }
                    Round::Write { word_id, meaning, sentence_es, sentence_en, .. } => {
                        assert!(!meaning.is_empty() && sentence_es.is_some() == sentence_en.is_some());
                        let w = content.word(*word_id).unwrap();
                        let spanish = lang == "es" && w.gloss_es.is_some();
                        assert_eq!(Some(meaning), if spanish { w.gloss_es.as_ref() } else { w.gloss_en.as_ref() });
                    }
                    Round::Match { pairs, .. } => {
                        assert_eq!(pairs.len(), 4);
                        for (i, a) in pairs.iter().enumerate() {
                            let w = content.word(a.word_id).unwrap();
                            assert_eq!(Some(&a.en), if lang == "es" { w.gloss_es.as_ref() } else { w.gloss_en.as_ref() }, "{}", a.es);
                            for b in &pairs[i + 1..] {
                                assert!(parts(a.word_id, "en").is_disjoint(&parts(b.word_id, "en")), "{lang}: {} / {}", a.es, b.es);
                                assert!(lang == "en" || parts(a.word_id, "es").is_disjoint(&parts(b.word_id, "es")), "{} / {}", a.es, b.es);
                            }
                        }
                    }
                    _ => {}
                }
            }
        }
    }
    for ty in ["new_word", "choice", "listen", "listen_type", "cloze", "build", "write", "conjugation", "match", "review_card", "article", "new_phrase", "phrase"] {
        assert!(seen.get(ty).copied().unwrap_or(0) > 0, "no {ty} round in ten sessions: {seen:?}");
    }
}

#[test]
fn a_session_tops_up_its_new_words_while_the_deck_cannot_fill_its_games() {
    let planned = |learning| {
        let load = Load { learning, ..Load::default() };
        assert_eq!(planned_new_words(SessionKind::ArticlesPhrases, &load), 0);
        [SessionKind::Quick, SessionKind::Standard, SessionKind::Deep, SessionKind::ReviewOnly, SessionKind::Sidecar]
            .map(|kind| planned_new_words(kind, &load))
    };
    // twice the usual number at most, however empty the deck
    assert_eq!(planned(0), [4, 6, 12, 0, 0]);
    // then one fewer for each word the deck can lend to the games
    assert_eq!(planned(1), [4, 6, 12, 0, 0]);
    assert_eq!(planned(2), [3, 6, 12, 0, 0]);
    assert_eq!(planned(4), [2, 4, 11, 0, 0]);
    assert_eq!(planned(9), [2, 3, 6, 0, 0]);
    assert_eq!(planned(5_000), [2, 3, 6, 0, 0]);
}

#[test]
fn new_words_slow_down_while_reviews_wait() {
    let planned = |kind, due, met_today| planned_new_words(kind, &Load { learning: 500, due, met_today, ..Load::default() });
    // a normal session has 18 rounds, so these are one, two, three and five of them
    assert_eq!([0, 35, 36, 53, 54, 89, 90, 2_000].map(|due| planned(SessionKind::Standard, due, 0)), [3, 3, 2, 2, 1, 1, 0, 0]);
    assert_eq!([0, 19, 20, 30, 49, 50].map(|due| planned(SessionKind::Quick, due, 0)), [2, 2, 2, 1, 1, 0]);
    assert_eq!([0, 67, 68, 102, 170].map(|due| planned(SessionKind::Deep, due, 0)), [6, 6, 4, 2, 0]);
    // the words met today will be back tomorrow or the day after
    assert_eq!([0, 6, 24, 60].map(|met| planned(SessionKind::Standard, 30, met)), [3, 2, 1, 0]);
    // What the player typed in is never held up: one comes, however much
    // waits. But no more than one, or it would pile up all the same.
    for (due, words) in [(0, 3), (60, 1), (2_000, 1)] {
        assert_eq!(planned_new_words(SessionKind::Standard, &Load { learning: 500, due, own_waiting: 8, ..Load::default() }), words);
    }
    assert_eq!(planned_new_words(SessionKind::ReviewOnly, &Load { learning: 500, due: 2_000, own_waiting: 8, ..Load::default() }), 0);
}

#[test]
fn words_taken_as_known_are_checked_bit_by_bit() {
    let days = |n| check_days(n).collect::<Vec<i64>>();
    assert_eq!(days(0), [0; 0]);
    assert_eq!(days(3), [7, 67, 127]);
    for n in [1, 50, 400, 1_794, 5_000] {
        let days = days(n);
        assert!(days.len() == n && days.is_sorted() && days[0] == 7);
        let most = days.chunk_by(|a, b| a == b).map(<[i64]>::len).max();
        assert!(most <= Some(3), "{n} words, and {most:?} of them on one day");
        // five years at the very most, for those that nearly anybody knows
        assert!(days[n - 1] < 5 * 365, "{n} words, the last one in {} days", days[n - 1]);
    }
}

#[test]
fn each_miss_in_the_placement_takes_a_right_answer_away() {
    let ranks = [40, 120, 350, 800, 1600, 2800, 4500, 6500];
    // "+" for a right answer and "-" for a miss, easiest question first
    let cut = |answers: &str| {
        let ranked: Vec<(i64, bool)> = ranks.into_iter().zip(answers.chars().map(|answer| answer == '+')).collect();
        placement_cut(&ranked)
    };
    // no evidence: nothing, or no more right than guesses may be
    for none in ["", "---", "+---", "++---", "+++---", "-+-+-", "-+--", "-", "-+", "--++"] {
        assert_eq!(cut(none), 1, "{none:?}");
    }
    // The cut is just past the hardest right answer that is left when each
    // miss has taken one away: that word is known too.
    assert_eq!(cut("++++---"), 41);
    assert_eq!(cut("+++++---"), 121);
    assert_eq!(cut("+++-+--"), 41);
    assert_eq!(cut("-++++--"), 121);
    // the end of the quiz, with fewer misses
    assert_eq!(cut("++++-+--"), 121);
    assert_eq!(cut("+++++++-"), 2801);
    assert_eq!(cut("++++-++-"), 801);
    // what comes after the last miss that counts isn't looked at
    assert_eq!(cut("++++---+"), 41);
    // and however well it goes, the hard questions vouch for no more than this
    assert_eq!(cut("++++++++"), PLACEMENT_MAX_CUT);
}

fn dictations(g: &Generated) -> Vec<(i64, &str)> {
    g.rounds
        .iter()
        .filter_map(|r| match r {
            Round::ListenType { word_id, sentence_es, answer, .. } => {
                assert_eq!(sentence_es, answer);
                Some((*word_id, sentence_es.as_str()))
            }
            _ => None,
        })
        .collect()
}

#[test]
fn a_word_to_write_is_not_on_the_screen() {
    with_ctx(|ctx| {
        let words = ctx.content.new_candidates(400, &HashSet::new());
        for w in &words {
            ctx.reader.meet(w.word_id);
        }
        let (mut asked, mut with_a_sentence) = (0, 0);
        for w in &words {
            let Some((Round::Write { sentence_es, sentence_en, answer, hint, .. }, "write")) = write_round(ctx, 0, w) else {
                continue;
            };
            asked += 1;
            assert_eq!((&answer, hint.chars().count()), (&w.lemma, w.lemma.chars().count()));
            assert!(hint.starts_with(w.lemma.chars().next().unwrap()) != (hint == "_") && hint != answer, "{answer}: {hint}");
            let Some((es, en)) = sentence_es.zip(sentence_en) else { continue };
            with_a_sentence += 1;
            assert!(!en.trim().is_empty() && es.matches("___").count() == 1, "{es}");
            let shown = crate::reading::words_in(&es);
            assert!(!shown.iter().any(|(_, token)| token.to_lowercase() == w.lemma.to_lowercase()), "{answer}: {es}");
        }
        assert!(asked > 330 && with_a_sentence > 220, "{asked} of {} words, {with_a_sentence} in a sentence", words.len());
        // "the; them", l__: it could be either
        for (lemma, has) in [("los", true), ("las", true), ("allí", true), ("casa", false), ("amar", false), ("amor", false)] {
            let w = word(ctx.content, lemma);
            assert_eq!(ctx.content.has_a_double(&w), has, "{lemma}");
            assert_eq!(write_round(ctx, 0, &w).is_none(), has, "{lemma}");
        }
    });
}

#[test]
fn multiple_choice_fades_as_a_word_sticks() {
    let content = content();
    let (dir, user) = fresh_user();
    let speaking = voice(&dir.0);
    let deck = content.new_candidates(80, &HashSet::new());
    // how many in a hundred of the games about words that have stuck this
    // well have their answer among others, in so many deep sessions
    let picked = |stability: f64, sessions: usize| {
        for w in &deck {
            give_card(&user, w.word_id, stability);
        }
        let (mut games, mut picks) = (0, 0);
        for _ in 0..sessions {
            let g = generate(SessionKind::Deep, false, &content, &user, &speaking, "en");
            let new: HashSet<i64> = g.rounds.iter().filter_map(|r| if let Round::NewWord { word, .. } = r { Some(word.word_id) } else { None }).collect();
            for round in &g.rounds {
                match round {
                    Round::Choice { word_id, grammar: None, phrase: None, .. }
                    | Round::Cloze { word_id, grammar: None, phrase: None, .. }
                    | Round::Listen { word_id, .. } if !new.contains(word_id) => (games, picks) = (games + 1, picks + 1),
                    Round::Write { .. } | Round::Build { .. } | Round::ListenType { .. } => games += 1,
                    Round::Match { pairs, .. } => {
                        assert!(stability < 4.0 || pairs.iter().all(|p| new.contains(&p.word_id)), "a pair for a word that has stuck");
                    }
                    _ => {}
                }
            }
        }
        assert!(games > 50, "{games} games");
        100 * picks / games
    };
    assert_eq!(picked(2.3, 12), 100);
    // Which games come is luck: in 12 sessions 24 in a hundred can be 31, and
    // one run in eleven failed. In 96 it is between 22 and 27.
    let (stuck, known) = (picked(5.0, 96), picked(30.0, 96));
    assert!((25..=55).contains(&stuck), "{stuck} in a hundred for words that have stuck");
    assert!((3..=28).contains(&known), "{known} in a hundred for words that are known");
}

#[test]
fn a_word_is_heard_once_recognised_and_written_once_it_has_stuck() {
    let content = content();
    let (dir, user) = fresh_user();
    let speaking = voice(&dir.0);
    let silent = Tts::off(&dir.0);
    let count = |g: &Generated, ty: &str| g.round_types.iter().filter(|t| **t == ty).count();
    let session = |kind: SessionKind| generate(kind, false, &content, &user, &speaking, "en");
    let kinds = [SessionKind::Quick, SessionKind::Standard, SessionKind::Deep, SessionKind::Sidecar, SessionKind::ReviewOnly];

    // A first session: every word in it was first shown minutes ago, and is
    // there to be recognised.
    let first = session(SessionKind::Deep);
    assert!(first.round_types.iter().all(|ty| ["new_word", "choice", "match"].contains(ty)), "{:?}", first.round_types);
    let asked_in_english = |r: &Round| matches!(r, Round::Choice { prompt_lang, .. } if prompt_lang == "en");
    assert!(!first.rounds.iter().any(asked_in_english));

    // recognised some days ago
    let deck: Vec<WordCard> = content.new_candidates(80, &HashSet::new());
    let met = |id: i64| deck.iter().any(|w| w.word_id == id);
    for w in &deck {
        give_card(&user, w.word_id, 2.3);
    }
    let mut seen: HashMap<&str, usize> = HashMap::new();
    for g in kinds.map(session) {
        for (round, ty) in g.rounds.iter().zip(&g.round_types) {
            *seen.entry(ty).or_default() += 1;
            assert!(!["build", "write", "listen_type", "conjugation"].contains(ty), "{ty} for a word that hasn't stuck");
            if let Round::Listen { word_id, .. } | Round::Cloze { word_id, .. } = round {
                assert!(met(*word_id), "{ty} for a word first shown in this session");
            }
            if asked_in_english(round) {
                *seen.entry("recalled").or_default() += 1;
            }
        }
    }
    assert!(["listen", "cloze", "recalled"].iter().all(|ty| seen.contains_key(ty)), "{seen:?}");

    // and stuck
    for w in &deck {
        give_card(&user, w.word_id, 5.0);
    }
    // Generates a session and returns how many dictations it holds, having
    // checked each.
    let dictated = |kind: SessionKind| {
        let g = session(kind);
        let found = dictations(&g);
        for (word_id, sentence) in &found {
            assert!(met(*word_id), "{kind:?}: a dictation for a word first shown in this session");
            assert!(sentence.chars().count() <= DICTATION_MAX_CHARS, "{kind:?}: {sentence}");
        }
        assert_eq!(found.len(), count(&g, "listen_type"));
        // one or two in a mixed session, however long
        if kind != SessionKind::Sidecar {
            assert!(found.len() <= (shape(kind).3 / 6).max(1), "{kind:?}: {} dictations", found.len());
        }
        found.len()
    };
    // Which words get which game is drawn at random, so one session may
    // have none, and it takes a few to see the most there can be.
    for (kind, sessions) in [(SessionKind::Standard, 6), (SessionKind::Deep, 2), (SessionKind::Sidecar, 2)] {
        let total: usize = (0..sessions).map(|_| dictated(kind)).sum();
        assert!(total > 0, "{kind:?}: no dictation in {sessions} sessions");
    }
    assert_eq!(dictated(SessionKind::ReviewOnly), 0);

    // with no voice there is nothing to listen to, in any kind of session
    for kind in kinds {
        let voiced = session(kind);
        let g = generate(kind, false, &content, &user, &silent, "en");
        // a question on a new phrase brings a card with it, one on a noun doesn't
        let questions = |g: &Generated| g.round_types.iter().filter(|ty| is_answered(ty)).count();
        assert_eq!(questions(&g), questions(&voiced), "{kind:?}: rounds were dropped, not swapped");
        assert_eq!((count(&g, "listen"), count(&g, "listen_type")), (0, 0), "{kind:?} without a speech engine");
        assert!(!g.rounds.iter().any(|r| matches!(r, Round::Listen { .. } | Round::ListenType { .. })));
        assert!(g.to_speak.is_empty());
    }
}

/// A player who has met every word, and has every tense open.
fn knows_everything(ctx: &mut GenCtx) {
    for id in ctx.content.word_ids() {
        ctx.reader.meet(*id);
    }
    ctx.reader = Reader::new(ctx.reader.index(), ctx.reader.all_met().clone(), tenses::TenseSet::ALL);
}

#[test]
fn a_dictation_is_a_sentence_short_enough_to_write_down() {
    with_ctx_speaking(voice, |ctx| {
        knows_everything(ctx);
        // words with examples that are too long, and a few that aren't
        let short = |ctx: &GenCtx, w: &WordCard| -> HashSet<i64> {
            let readable = ctx.reader.examples(w.word_id).into_iter();
            readable.filter(|s| s.chars <= DICTATION_MAX_CHARS).map(|s| s.sentence_id).collect()
        };
        let common = ctx.content.new_candidates(3_000, &HashSet::new()).into_iter();
        let awkward: Vec<WordCard> = common
            .filter(|w| (1..6).contains(&short(ctx, w).len()) && ctx.reader.examples(w.word_id).len() > 6)
            .take(5)
            .collect();
        assert_eq!(awkward.len(), 5);

        // one session: a sentence that is an example of two of the words
        // is dictated for the first of them only
        let mut dictated = HashSet::new();
        for w in &awkward {
            // each short example once, and then no more
            let mut left: HashSet<i64> = short(ctx, w).difference(&dictated).copied().collect();
            while !left.is_empty() {
                let before = ctx.used_sentences.clone();
                let Some((Round::ListenType { word_id, sentence_es, form, answer, .. }, "listen_type")) = dictation_round(ctx, 0, w) else {
                    panic!("no dictation for a word with a short example")
                };
                let used: Vec<i64> = ctx.used_sentences.difference(&before).copied().collect();
                assert!(used.len() == 1 && left.remove(&used[0]), "an example was dictated twice, or a long one was");
                dictated.insert(used[0]);
                // the page looks for the practised word in what was typed
                assert!(sentence_es.to_lowercase().split(|c: char| !c.is_alphanumeric()).any(|token| token == form), "{form}: {sentence_es}");
                assert_eq!((word_id, &sentence_es), (w.word_id, &answer));
            }
            assert!(dictation_round(ctx, 0, w).is_none());
        }
        assert!(!dictated.is_empty());
    });
    // and never without a voice to say it
    with_ctx(|ctx| {
        knows_everything(ctx);
        let easy = word(ctx.content, "casa");
        assert!(ctx.unused_examples(easy.word_id, DICTATION_MAX_CHARS).next().is_some());
        assert!(dictation_round(ctx, 0, &easy).is_none());
    });
}

#[test]
fn sentences_grow_with_the_words_met() {
    let grown: Vec<usize> = [0, 50, 100, 250, 500, 1_000, 2_000, 5_000, 50_000].map(longest_sentence).to_vec();
    assert_eq!(grown, [4, 4, 5, 7, 8, 9, 11, 13, 13]);

    let of = |lengths: &[usize]| -> Vec<Candidate> {
        lengths.iter().enumerate().map(|(i, words)| Candidate { sentence_id: i as i64, words: *words, chars: 6 * words }).collect()
    };
    let ordered = |lengths: &[usize]| -> Vec<usize> { by_length(of(lengths), 8).iter().map(|s| s.words).collect() };
    let mut first: HashSet<i64> = HashSet::new();
    for _ in 0..100 {
        // one of those that are nearly as long as they may be, then the
        // shorter ones, longest first, then those that are too long
        let drawn = by_length(of(&[3, 8, 12, 6, 7, 5, 9, 7]), 8);
        first.insert(drawn[0].sentence_id);
        let words: Vec<usize> = drawn.iter().map(|s| s.words).collect();
        assert!(words[..4].iter().all(|w| (6..=8).contains(w)), "{words:?}");
        assert_eq!(words[4..], [5, 3, 9, 12]);
    }
    assert_eq!(first, HashSet::from([1, 3, 4, 7]), "not every one of them is drawn");
    // three to draw from, if there are three, so that a word doesn't always
    // come with the same one
    let drawn: HashSet<usize> = (0..100).map(|_| ordered(&[8, 2, 3, 4, 20])[0]).collect();
    assert_eq!(drawn, HashSet::from([8, 4, 3]));
    assert_eq!(ordered(&[10, 9, 14]), [9, 10, 14]);
    assert_eq!(ordered(&[5]), [5]);
    assert!(ordered(&[]).is_empty());
}

#[test]
fn new_words_come_with_a_sentence_and_with_things_to_talk_about() {
    let content = content();
    let index = content.reading();
    let mut reader = Reader::new(&index, HashSet::new(), tenses::TenseSet::of("presente"));
    let mut words = NextWords::new(&content, &reader, 120);
    let mut taught: Vec<WordCard> = Vec::new();
    let mut without_a_sentence = 0;
    for _ in 0..120 {
        let w = words.next(&reader).unwrap().word;
        assert!(!reader.has_met(w.word_id), "{} is taught twice", w.lemma);
        without_a_sentence += usize::from(!reader.could_meet(w.word_id));
        reader.meet(w.word_id);
        taught.push(w);
    }
    // the first has none, whichever it is
    assert!((1..=3).contains(&without_a_sentence), "{without_a_sentence} of 120 were taught without a sentence");
    let things = |words: &[WordCard]| words.iter().filter(|w| matches!(w.pos.as_deref(), Some("noun" | "adj"))).count();
    for stretch in [&taught[..30], &taught[30..60], &taught[60..]] {
        assert!(things(stretch) * 3 >= stretch.len() - 3, "{} nouns and adjectives in {}", things(stretch), stretch.len());
    }
    // and it is still the common words that are taught
    let mut ranks: Vec<i64> = taught.iter().map(|w| w.rank).collect();
    ranks.sort();
    assert!(ranks[60] < 200 && ranks[119] < 700, "{ranks:?}");

    // the last words there are to teach
    let all: Vec<i64> = content.new_candidates(usize::MAX, &HashSet::new()).iter().map(|w| w.word_id).collect();
    let (left, met) = all.split_at(3);
    let mut reader = Reader::new(&index, met.iter().copied().collect(), tenses::TenseSet::ALL);
    let mut words = NextWords::new(&content, &reader, 6);
    let mut last = Vec::new();
    while let Some(teach::Next { word: w, .. }) = words.next(&reader) {
        reader.meet(w.word_id);
        last.push(w.word_id);
    }
    last.sort();
    let mut left = left.to_vec();
    left.sort();
    assert_eq!(last, left);
}

/// A player who has known the `n` commonest words for a month, with the
/// tenses open that go with that.
fn player_who_knows(content: &ContentDb, n: usize) -> (Scratch, Connection) {
    let (dir, user) = fresh_user();
    for id in content.teachable_below(i64::MAX).into_iter().take(n) {
        give_card(&user, id, 30.0);
    }
    for tense in TENSES.iter().filter(|t| t.words <= n as i64) {
        tenses::set_open(&user, tense, None).unwrap();
    }
    (dir, user)
}

/// The subjects a session's rounds grade, by the kind of item they are.
fn items_asked(session: &Generated, kind: &str) -> Vec<String> {
    let key = |grades: &Grades| match grades {
        Grades::One(deck::Subject::Item { kind: of, key }) if *of == kind => Some(key.clone()),
        _ => None,
    };
    session.grades.iter().filter_map(key).collect()
}

#[test]
fn normal_sessions_have_a_few_questions_on_genders_and_phrases() {
    let content = content();
    let (dir, user) = player_who_knows(&content, 300);
    let tts = Tts::off(&dir.0);
    let rounds = |session: &Generated| {
        let cards = session.rounds.iter().filter(|r| matches!(r, Round::NewWord { .. } | Round::NewPhrase { .. })).count();
        session.rounds.len() - cards
    };
    for (kind, few) in [(SessionKind::Quick, 1), (SessionKind::Standard, 2), (SessionKind::Deep, 4)] {
        let session = generate(kind, false, &content, &user, &tts, "en");
        let (genders, phrases) = (items_asked(&session, articles::KIND), items_asked(&session, phrases::KIND));
        assert_eq!(genders.len() + phrases.len(), few, "{kind:?}: {genders:?} {phrases:?}");
        assert!(few == 1 || genders.len() == phrases.len(), "{kind:?}: {genders:?} {phrases:?}");
        // they take the place of games, and don't make it longer
        assert!(rounds(&session) <= round_count(kind) + 2, "{kind:?}: {}", rounds(&session));
        let ids: HashSet<i64> = session.rounds.iter().map(|r| serde_json::to_value(r).unwrap()["id"].as_i64().unwrap()).collect();
        assert_eq!(ids.len(), session.rounds.len(), "two rounds with one number");
    }
    // and none for a player who has only started
    let (dir, user) = fresh_user();
    let first = generate(SessionKind::Standard, false, &content, &user, &Tts::off(&dir.0), "en");
    assert!(items_asked(&first, articles::KIND).is_empty() && items_asked(&first, phrases::KIND).is_empty());
}

#[test]
fn their_own_session_fills_up_and_starts_with_what_is_new() {
    let content = content();
    let (dir, user) = player_who_knows(&content, 300);
    let tts = Tts::off(&dir.0);
    let session = |user: &Connection| generate(SessionKind::ArticlesPhrases, false, &content, user, &tts, "en");
    let first = session(&user);
    let (genders, phrases) = (items_asked(&first, articles::KIND), items_asked(&first, phrases::KIND));
    // three new phrases at most: the rest is genders
    assert_eq!((genders.len(), phrases.len()), (9, 3));
    // a new phrase is shown, and then asked about
    for pair in first.rounds[..6].chunks(2) {
        let [Round::NewPhrase { phrase, .. }, Round::Choice { phrase: Some(asked), prompt, prompt_lang, .. }] = pair else {
            panic!("{pair:?}")
        };
        assert_eq!((phrase, prompt.as_str(), prompt_lang.as_str()), (asked, phrase.es.as_str(), "es"));
    }
    // once there are phrases to go over, it is half and half, due or not
    let known: Vec<String> = content.reading().phrases().iter().take(40).map(|p| p.phrase.es.clone()).collect();
    for es in &known {
        deck::grade(&user, phrases::subject(es), 3, None).unwrap();
    }
    assert_eq!(articles_phrases_due(&user, &content), 0);
    let second = session(&user);
    let (genders, phrases) = (items_asked(&second, articles::KIND), items_asked(&second, phrases::KIND));
    assert_eq!((genders.len(), phrases.len()), (6, 6));
    // what is due comes first, and Home says how much of it there is
    let overdue = "UPDATE items SET due_ts = 0 WHERE key IN (SELECT key FROM items ORDER BY key LIMIT 7)";
    user.execute(overdue, []).unwrap();
    user.execute("INSERT INTO items(kind, key, state) VALUES ('phrase', 'no longer a phrase', 2), ('gender', '-1', 2)", []).unwrap();
    assert_eq!(articles_phrases_due(&user, &content), 7);
    let due: HashSet<String> = deck::items(&user, phrases::KIND).into_iter().filter(|(_, card)| card.is_due()).map(|(es, _)| es).collect();
    assert!(items_asked(&session(&user), phrases::KIND).iter().all(|es| due.contains(es)));
    // with nothing met there is nothing to ask
    assert!(session(&fresh_user().1).rounds.is_empty());
}

#[test]
fn a_gender_is_asked_once_the_meaning_was_right_twice() {
    let content = content();
    let (dir, user) = fresh_user();
    let tts = Tts::off(&dir.0);
    let mano = word(&content, "mano");
    let asks = || {
        let session = generate(SessionKind::ArticlesPhrases, false, &content, &user, &tts, "en");
        items_asked(&session, articles::KIND)
    };
    deck::introduce(&user, mano.word_id).unwrap();
    deck::grade(&user, deck::Subject::Word(mano.word_id), 3, None).unwrap();
    deck::grade(&user, deck::Subject::Word(mano.word_id), 1, None).unwrap();
    assert!(asks().is_empty());
    deck::grade(&user, deck::Subject::Word(mano.word_id), 3, None).unwrap();
    assert_eq!(asks(), [mano.word_id.to_string()]);
    // or as soon as the player says that they know the word
    let problema = word(&content, "problema");
    deck::mark_known(&user, problema.word_id).unwrap();
    assert_eq!(asks().len(), 2);
}

#[test]
fn a_phrase_climbs_from_its_meaning_to_a_gap() {
    let content = content();
    let (dir, user) = player_who_knows(&content, 800);
    let tts = Tts::off(&dir.0);
    let index = content.reading();
    let of = |es: &str| index.phrases().iter().find(|p| p.phrase.es == es).unwrap();
    let ask = |es: &str| {
        let mut ctx = GenCtx::new(&content, &index, &user, &tts, "en");
        phrases::ask(&mut ctx, 0, of(es)).0
    };
    let later = || user.execute("UPDATE items SET last_review_ts = last_review_ts - 86400", []).unwrap();
    let meaning = |round: &Round| matches!(round, Round::Choice { prompt_lang, .. } if prompt_lang == "es");

    deck::introduce(&user, phrases::subject("tener razón")).unwrap();
    assert!(meaning(&ask("tener razón")));
    deck::grade(&user, phrases::subject("tener razón"), 3, None).unwrap();
    assert!(meaning(&ask("tener razón")), "a gap on the day it was met");
    later();
    let Round::Cloze { sentence_es, options, answer_index, phrase, .. } = ask("tener razón") else { panic!("no gap") };
    // the verb stays, whatever its form, and what goes with it is asked for
    assert_eq!(options[answer_index as usize], "razón");
    assert!(sentence_es.contains("___") && !sentence_es.contains("razón") && sentence_es.to_lowercase().contains("t"), "{sentence_es}");
    assert_eq!(phrase.unwrap().es, "tener razón");
    // missed, it is asked for its meaning again
    deck::grade(&user, phrases::subject("tener razón"), 1, None).unwrap();
    later();
    assert!(meaning(&ask("tener razón")));
    // one that has no verb is taken out whole
    deck::mark_known(&user, phrases::subject("por favor")).unwrap();
    let Round::Cloze { options, answer_index, .. } = ask("por favor") else { panic!("no gap") };
    assert_eq!(options[answer_index as usize], "por favor");
}

#[test]
fn a_question_on_a_phrase_has_one_right_answer() {
    let content = content();
    let (dir, user) = player_who_knows(&content, 2000);
    let tts = Tts::off(&dir.0);
    let index = content.reading();
    let gloss: HashMap<&str, HashSet<String>> =
        index.phrases().iter().map(|p| (p.phrase.es.as_str(), gloss_parts(Some(&p.phrase.gloss_en)))).collect();
    let mut ctx = GenCtx::new(&content, &index, &user, &tts, "en");
    let open: Vec<_> = ctx.reader.phrases().collect();
    assert!(open.len() > 500, "{} phrases", open.len());
    let mut gaps = 0;
    for (i, phrase) in open.iter().enumerate().filter(|(i, _)| i % 4 == 0) {
        let es = phrase.phrase.es.as_str();
        if i % 8 == 0 {
            deck::mark_known(&user, phrases::subject(es)).unwrap();
        }
        let (options, answer, meanings) = match phrases::ask(&mut ctx, 0, phrase).0 {
            Round::Choice { options, answer_index, prompt_lang, .. } => (options, answer_index, prompt_lang == "es"),
            Round::Cloze { sentence_es, options, answer_index, .. } => {
                gaps += 1;
                assert_eq!(sentence_es.matches("___").count(), 1, "{sentence_es}");
                (options, answer_index, false)
            }
            round => panic!("{round:?}"),
        };
        assert_four_that_read_differently(&options, es);
        for (at, option) in options.iter().enumerate().filter(|(at, _)| *at as i32 != answer) {
            if meanings {
                assert!(gloss_parts(Some(option)).is_disjoint(&gloss[es]), "{es}: {options:?}, {at}");
            } else if phrase.verb.is_none() {
                assert!(!crate::phrases::alike(option, es) && gloss[option.as_str()].is_disjoint(&gloss[es]), "{es}: {options:?}");
            }
        }
    }
    assert!(gaps > 60, "{gaps} gaps");
}

#[test]
fn a_rude_word_is_asked_among_others_that_could_not_be_it() {
    let content = content();
    let words = content.adult_words();
    let by_gloss = |gloss: &str| words.iter().find(|word| word.gloss_en.as_deref() == Some(gloss));
    for word in &words {
        let (meanings, answer) = options_for(&content, word, Shown::Meaning, "en");
        assert_eq!((meanings.len(), Some(&meanings[answer as usize])), (4, word.gloss_en.as_ref()), "{}", word.lemma);
        let (lemmas, _) = options_for(&content, word, Shown::Word, "en");
        // (two of these words can have the very same gloss, so the answer is left out before looking them up)
        let wrong = meanings.iter().filter(|gloss| Some(*gloss) != word.gloss_en.as_ref());
        let others = wrong.filter_map(|gloss| by_gloss(gloss)).chain(words.iter().filter(|other| lemmas.contains(&other.lemma)));
        let others: Vec<&str> = others.map(|other| other.lemma.as_str()).filter(|other| *other != word.lemma).collect();
        assert!(others.len() >= 4, "too easy: {} {others:?}", word.lemma);
        assert!(others.iter().all(|other| !crate::adults::alike(other, &word.lemma) && !crate::adults::is_slur(other)), "{} {others:?}", word.lemma);
    }
    // and no other word is asked about among these
    let casa = word(&content, "casa");
    assert!((0..5).all(|_| options_for(&content, &casa, Shown::Word, "en").0.iter().all(|lemma| words.iter().all(|word| word.lemma != *lemma))));
}
