//! The mini stories: every file held to its level, its tenses and the
//! dictionary, and the commands that serve and finish them.

use super::*;
use crate::reading::{words_in, MISSING_FORMS};
use crate::session::teach::first_words;
use crate::stories::{all, Story};
use crate::tenses::TenseSet;
use tilde_core::srt::WordMatcher;
use tilde_core::types::{Bilingual, WordCard};

fn with_content(f: impl FnOnce(&ContentDb) + Send + 'static) {
    with_app(|app| f(&app.state().content.lock().unwrap()));
}

fn forms_in(text: &str) -> Vec<String> {
    words_in(text).into_iter().map(|(_, word)| word.to_lowercase()).collect()
}

/// The words a story may be written with: those of its level, by lemma.
fn level(content: &ContentDb, story: &Story) -> HashSet<String> {
    first_words(content, story.level).into_iter().map(|w| w.lemma).collect()
}

fn word(content: &ContentDb, lemma: &str) -> Option<WordCard> {
    content.word(*content.word_ids_by_lemma(lemma).first()?)
}

/// The tags `forms` has for this form of this word; none if it isn't one.
fn tags(content: &ContentDb, form: &str, word: i64) -> Vec<String> {
    let mut stmt = content.conn.prepare("SELECT tag FROM forms WHERE form = ?1 AND word_id = ?2").unwrap();
    let tags = stmt.query_map(rusqlite::params![form, word], |r| r.get(0)).unwrap();
    tags.map(|tag| tag.unwrap()).collect()
}

#[test]
fn every_file_is_in_the_list() {
    let dir = Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/stories"));
    let mut files: Vec<String> = std::fs::read_dir(dir)
        .unwrap()
        .map(|f| f.unwrap().path().file_stem().unwrap().to_string_lossy().into_owned())
        .collect();
    let mut listed: Vec<String> = all().iter().map(|s| s.id.to_string()).collect();
    assert!(all().is_sorted_by_key(|s| s.level), "easiest first: {listed:?}");
    files.sort();
    listed.sort();
    assert_eq!(files, listed);
}

#[test]
fn every_word_of_a_story_is_the_dictionarys() {
    with_content(|content| {
        let suggest = content.form_index();
        for story in all() {
            let mut wrong = Vec::new();
            for token in story.words() {
                let form = token.text.to_lowercase();
                let Some(lemma) = token.lemma.as_deref() else {
                    assert!(token.text.starts_with(char::is_uppercase), "{}: \"{form}\" is no name", story.id);
                    continue;
                };
                let found = word(content, lemma);
                let is_form = |w: &WordCard| !tags(content, &form, w.word_id).is_empty() || MISSING_FORMS.contains(&(form.as_str(), lemma));
                if !found.as_ref().is_some_and(|w| w.gloss_en.is_some() && is_form(w)) {
                    let meant = suggest.lookup(&form).first().and_then(|id| content.word(*id)).map(|w| w.lemma);
                    wrong.push(format!("{}: {form}", meant.unwrap_or_else(|| "?".into())));
                }
            }
            wrong.sort();
            wrong.dedup();
            assert!(wrong.is_empty(), "{}: these need a line under \"-- words\":\n{}", story.id, wrong.join("\n"));
        }
    });
}

#[test]
fn a_story_keeps_to_the_words_of_its_level() {
    with_content(|content| {
        for story in all() {
            let level = level(content, story);
            let is_new = |lemma: &str| !level.contains(lemma);
            let words = story.words().count();
            assert!((150..=400).contains(&words), "{}: {words} words", story.id);
            let new: Vec<&str> = story.words().filter_map(|w| w.lemma.as_deref()).filter(|l| is_new(l)).collect();
            assert!(new.len() * 20 <= words, "{}: {} of {words} words are not of its level: {new:?}", story.id, new.len());

            // and a question brings no word that the story didn't
            let used: HashSet<String> = story.words().map(|w| w.text.to_lowercase()).collect();
            for q in &story.questions {
                for form in std::iter::once(&q.question).chain(&q.options).flat_map(|t| forms_in(&t.es)) {
                    let mut stmt = content.conn.prepare("SELECT lemma FROM words JOIN forms ON word_id = id WHERE form = ?1").unwrap();
                    let known = stmt.query_map([&form], |r| r.get::<_, String>(0)).unwrap().any(|lemma| level.contains(&lemma.unwrap()));
                    assert!(known || used.contains(&form), "{}: a question asks with \"{form}\"", story.id);
                }
            }
        }
    });
}

