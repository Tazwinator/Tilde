//! What the player can do by now: it says what the answers show, and no more.

use super::progression::Forms;
use super::*;
use crate::progress;
use crate::session::teach::first_words;
use crate::tenses::TenseSet;
use tilde_core::types::{Situation, WordState};

const DAY: i64 = 86_400;

/// Lets this many days go by.
fn days_later(app: &TestApp, days: i64) {
    let s = days * DAY;
    sql(
        app,
        &format!(
            "UPDATE cards SET due_ts = due_ts - {s}, last_review_ts = last_review_ts - {s};
             UPDATE reviews SET ts = ts - {s}; UPDATE events SET ts = ts - {s};"
        ),
    );
}

fn id(app: &TestApp, lemma: &str) -> i64 {
    word_search(app.state(), lemma.into(), 9).into_iter().find(|w| w.lemma == lemma).unwrap().word_id
}

/// Answers a question about each of these words.
fn asked(app: &TestApp, lemmas: &[&str], right: bool) {
    let ids: Vec<i64> = lemmas.iter().map(|lemma| id(app, lemma)).collect();
    user(app, |conn| ids.iter().for_each(|id| drop(deck::grade(conn, deck::Subject::Word(*id), if right { 3 } else { 1 }, None).unwrap())));
}

fn situation(app: &TestApp, id: &str) -> Situation {
    progress_get(app.state()).situations.into_iter().find(|s| s.id == id).unwrap()
}

fn has(situation: &Situation, state: WordState) -> Vec<&str> {
    situation.words.iter().filter(|w| w.state == state).map(|w| w.lemma.as_str()).collect()
}

/// The tenses a situation is read with.
fn open_for(situation: &progress::Situation) -> TenseSet {
    TenseSet::of("presente").with(situation.tense.map_or(TenseSet::NONE, |tense| TenseSet::of(tense.key)))
}

// --- the texts ---

#[test]
fn every_situation_can_be_read_with_its_words_and_its_tense() {
    with_app(|app| {
        let content = app.state().content.lock().unwrap();
        let index = content.reading();
        let sentences = || progress::situations().iter().flat_map(|s| s.sentences.iter().map(move |sentence| (s, sentence)));
        let ids = content.by_tatoeba_number(sentences().map(|(_, s)| s.number));
        let mut wrong = Vec::new();
        for (situation, s) in sentences() {
            let id = *ids.get(&s.number).unwrap_or_else(|| panic!("the dictionary has no {} \"{}\"", s.number, s.text.es));
            let there: (String, String, String) = content
                .conn
                .query_row("SELECT es, en, author FROM sentences WHERE id = ?1", [id], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))
                .unwrap();
            assert_eq!(there, (s.text.es.clone(), s.text.en.clone(), s.author.clone()), "sentence {}", s.number);
            let open = open_for(situation);
            let words: HashSet<i64> = index.words_of(id, &HashSet::new(), open).into_iter().collect();
            if !index.can_read(id, &words, open) {
                wrong.push(format!("\"{}\" takes another tense or word", s.text.es));
            }
            for word in &words {
                let without = words.iter().copied().filter(|w| w != word).collect();
                if index.can_read(id, &without, open) {
                    wrong.push(format!("\"{}\" is read without {word}", s.text.es));
                }
            }
        }
        assert!(wrong.is_empty(), "{wrong:#?}");
        let mut names = HashSet::new();
        for s in progress::situations() {
            assert!(names.insert(&s.id) && s.sentences.len() == 3, "{}", s.id);
            assert!(!s.title.es.ends_with('.') && s.title.es.starts_with(char::is_lowercase), "\"{}\" goes on a sentence", s.title.es);
        }
        assert!(sentences().all(|(_, s)| ids.contains_key(&s.number)) && ids.len() == sentences().count(), "a sentence is there twice");
    });
}

#[test]
fn there_is_always_a_situation_not_far_off() {
    with_app(|app| {
        let content = app.state().content.lock().unwrap();
        let index = content.reading();
        let numbers = progress::situations().iter().flat_map(|s| &s.sentences).map(|s| s.number);
        let ids = content.by_tatoeba_number(numbers);
        let order = first_words(&content, 1_500);
        // how many words a player has met by the time each is theirs
        let met = |situation: &progress::Situation| {
            let readable = |n: usize| {
                let met: HashSet<i64> = order[..n].iter().map(|w| w.word_id).collect();
                situation.sentences.iter().all(|s| index.can_read(ids[&s.number], &met, open_for(situation)))
            };
            (0..=order.len()).collect::<Vec<_>>().partition_point(|n| !readable(*n)).max(situation.tense.map_or(0, |tense| tense.words as usize))
        };
        let mut at: Vec<usize> = progress::situations().iter().map(met).collect();
        assert!(at.is_sorted(), "not in the order they come in: {at:?}");
        at.retain(|n| *n <= 700);
        assert!(at[0] <= 5 && at.len() >= 30, "{at:?}");
        assert!(at.windows(2).all(|w| w[1] - w[0] <= 30 || w[0] >= 200), "a long wait: {at:?}");
    });
}

