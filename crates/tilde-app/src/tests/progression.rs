//! Thirty days in the life of a few players, played through the commands, to
//! see that nothing comes too early and that everything comes in the end.
//!
//! What a player can read is worked out here from the `forms` table alone,
//! without `reading`, which is what is being tested: more roughly, but by
//! other means.

use super::*;
use crate::tenses::{by_shown, TENSES};

const DAY: i64 = 86_400;

/// What the dictionary says of the written forms: (word, tag) for each.
pub(super) struct Forms(HashMap<String, Vec<(i64, String)>>);

impl Forms {
    pub(super) fn read(app: &TestApp) -> Forms {
        let content = app.state().content.lock().unwrap();
        let mut stmt = content.conn.prepare("SELECT form, word_id, tag FROM forms").unwrap();
        let mut forms: HashMap<String, Vec<(i64, String)>> = HashMap::new();
        let mut rows = stmt.query([]).unwrap();
        while let Some(r) = rows.next().unwrap() {
            forms.entry(r.get(0).unwrap()).or_default().push((r.get(1).unwrap(), r.get(2).unwrap()));
        }
        Forms(forms)
    }

    /// What in a sentence a player who has `met` these words and has these
    /// tenses `open` can't know.
    pub(super) fn unknown_in(&self, sentence: &str, met: &HashSet<i64>, open: &HashSet<String>) -> Vec<String> {
        let is_open = |tag: &str| {
            let table = tag.split('|').next().unwrap();
            TENSES.iter().find(|t| t.tables.contains(&table)).is_none_or(|t| open.contains(t.key))
        };
        let known = |token: &str| match self.0.get(&token.to_lowercase()) {
            Some(forms) => forms.iter().any(|(word, tag)| met.contains(word) && is_open(tag)),
            // a name, or the one common word that the dictionary lacks
            None => token.starts_with(char::is_uppercase) || token == "tus",
        };
        let tokens = sentence.split(|c: char| !c.is_alphabetic()).filter(|token| !token.is_empty());
        tokens.filter(|token| !known(token)).map(String::from).collect()
    }
}

/// How many words a sentence has.
fn length(sentence: &str) -> usize {
    sentence.split(|c: char| !c.is_alphabetic()).filter(|token| !token.is_empty()).count()
}

/// What thirty days came to.
#[derive(Default)]
struct Month {
    /// Rounds of each kind; a choice that asks for the Spanish is "recall",
    /// and one about a set phrase a "phrase", or a "gap" in a sentence.
    rounds: HashMap<String, usize>,
    /// Every sentence shown, and how many times.
    sentences: HashMap<String, usize>,
    /// Cards that had no sentence to show, from the second day on.
    bare_cards: usize,
    cards: usize,
    new_words: Vec<tilde_core::types::WordCard>,
    /// The set phrases shown, and the day they came up.
    phrases: HashMap<String, i64>,
    /// How often each tense was asked, and on which day it opened.
    asked: HashMap<String, usize>,
    opened: HashMap<String, i64>,
    /// The day each lesson was taken, and how often what they taught came
    /// back.
    lessons: HashMap<String, i64>,
    grammar: usize,
}

impl Month {
    /// How many words its sentences have, on average.
    fn length(&self) -> f64 {
        let words: usize = self.sentences.iter().map(|(sentence, times)| length(sentence) * times).sum();
        words as f64 / self.sentences.values().sum::<usize>() as f64
    }

    /// What is promised to everybody, whatever they knew.
    fn check(&self) {
        // some of every kind of round. Chance decides which one a word gets,
        // so this is well below the 15 or more that the rarest of the first
        // ten usually comes to
        let kinds = ["choice", "recall", "listen", "cloze", "build", "write", "listen_type", "conjugation", "match", "review_card", "article"];
        for (kinds, least) in [(&kinds[..], 6), (&["speak"], 4), (&["new_phrase", "phrase", "gap"], 2)] {
            for kind in kinds {
                let n = self.rounds.get(*kind).copied().unwrap_or(0);
                assert!(n >= least, "{n} {kind} rounds in a month: {:?}", self.rounds);
            }
        }
        // nearly every card with a sentence, and not always the same one
        assert!(self.bare_cards * 20 <= self.cards, "{} of {} cards without a sentence", self.bare_cards, self.cards);
        let shown: usize = self.sentences.values().sum();
        assert!(self.sentences.len() * 5 >= shown * 2, "{} sentences, shown {shown} times", self.sentences.len());
        let most = self.sentences.iter().max_by_key(|(_, times)| **times).unwrap();
        assert!(*most.1 <= 20, "{most:?}");
        // one word in three is something to talk about
        let things = self.new_words.iter().filter(|w| matches!(w.pos.as_deref(), Some("noun" | "adj"))).count();
        assert!(things * 10 >= self.new_words.len() * 3, "{things} nouns and adjectives in {}", self.new_words.len());
        // a tense that opens is asked for
        for (tense, day) in &self.opened {
            assert!(*day > 20 || self.asked.contains_key(tense), "the {tense} opened on day {day}: {:?}", self.asked);
        }
        // what a lesson taught comes back, and is not all there is
        for (lesson, day) in &self.lessons {
            assert!(*day > 20 || (4..=30).contains(&self.grammar), "{lesson} on day {day}: {} questions since", self.grammar);
        }
    }
}