#[test]
fn a_story_keeps_to_the_tenses_it_names() {
    with_content(|content| {
        for story in all() {
            let named = story.tenses.iter().fold(TenseSet::NONE, |set, t| set.with(TenseSet::of(t.key)));
            let mut used = TenseSet::NONE;
            for tense in &story.tenses {
                assert!(tense.words as usize <= story.level, "{}: the {} is not of its level", story.id, tense.key);
            }
            for sentence in story.sentences() {
                let mut after_haber = false;
                for token in sentence.pieces.iter().filter(|p| p.is_word && p.lemma.is_some()) {
                    let lemma = token.lemma.as_deref().unwrap();
                    let tags = tags(content, &token.text.to_lowercase(), word(content, lemma).unwrap().word_id);
                    let table = |tag: &String| tag.split('|').next().unwrap().to_string();
                    if after_haber && tags.iter().any(|t| table(t) == "participio") {
                        used = used.with(TenseSet::of("perfecto"));
                    }
                    after_haber = lemma == "haber";
                    let tenses: Vec<TenseSet> = tags.iter().map(|t| TenseSet::of_table(&table(t))).collect();
                    // a form that is a tense, whatever way it is read
                    if tenses.is_empty() || tenses.iter().any(|t| t.is_empty()) {
                        continue;
                    }
                    let fits: Vec<&TenseSet> = tenses.iter().filter(|t| named.has_all(**t)).collect();
                    assert!(!fits.is_empty(), "{}: \"{}\" is in none of its tenses: {}", story.id, token.text, sentence.text.es);
                    if fits.len() == tenses.len() {
                        used = tenses.iter().fold(used, |set, t| set.with(*t));
                    }
                }
            }
            assert!(named.has_all(used), "{}: it uses the perfecto and doesn't say so", story.id);
            let unused: Vec<&str> = story.tenses.iter().filter(|t| !used.has(t)).map(|t| t.key).collect();
            assert!(unused.is_empty(), "{}: it has no {unused:?}", story.id);
        }
    });
}

#[test]
fn every_text_of_a_story_is_whole() {
    let whole = |t: &Bilingual, whose: &str| {
        assert!(!t.es.is_empty() && !t.en.is_empty(), "{whose}: {t:?}");
        let n = |text: &str, c: char| text.matches(c).count();
        assert_eq!((n(&t.es, '¿'), n(&t.es, '¡'), n(&t.es, '«')), (n(&t.es, '?'), n(&t.es, '!'), n(&t.es, '»')), "{whose}: {}", t.es);
        assert_eq!(n(&t.en, '"') % 2, 0, "{whose}: {}", t.en);
        // a question is one in both languages
        assert_eq!(t.es.contains('?'), t.en.contains('?'), "{whose}: {t:?}");
    };
    for story in all() {
        for sentence in story.sentences() {
            whole(&sentence.text, story.id);
            assert!(sentence.text.es.ends_with(['.', '?', '!', '…', '—']) || sentence.text.es.ends_with("—."), "{}", sentence.text.es);
        }
        assert_eq!(story.questions.len(), 3, "{}", story.id);
        for q in &story.questions {
            std::iter::once(&q.question).chain(&q.options).for_each(|t| whole(t, story.id));
            assert_eq!(q.options.len(), 3, "{}: {}", story.id, q.question.es);
            assert!((0..3).contains(&q.answer_index), "{}: {} has no right answer", story.id, q.question.es);
            let different: HashSet<&str> = q.options.iter().map(|o| o.es.as_str()).collect();
            assert_eq!(different.len(), 3, "{}: {}", story.id, q.question.es);
        }
        // the right answer is not always in the same place
        let places: HashSet<i32> = story.questions.iter().map(|q| q.answer_index).collect();
        assert!(places.len() > 1, "{}", story.id);
    }
}