#[test]
fn every_gift_is_whole_and_its_example_is_in_the_dictionary() {
    with_app(|app| {
        let forms = Forms::read(app);
        let content = app.state().content.lock().unwrap();
        let everything: HashSet<i64> = content.new_candidates(2_500, &HashSet::new()).iter().map(|w| w.word_id).collect();
        let open = HashSet::from(["presente".to_string()]);
        let mut seen = HashSet::new();
        for gift in gifts::all() {
            assert!(seen.insert(&gift.es), "{} twice", gift.es);
            assert_ne!(gift.literal.as_ref(), Some(&gift.en), "{}", gift.es);
            let (es, en) = (&gift.example.es, &gift.example.en);
            let there = match &gift.author {
                Some(author) => content.conn.query_row(
                    "SELECT COUNT(*) FROM sentences WHERE es = ?1 AND en = ?2 AND author = ?3",
                    [es, en, author],
                    |r| r.get::<_, i64>(0),
                ),
                None => content.conn.query_row("SELECT COUNT(*) FROM phrases WHERE example_es = ?1 AND example_en = ?2", [es, en], |r| r.get(0)),
            };
            assert!(there.unwrap() > 0, "the dictionary has no \"{es}\"");
            // what explains it is simpler than what it explains, apart from
            // what it quotes
            let own: String = gift.when.es.split(['«', '»']).step_by(2).collect();
            let hard = forms.unknown_in(&own, &everything, &open);
            assert!(hard.is_empty(), "{}: {hard:?}", gift.es);
        }
    });
}

// --- the player ---

#[test]
fn nothing_is_claimed_before_the_first_answer() {
    with_app(|app| {
        let progress = progress_get(app.state());
        assert_eq!((progress.right, progress.stuck), (0, 0));
        assert!(progress.lasted.is_empty() && progress.fresh.is_empty() && progress.sentences.is_empty());
        assert!(progress.situations.iter().all(|s| !s.mine && s.since.is_none() && !s.words.is_empty()));
        assert!(progress_words(app.state()).is_empty() && gifts_list(app.state()).is_empty());
        // a word that was only typed in shows nothing either
        own_add_word(app.state(), id(app, "casa"), None).unwrap();
        assert_eq!(progress_get(app.state()).right, 0);
    });
}

#[test]
fn a_situation_is_the_players_once_its_words_are_right_on_a_second_day() {
    with_app(|app| {
        let first = progress_get(app.state()).situations.remove(0);
        let words: Vec<&str> = first.words.iter().map(|w| w.lemma.as_str()).collect();
        assert_eq!(words, ["ser", "de"]);
        for _ in 0..3 {
            asked(app, &words, true);
        }
        // the day they are met: a sentence to try, and no claim
        let today = progress_get(app.state());
        assert_eq!((today.right, today.stuck, today.fresh.len()), (2, 0, 2));
        assert_eq!(has(&today.situations[0], WordState::Fresh), words);
        assert!(!today.situations[0].mine);
        assert!(!today.sentences.is_empty());
        assert!(today.sentences.iter().all(|s| s.met_days_ago == Some(0) && words.contains(&s.word.as_deref().unwrap())));

        days_later(app, 2);
        asked(app, &["ser"], true);
        assert!(!situation(app, &first.id).mine, "\"de\" has had no second day");
        asked(app, &["de"], true);
        let now = situation(app, &first.id);
        assert!(now.mine && now.since.is_some_and(|since| day::since(since as f64) == 0));
        assert_eq!(progress_get(app.state()).lasted, []);

        // a week on, both count for longer; the one that is missed doesn't
        days_later(app, 6);
        asked(app, &["ser"], true);
        asked(app, &["de"], false);
        let week = progress_get(app.state());
        assert_eq!((week.right, week.stuck), (1, 1));
        assert_eq!(week.lasted.iter().map(|l| (l.days, l.words)).collect::<Vec<_>>(), [(7, 1)]);
        assert_eq!(has(&week.situations[0], WordState::Missing), ["de"]);
        let stuck = progress_words(app.state());
        assert_eq!(stuck.iter().map(|w| (w.lemma.as_str(), w.days)).collect::<Vec<_>>(), [("ser", 8)]);
    });
}

#[test]
fn a_word_started_over_with_starts_from_nothing() {
    with_app(|app| {
        asked(app, &["casa"], true);
        days_later(app, 3);
        asked(app, &["casa"], true);
        assert_eq!(progress_get(app.state()).stuck, 1);
        word_reset(app.state(), id(app, "casa")).unwrap();
        assert_eq!(progress_get(app.state()).right, 0);
        // what was answered before is still in the history, and doesn't count
        asked(app, &["casa"], true);
        let progress = progress_get(app.state());
        assert_eq!((progress.right, progress.stuck), (1, 0));
    });
}