/// Plays a session a day for a month. The player answers 17 questions in 20
/// right, and takes each lesson and opens each tense as soon as they are
/// advised to.
fn play_a_month(app: &TestApp) -> Month {
    let forms = Forms::read(app);
    let state = app.state();
    let mut month = Month::default();
    let mut answered = 0;
    for day in 1..=30 {
        let list = tenses_list(state);
        for tense in list.tenses.iter().filter(|t| !t.open && t.words <= list.words_met) {
            tense_open(state, tense.key.clone(), true).unwrap();
        }
        let open: HashSet<String> = tenses_list(state).tenses.into_iter().filter(|t| t.open).map(|t| t.key).collect();
        for key in &open {
            month.opened.entry(key.clone()).or_insert(day);
        }
        for lesson in lessons_list(state).into_iter().filter(|l| !l.finished && l.readable == l.questions) {
            let start = lesson_start(state, lesson.id.clone()).unwrap();
            for i in 0..start.rounds.len() {
                submit(app, &start, i, i % 5 > 0, 8000, None).unwrap();
            }
            session_finish(state, start.session_id).lesson.unwrap();
            month.lessons.insert(lesson.id, day);
        }
        // as the day begins: every word met, how well it has stuck, and
        // whether it was ever answered right
        let mut met: HashSet<i64> = user(app, deck::card_ids);
        let stuck: HashMap<i64, f64> = user(app, |conn| {
            let mut stmt = conn.prepare("SELECT word_id, stability FROM cards").unwrap();
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            rows.map(|r| r.unwrap()).collect()
        });
        let recognised: HashMap<i64, i64> = user(app, |conn| {
            let mut stmt = conn.prepare("SELECT word_id, COUNT(*) FROM reviews WHERE grade > 1 GROUP BY word_id").unwrap();
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            rows.map(|r| r.unwrap()).collect()
        });
        let start = super::super::session_start(state, SessionKind::Standard, Some(true));
        for (i, round) in start.rounds.iter().enumerate() {
            if let Round::NewWord { word, .. } = round {
                assert!(met.insert(word.word_id), "day {day}: {} is introduced again", word.lemma);
                month.new_words.push(word.clone());
            }
            let grammar = matches!(round, Round::Choice { grammar: Some(_), .. } | Round::Cloze { grammar: Some(_), .. });
            let sentence = match round {
                Round::Choice { prompt, .. } if grammar => Some(prompt.clone()),
                Round::NewPhrase { phrase, example_es, .. } => {
                    let unknown = forms.unknown_in(&phrase.es, &met, &open);
                    assert!(unknown.is_empty(), "day {day}, {} words: {unknown:?} in \"{}\"", met.len(), phrase.es);
                    assert!(month.phrases.insert(phrase.es.clone(), day).is_none(), "day {day}: {} is introduced again", phrase.es);
                    assert!(example_es.is_some(), "no sentence for {}", phrase.es);
                    example_es.clone()
                }
                Round::NewWord { example_es, .. } | Round::ReviewCard { example_es, .. } => {
                    if day > 1 {
                        month.cards += 1;
                        month.bare_cards += usize::from(example_es.is_none());
                    }
                    example_es.clone()
                }
                Round::Build { answer, .. } | Round::ListenType { answer, .. } => Some(answer.clone()),
                Round::Speak { sentence_es, .. } => {
                    // not one with a word that was met today
                    let sure = met.iter().filter(|word| recognised.contains_key(word) || stuck.get(word).is_some_and(|s| *s >= 10.0));
                    let unsure = forms.unknown_in(sentence_es, &sure.copied().collect(), &open);
                    assert!(unsure.is_empty(), "day {day}: say \"{sentence_es}\", with {unsure:?}");
                    Some(sentence_es.clone())
                }
                Round::Cloze { sentence_es, options, answer_index, .. } => {
                    Some(sentence_es.replace("___", &options[*answer_index as usize]))
                }
                Round::Write { sentence_es, answer, .. } => sentence_es.as_ref().map(|es| es.replace("___", answer)),
                _ => None,
            };
            if let Some(sentence) = sentence {
                let unknown = forms.unknown_in(&sentence, &met, &open);
                assert!(unknown.is_empty(), "day {day}, {} words: {unknown:?} in \"{sentence}\"", met.len());
                *month.sentences.entry(sentence).or_default() += 1;
            }

            // the ladder: heard once recognised, written once it has stuck
            let mut kind = serde_json::to_value(round).unwrap()["type"].as_str().unwrap().to_string();
            if grammar {
                assert!(!month.lessons.is_empty(), "day {day}: a question about grammar before any lesson");
                month.grammar += 1;
                kind = "grammar".into();
            }
            if matches!(round, Round::Choice { prompt_lang, .. } if prompt_lang == "en") {
                kind = "recall".into();
            }
            // a phrase is shown, then known for its meaning, then missing
            // from a sentence, on another day
            if let Round::Choice { phrase: Some(phrase), .. } | Round::Cloze { phrase: Some(phrase), .. } = round {
                let shown = month.phrases.get(&phrase.es).unwrap_or_else(|| panic!("day {day}: {} was never shown", phrase.es));
                kind = if matches!(round, Round::Cloze { .. }) { "gap".into() } else { "phrase".into() };
                assert!(kind == "phrase" || *shown < day, "day {day}: a gap for a phrase that is new today");
            }
            for word in quizzed(round) {
                assert!(met.contains(&word), "day {day}: a {kind} for a word never shown");
                let stability = stuck.get(&word).copied().unwrap_or(0.0);
                let ready = match kind.as_str() {
                    "recall" | "listen" | "cloze" => recognised.contains_key(&word) || stability >= 10.0,
                    "article" => recognised.get(&word).is_some_and(|times| *times >= 2) || stability >= 10.0,
                    "build" | "write" | "listen_type" | "conjugation" => stability >= 4.0,
                    "speak" => stability >= 10.0,
                    _ => true,
                };
                assert!(ready, "day {day}: a {kind} for a word that is known for {stability} days");
            }
            if let Round::Conjugation { tense, .. } = round {
                let tense = by_shown(tense).unwrap().key;
                assert!(open.contains(tense), "day {day}: a form of the {tense}");
                *month.asked.entry(tense.into()).or_default() += 1;
            }
            *month.rounds.entry(kind).or_default() += 1;

            answered += 1;
            let right = matches!(round, Round::NewWord { .. } | Round::NewPhrase { .. }) || answered * 7 % 20 >= 3;
            let quality = matches!(round, Round::ReviewCard { .. }).then_some(if right { 3 } else { 1 });
            submit(app, &start, i, right, 8000, quality).unwrap();
        }
        session_finish(state, start.session_id);
        // and a day goes by
        user(app, |conn| {
            conn.execute_batch(&format!(
                "UPDATE cards SET due_ts = due_ts - {DAY}, last_review_ts = last_review_ts - {DAY};
                 UPDATE items SET due_ts = due_ts - {DAY}, last_review_ts = last_review_ts - {DAY};
                 UPDATE reviews SET ts = ts - {DAY};
                 UPDATE events SET ts = ts - {DAY};"
            ))
            .unwrap();
        });
    }
    month
}