/// For whoever writes a story: the words of each level, and what a tap on
/// each word of each story says.
/// `cargo test -p tilde-app stories::show -- --ignored --nocapture`
#[test]
#[ignore = "prints what to read when writing a story"]
fn show() {
    with_content(|content| {
        let most = all().iter().map(|s| s.level).max().unwrap_or(0);
        for (i, w) in first_words(content, most).iter().enumerate() {
            println!("{}\t{}\t{}", i + 1, w.lemma, w.gloss_en.as_deref().unwrap_or(""));
        }
        for story in all() {
            let level = level(content, story);
            println!("\n{}: {} words", story.id, story.words().count());
            for sentence in story.sentences() {
                println!("\n{}\n{}", sentence.text.es, sentence.text.en);
                for token in sentence.pieces.iter().filter(|p| p.is_word) {
                    let Some(lemma) = &token.lemma else { continue };
                    let gloss = word(content, lemma).and_then(|w| w.gloss_en).unwrap_or_default();
                    let new = if level.contains(lemma) { "" } else { "NEW " };
                    let note = token.note.as_ref().map(|n| format!(" «{}»: {}", n.es, n.en)).unwrap_or_default();
                    println!("    {} = {new}{lemma}: {gloss}{note}", token.text);
                }
            }
        }
    });
}

/// Gives the player cards for these words of the story, by their lemmas.
fn meet(app: &TestApp, lemmas: &[String]) {
    let ids: Vec<i64> = lemmas.iter().flat_map(|l| app.state().content.lock().unwrap().word_ids_by_lemma(l)).collect();
    insert_cards(app, &ids, 1, 0);
}

#[test]
fn a_story_is_ready_once_nearly_all_its_words_are_met() {
    with_app(|app| {
        let state = app.state();
        let story = &all()[0];
        let info = || stories_list(state).remove(0);
        // names are known to everybody
        let names = story.words().filter(|w| w.lemma.is_none()).count();
        assert_eq!(info().words, story.words().count() as i64);
        assert!((info().known - names as f64 / info().words as f64).abs() < 1e-9);
        assert!(!info().ready && info().finished_at.is_none());

        // the words of its level are enough for it
        let level: Vec<String> = level(&state.content.lock().unwrap(), story).into_iter().collect();
        meet(app, &level);
        assert!(info().known >= 0.95 && info().known < 1.0 && info().ready, "{:?}", info());
        // and one by one the others come in
        let mut known = info().known;
        let new: Vec<i64> = story_get(state, story.id.into()).unwrap().words.iter().filter(|w| !w.in_deck).map(|w| w.word_id).collect();
        for id in new {
            own_add_word(state, id, None).unwrap();
            assert!(info().known > known);
            known = info().known;
        }
        assert_eq!(info().known, 1.0);
        assert!(story_get(state, story.id.into()).unwrap().words.iter().all(|w| w.in_deck));
    });
}

#[test]
fn the_text_of_a_story_can_be_tapped() {
    with_app(|app| {
        let story = story_get(app.state(), "eres-tu-hijo".into()).unwrap();
        let words: HashMap<i64, &str> = story.words.iter().map(|w| (w.word_id, w.lemma.as_str())).collect();
        let sentences: Vec<&tilde_core::types::StorySentence> = story.paragraphs.iter().flatten().collect();
        let mut tapped = HashSet::new();
        for sentence in &sentences {
            assert_eq!(sentence.pieces.iter().map(|p| p.text.as_str()).collect::<String>(), sentence.es);
            tapped.extend(sentence.pieces.iter().filter_map(|p| p.word_id));
        }
        assert_eq!(tapped, words.keys().copied().collect());
        let says = |sentence: &str, form: &str| {
            let piece = sentences.iter().find(|s| s.es == sentence).unwrap().pieces.iter().find(|p| p.text == form).unwrap();
            (piece.word_id.map(|id| words[&id]), piece.note.as_ref().map(|n| n.en.as_str()))
        };
        // "sé" is "saber", not "ser"; a name is no word, though the dictionary has "luis"
        assert_eq!(says("—Claro que lo sé —dice ella—.", "sé"), (Some("saber"), None));
        assert_eq!(says("Luis mira la hora.", "Luis"), (None, None));
        assert_eq!(says("Pero la mujer vuelve a llamar.", "vuelve"), (Some("volver"), Some("calls again")));

        assert!(story_get(app.state(), "no-such-story".into()).is_err());
        assert!(story_finish(app.state(), "no-such-story".into(), 3, 0).is_err());
    });
}