#[test]
fn what_was_known_before_tilde_is_never_counted_as_remembered() {
    with_app(|app| {
        let commonest: Vec<i64> = teachable(app)[..300].iter().map(|w| w.word_id).collect();
        user(app, |conn| commonest.iter().for_each(|id| deck::mark_known(conn, *id).unwrap()));
        let progress = progress_get(app.state());
        assert_eq!((progress.right, progress.stuck, progress.lasted.len()), (0, 0, 0));
        // they can read with those words, and it says that no answer showed it
        assert!(!progress.sentences.is_empty() && progress.sentences.iter().all(|s| s.word.is_none()));
        let mine: Vec<&Situation> = progress.situations.iter().filter(|s| s.mine).collect();
        assert!(mine.len() > 10);
        assert!(mine.iter().all(|s| s.since.is_none() && has(s, WordState::Assumed).len() == s.words.len()));
        // one they typed in since then is one they weren't sure of, until they are asked
        sql(app, "UPDATE cards SET last_review_ts = last_review_ts - 60");
        own_add_word(app.state(), id(app, "gracias"), None).unwrap();
        assert_eq!(has(&situation(app, "gracias"), WordState::Missing), ["gracias"]);
        asked(app, &["gracias"], true);
        assert!(situation(app, "gracias").mine);
        // one missed is a word they don't have after all
        asked(app, &["gracias"], false);
        let thanks = situation(app, "gracias");
        assert!(!thanks.mine);
        assert_eq!(has(&thanks, WordState::Missing), ["gracias"]);
    });
}

#[test]
fn a_situation_in_another_tense_waits_for_it_to_open() {
    with_app(|app| {
        let words: Vec<String> = situation(app, "adonde-fuiste").words.into_iter().map(|w| w.lemma).collect();
        let words: Vec<&str> = words.iter().map(String::as_str).collect();
        asked(app, &words, true);
        days_later(app, 1);
        asked(app, &words, true);
        let waiting = situation(app, "adonde-fuiste");
        assert_eq!((waiting.mine, waiting.closed_tense.as_deref()), (false, Some("pretérito")));
        assert_eq!(has(&waiting, WordState::Stuck).len(), words.len());
        tense_open(app.state(), "pretérito".into(), true).unwrap();
        let open = situation(app, "adonde-fuiste");
        assert_eq!((open.mine, open.closed_tense), (true, None));
    });
}

#[test]
fn the_summary_says_what_has_stuck_and_only_the_first_time() {
    with_app(|app| {
        let start = session_start(app.state(), SessionKind::Standard);
        (0..start.rounds.len()).for_each(|i| drop(answer(app, &start, i, true)));
        let first = session_finish(app.state(), start.session_id);
        assert!(!first.new_words.is_empty() && first.stuck.is_empty() && first.situations.is_empty());

        days_later(app, 3);
        let start = session_start(app.state(), SessionKind::ReviewOnly);
        (0..start.rounds.len()).for_each(|i| drop(answer(app, &start, i, true)));
        let second = session_finish(app.state(), start.session_id);
        assert_eq!(second.stuck.iter().collect::<HashSet<_>>(), first.new_words.iter().collect());
        let mine = progress_get(app.state()).situations.into_iter().filter(|s| s.mine).map(|s| s.title).collect::<Vec<_>>();
        assert!(!mine.is_empty());
        assert_eq!(second.situations, mine);

        days_later(app, 60);
        let start = session_start(app.state(), SessionKind::ReviewOnly);
        (0..start.rounds.len()).for_each(|i| drop(answer(app, &start, i, true)));
        let third = session_finish(app.state(), start.session_id);
        assert!(third.correct > 0 && third.stuck.is_empty() && third.situations.is_empty());
    });
}

#[test]
fn a_level_brings_its_gift_once() {
    with_app(|app| {
        sql(app, "INSERT INTO events(ts, kind, xp) VALUES (0, 'session', 995)");
        assert_eq!(gifts_list(app.state()).len(), 1);
        let told = |app: &TestApp| {
            let progress = progress_get(app.state());
            (progress.gifts, progress.next_gift)
        };
        assert_eq!(told(app), (1, Some(2)));
        let start = session_start(app.state(), SessionKind::Quick);
        let brought: Vec<String> =
            (0..start.rounds.len()).filter_map(|i| answer(app, &start, i, true).level_up?.gift).map(|gift| gift.es).collect();
        assert_eq!(brought, [gifts::all()[1].es.as_str()]);
        assert_eq!(session_finish(app.state(), start.session_id).level_up.unwrap().gift.unwrap().level, 2);
        assert_eq!(gifts_list(app.state()).len(), 2);
        assert_eq!(told(app), (2, Some(3)));
        // the last one is the last, and nothing is announced after it
        sql(app, "INSERT INTO events(ts, kind, xp) VALUES (0, 'session', 500000)");
        assert_eq!(told(app), (gifts::all().len() as i64, None));
    });
}