/// A voice that is there and says nothing.
fn silent_voice(app_dir: &Path) -> tts::Tts {
    tts::Tts::with_espeak(app_dir, "/bin/true".into())
}

/// A player who said at the start that they know the `n` commonest words.
fn player_who_knows(n: usize) -> TestApp {
    let app = mock_app_speaking(silent_voice);
    let words: Vec<i64> = teachable(&app)[..n].iter().map(|w| w.word_id).collect();
    user(&app, |conn| words.iter().try_for_each(|id| deck::mark_known(conn, *id))).unwrap();
    app
}

#[test]
fn a_month_from_nothing() {
    let month = play_a_month(&mock_app_speaking(silent_voice));
    month.check();
    // three new words a day, and twice as many on the first
    assert_eq!(month.new_words.len(), 93);
    // short sentences, and one tense at a time
    assert!((2.7..4.3).contains(&month.length()), "{:.1} words a sentence", month.length());
    assert_eq!(month.opened["presente"], 1);
    assert!(month.opened.len() == 2 && month.opened["perfecto"] > 20, "{:?}", month.opened);
    assert!(month.lessons.is_empty(), "{:?}", month.lessons);
}

#[test]
fn a_month_from_a_few_hundred_words() {
    let month = play_a_month(&player_who_knows(300));
    month.check();
    assert!((4.0..6.5).contains(&month.length()), "{:.1} words a sentence", month.length());
    assert_eq!(month.lessons["ser-estar"], 1);
}

#[test]
fn a_month_from_two_thousand_words() {
    let month = play_a_month(&player_who_knows(2_000));
    month.check();
    assert_eq!(month.opened.len(), TENSES.len());
    assert_eq!(month.lessons.len(), crate::lessons::all().len());
    assert!(month.length() > 6.2, "{:.1} words a sentence", month.length());
}