#[test]
fn a_finished_story_counts_as_time_and_xp_and_grades_nothing() {
    with_app(|app| {
        let state = app.state();
        let id = || "eres-tu-hijo".to_string();
        let done = story_finish(state, id(), 2, 125_000).unwrap();
        assert_eq!((done.xp, done.level_up.is_none()), (40, true));
        let profile = profile_get(state);
        assert_eq!((profile.xp, profile.minutes_total), (40, 2));
        // it is no session, and still a day spent on Spanish
        assert_eq!(profile.sessions_total, 0);
        assert_eq!(stats_get(state).xp_per_week.last().unwrap().value, 40.0);
        assert_eq!((count(app, "cards"), count(app, "reviews"), count(app, "round_log")), (0, 0, 0));
        let score: f64 = user(app, |conn| conn.query_row("SELECT score FROM finished WHERE kind = 'story'", [], |r| r.get(0))).unwrap();
        assert!((score - 2.0 / 3.0).abs() < 1e-9);
        assert!(stories_list(state)[0].finished_at.is_some());
        // a story is no tense, and opens none
        assert_eq!(tenses_list(state).tenses.iter().filter(|t| t.open).count(), 1);
        assert_eq!(backup_folder(state).backups.len(), 1);

        // read again, it counts again, but no more than a reading can take
        story_finish(state, id(), 99, i64::MAX).unwrap();
        assert_eq!((profile_get(state).xp, profile_get(state).minutes_total), (90, 22));
        story_finish(state, id(), 0, -5).unwrap();
        assert_eq!(profile_get(state).minutes_total, 22);
        // 110 XP so far, and a level takes 500
        let levels: Vec<Option<i32>> = (0..9).map(|_| story_finish(state, id(), 3, 0).unwrap().level_up.map(|l| l.level)).collect();
        assert_eq!(levels, [None, None, None, None, None, None, None, Some(1), None]);
    });
}

#[test]
fn a_story_that_cannot_be_saved_says_so() {
    with_app(|app| {
        user(app, |conn| conn.execute_batch("CREATE TRIGGER full BEFORE INSERT ON events BEGIN SELECT RAISE(ABORT, 'full'); END;")).unwrap();
        assert!(story_finish(app.state(), "eres-tu-hijo".into(), 3, 1000).is_err());
        assert_eq!(count(app, "finished"), 0);
    });
}

#[test]
fn a_word_added_from_a_story_joins_the_deck_once() {
    with_app(|app| {
        let state = app.state();
        let id = teachable(app)[0].word_id;
        own_add_word(state, id, None).unwrap();
        assert!(word_detail(state, id).unwrap().word.in_deck);
        // it changes nothing about a word that is known
        word_mark_known(state, id).unwrap();
        own_add_word(state, id, None).unwrap();
        assert!(word_detail(state, id).unwrap().word.known);
        // nor is there a card for a word the dictionary doesn't have
        assert!(own_add_word(state, -1, None).is_err());
        assert_eq!(count(app, "cards"), 1);
    });
}

#[test]
fn reading_a_story_is_not_time_away() {
    with_app(|app| {
        let state = app.state();
        let start = session_start(state, SessionKind::Quick);
        answer(app, &start, first_quiz(&start), true);
        session_finish(state, start.session_id);
        user(app, |conn| conn.execute("UPDATE events SET ts = ts - 10 * 86400", [])).unwrap();
        assert_eq!(profile_get(state).days_since_last_session, 10);
        story_finish(state, "eres-tu-hijo".into(), 3, 1000).unwrap();
        assert_eq!(profile_get(state).days_since_last_session, 0);
    });
}
