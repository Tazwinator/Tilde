//! What the player can do by now: the words that have stuck, the sentences
//! they can read with them, and the everyday situations they have the words
//! for.
//!
//! All of it is read off the answers, and claims no more than they show. A
//! word has stuck once it was right on one day and right again on a later
//! one, with no miss since. A word that was only said to be known, or that
//! the placement quiz made likely, is `WordState::Assumed` and never counted
//! among those.
//!
//! The situations are in `situations.txt`, in the order in which a player who
//! starts from nothing meets their words:
//!
//! ```text
//! ## agua                       its name
//! pedir agua                    what it is, after "tienes las palabras para"
//! = ask for water
//! tense: pretérito              the verb tense it takes, if not the present
//! ? Agua, por favor.            a sentence of the word database
//! = Water, please.
//! @ 2097500 Shishir             its number on Tatoeba, and who wrote it
//! ```

use crate::content::ContentDb;
use crate::reading::Reader;
use crate::tenses::{self, Tense, TenseSet};
use crate::{day, deck, gifts, session};
use rusqlite::Connection;
use std::cmp::Reverse;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use tilde_core::types::{Bilingual, Lasted, Progress, ReadNow, SituationWord, StuckWord, WordState};

/// How long words have stuck, in days, for those that have to be counted: a
/// week, a month, three months, a year.
const TIMES: [i64; 4] = [7, 30, 90, 365];

/// How many sentences to offer, to go from one to the next.
const SENTENCES: usize = 6;

/// How many words to name of those that were right for the first time.
const FRESH: usize = 8;

// --- what the answers say of a word ---

/// A word whose last answer was right, and what the answers since its last
/// miss say. The moments are Unix seconds.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Held {
    /// When it was first asked for.
    pub met: i64,
    /// The last answer.
    pub last: i64,
    /// The first right answer on a later day than the first one: from then
    /// on it has stuck.
    pub stuck: Option<i64>,
    /// How many days there are between the first right answer and the last.
    pub days: i64,
}

impl Held {
    /// What a word's answers come to, the oldest first: when, and whether it
    /// was right. `None` if the last one was wrong, or there is none.
    fn of(answers: &[(i64, bool)]) -> Option<Held> {
        let (met, _) = *answers.first()?;
        let run = &answers[answers.iter().rposition(|(_, right)| !right).map_or(0, |miss| miss + 1)..];
        let ((first, _), (last, _)) = (*run.first()?, *run.last()?);
        let days_later = |ts: i64| day::from_to(first as f64, ts as f64);
        Some(Held { met, last, stuck: run.iter().map(|(ts, _)| *ts).find(|ts| days_later(*ts) > 0), days: days_later(last) })
    }
}

/// Every word whose last answer was right. One the player has started over
/// with counts from then on: its card says how many answers that is.
fn held(user: &Connection, live: &HashSet<i64>) -> HashMap<i64, Held> {
    let mut answers: HashMap<i64, (usize, Vec<(i64, bool)>)> = HashMap::new();
    let read = user
        .prepare("SELECT r.word_id, r.ts, r.grade > 1, c.reps FROM reviews r JOIN cards c ON c.word_id = r.word_id ORDER BY r.ts, r.id")
        .and_then(|mut stmt| {
            let mut rows = stmt.query([])?;
            while let Some(r) = rows.next()? {
                let of_word = answers.entry(r.get(0)?).or_insert((r.get::<_, i64>(3)?.max(0) as usize, Vec::new()));
                of_word.1.push((r.get(1)?, r.get(2)?));
            }
            Ok(())
        });
    if let Err(e) = read {
        eprintln!("could not read the answers: {e}");
    }
    let since_reset = |(reps, all): (usize, Vec<(i64, bool)>)| Held::of(&all[all.len().saturating_sub(reps)..]);
    answers.into_iter().filter(|(word, _)| live.contains(word)).filter_map(|(word, a)| Some((word, since_reset(a)?))).collect()
}

/// The words that count as known without the answers to show it: marked as
/// known, by the player or after the placement quiz, and not missed since. One
/// they typed in later themselves ("Mis palabras") is one they want to be shown.
fn assumed(user: &Connection, live: &HashSet<i64>, held: &HashMap<i64, Held>) -> HashSet<i64> {
    // a card that was never missed since it was made has had no lapse
    let typed_in = "SELECT word_id FROM own WHERE word_id IS NOT NULL AND added_ts > cards.last_review_ts";
    user.prepare(&format!("SELECT word_id FROM cards WHERE {} AND lapses = 0 AND word_id NOT IN ({typed_in})", deck::KNOWN))
        .and_then(|mut stmt| stmt.query_map([], |r| r.get(0))?.collect::<rusqlite::Result<Vec<i64>>>())
        .unwrap_or_default()
        .into_iter()
        .filter(|word| live.contains(word) && held.get(word).is_none_or(|h| h.stuck.is_none()))
        .collect()
}

/// What one player has.
struct Has {
    held: HashMap<i64, Held>,
    assumed: HashSet<i64>,
    open: TenseSet,
}

impl Has {
    fn read(user: &Connection, content: &ContentDb) -> Has {
        let live = content.word_ids();
        let held = held(user, live);
        Has { assumed: assumed(user, live, &held), held, open: tenses::open(user) }
    }

    fn state(&self, word: i64) -> WordState {
        match self.held.get(&word) {
            Some(Held { stuck: Some(_), .. }) => WordState::Stuck,
            _ if self.assumed.contains(&word) => WordState::Assumed,
            Some(_) => WordState::Fresh,
            None => WordState::Missing,
        }
    }

    /// The words to count on: those that have stuck, and those assumed.
    fn counted(&self) -> HashSet<i64> {
        let stuck = self.held.iter().filter(|(_, h)| h.stuck.is_some()).map(|(word, _)| *word);
        stuck.chain(self.assumed.iter().copied()).collect()
    }

    fn stuck(&self) -> impl Iterator<Item = (i64, &Held, i64)> {
        self.held.iter().filter_map(|(word, h)| Some((*word, h, h.stuck?)))
    }
}

// --- the situations ---

pub struct Situation {
    pub id: String,
    pub title: Bilingual,
    /// The tense it takes, if that isn't the present.
    pub tense: Option<&'static Tense>,
    pub sentences: Vec<Sentence>,
}

pub struct Sentence {
    pub text: Bilingual,
    /// Its number on Tatoeba, and who wrote it there.
    pub number: i64,
    pub author: String,
}

impl Situation {
    /// The tenses its sentences are read with.
    fn tenses(&self) -> TenseSet {
        TenseSet::of("presente").with(self.tense.map_or(TenseSet::NONE, |tense| TenseSet::of(tense.key)))
    }
}

/// Every situation, in the order of the file.
pub fn situations() -> &'static [Situation] {
    static SITUATIONS: LazyLock<Vec<Situation>> =
        LazyLock::new(|| parse(include_str!("../situations.txt")).unwrap_or_else(|e| panic!("situations.txt: {e}")));
    &SITUATIONS
}

/// Who wrote their sentences, each once.
fn authors() -> Vec<String> {
    let mut authors: Vec<String> = situations().iter().flat_map(|s| &s.sentences).map(|s| s.author.clone()).collect();
    authors.sort_by_key(|author| author.to_lowercase());
    authors.dedup();
    authors
}

/// The words each takes, for this player, and what is known of them.
fn standing(content: &ContentDb, has: &Has) -> Vec<tilde_core::types::Situation> {
    let index = content.reading();
    let counted = has.counted();
    let numbers = situations().iter().flat_map(|s| &s.sentences).map(|s| s.number);
    let ids = content.by_tatoeba_number(numbers);
    let of = |situation: &'static Situation| {
        let mut words: Vec<i64> = Vec::new();
        for id in situation.sentences.iter().filter_map(|s| ids.get(&s.number)) {
            words.extend(index.words_of(*id, &counted, situation.tenses()));
        }
        let mut seen = HashSet::new();
        words.retain(|word| seen.insert(*word));
        let closed_tense = situation.tense.filter(|tense| !has.open.has(tense)).map(|tense| tense.key.to_string());
        let mine = !words.is_empty() && closed_tense.is_none() && words.iter().all(|word| counted.contains(word));
        let since = words.iter().filter_map(|word| has.held.get(word)?.stuck).max().filter(|_| mine);
        let words = words.into_iter().filter_map(|id| content.word(id));
        tilde_core::types::Situation {
            id: situation.id.clone(),
            title: situation.title.clone(),
            sentences: situation.sentences.iter().map(|s| s.text.clone()).collect(),
            words: words.map(|w| SituationWord { word_id: w.word_id, state: has.state(w.word_id), lemma: w.lemma }).collect(),
            closed_tense,
            mine,
            since,
        }
    };
    situations().iter().map(of).collect()
}

// --- what the screens show ---

/// Some sentences the player can read now, each with a different word that
/// they got right not long ago: the ones that have stuck before the others,
/// the newest of them first. One who hasn't answered anything yet gets
/// sentences of the words they knew before.
fn sentences(content: &ContentDb, has: &Has) -> Vec<ReadNow> {
    let index = content.reading();
    let known: HashSet<i64> = has.held.keys().chain(&has.assumed).copied().collect();
    let reader = Reader::new(&index, known, has.open);
    let mut newest: Vec<(i64, &Held)> = has.held.iter().map(|(word, h)| (*word, h)).collect();
    newest.sort_by_key(|(word, h)| Reverse((h.stuck, h.last, *word)));
    let newest = newest.into_iter().map(|(word, held)| (word, Some(held)));
    let assumed = session::shuffle(has.assumed.iter().copied().filter(|word| !has.held.contains_key(word)).collect());
    let mut shown = HashSet::new();
    let mut found = Vec::new();
    for (word, held) in newest.chain(assumed.into_iter().map(|word| (word, None))) {
        let readable = session::by_length(reader.examples(word), session::longest_sentence(reader.met()));
        let Some(sentence) = readable.into_iter().find(|s| !shown.contains(&s.sentence_id)) else { continue };
        shown.insert(sentence.sentence_id);
        let Some((es, en)) = content.sentence(sentence.sentence_id) else { continue };
        let lemma = held.and_then(|_| content.word(word)).map(|w| w.lemma);
        found.push(ReadNow { es, en, word: lemma, met_days_ago: held.map(|h| day::since(h.met as f64)) });
        if found.len() == SENTENCES {
            break;
        }
    }
    found
}

/// All of it, for a player who has reached this level.
pub fn progress(user: &Connection, content: &ContentDb, level: i32) -> Progress {
    let has = Has::read(user, content);
    let mut fresh: Vec<(i64, i64)> = has.held.iter().filter(|(_, h)| h.stuck.is_none()).map(|(word, h)| (h.last, *word)).collect();
    fresh.sort_unstable_by_key(|newest| Reverse(*newest));
    let lasting = |days: i64| Lasted { days, words: has.stuck().filter(|(_, h, _)| h.days >= days).count() as i64 };
    Progress {
        right: has.held.len() as i64,
        stuck: has.stuck().count() as i64,
        lasted: TIMES.into_iter().map(lasting).filter(|lasted| lasted.words > 0).collect(),
        fresh: fresh.into_iter().take(FRESH).filter_map(|(_, word)| content.word(word)).map(|w| w.lemma).collect(),
        sentences: sentences(content, &has),
        situations: standing(content, &has),
        gifts: gifts::up_to(level).len() as i64,
        next_gift: gifts::of_level(level + 1).map(|gift| gift.level),
        authors: authors(),
    }
}

/// Every word that has stuck, the longest first, and of those that have for
/// as long the commonest.
pub fn stuck_words(user: &Connection, content: &ContentDb) -> Vec<StuckWord> {
    let held = held(user, content.word_ids());
    let stuck = held.into_iter().filter(|(_, h)| h.stuck.is_some());
    let mut words: Vec<_> = stuck.filter_map(|(word, h)| Some((h.days, content.word(word)?))).collect();
    words.sort_by_key(|(days, w)| (Reverse(*days), w.rank));
    words.into_iter().map(|(days, w)| StuckWord { word_id: w.word_id, lemma: w.lemma, days }).collect()
}

/// What has stuck since that moment: the words, and the situations that the
/// player has all the words for because of them.
pub fn stuck_since(user: &Connection, content: &ContentDb, ts: i64) -> (Vec<String>, Vec<Bilingual>) {
    let has = Has::read(user, content);
    let mut words: Vec<(i64, i64)> = has.stuck().filter(|(_, _, stuck)| *stuck >= ts).map(|(word, _, stuck)| (stuck, word)).collect();
    if words.is_empty() {
        return Default::default();
    }
    words.sort_unstable();
    let new = standing(content, &has).into_iter().filter(|s| s.since.is_some_and(|since| since >= ts));
    (words.into_iter().filter_map(|(_, word)| content.word(word)).map(|w| w.lemma).collect(), new.map(|s| s.title).collect())
}

// --- the file ---

fn parse(text: &str) -> Result<Vec<Situation>, String> {
    let mut all: Vec<Situation> = Vec::new();
    let lines = text.lines().enumerate().map(|(i, line)| (i + 1, line.trim()));
    let mut lines = lines.filter(|(_, line)| !line.is_empty() && !line.starts_with("# ")).peekable();
    while let Some((at, line)) = lines.next() {
        // what comes on the next line, after `mark`
        let mut next = |mark: &str, what: &str| match lines.next_if(|(_, line)| line.starts_with(mark)) {
            Some((_, line)) => Ok(line[mark.len()..].trim().to_string()),
            None => Err(format!("line {at}: {what} is missing below it")),
        };
        if let Some(id) = line.strip_prefix("## ") {
            let title = Bilingual { es: next("", "what it is")?, en: next("= ", "the English")? };
            let tense = match next("tense: ", "") {
                Ok(key) => Some(tenses::by_key(&key).ok_or_else(|| format!("line {at}: \"{key}\" is no tense"))?),
                Err(_) => None,
            };
            all.push(Situation { id: id.into(), title, tense, sentences: Vec::new() });
        } else if let Some(es) = line.strip_prefix("? ") {
            let text = Bilingual { es: es.into(), en: next("= ", "the English")? };
            let from = next("@ ", "where it is from")?;
            let from = from.split_once(' ').and_then(|(number, author)| Some((number.parse().ok()?, author.to_string())));
            let (number, author) = from.ok_or_else(|| format!("line {at}: its number and author are not \"@ 123 name\""))?;
            let situation = all.last_mut().ok_or_else(|| format!("line {at}: a sentence before the first situation"))?;
            situation.sentences.push(Sentence { text, number, author });
        } else {
            return Err(format!("line {at}: \"{line}\" is not understood"));
        }
    }
    Ok(all)
}

#[cfg(test)]
mod tests {
    use super::*;

    const DAY: i64 = 86_400;

    /// What the answers of these days come to, 1 for a right one. They were
    /// given at noon.
    fn of(answers: &[(i64, i64)]) -> Option<(Option<i64>, i64)> {
        let noon = day::today() as i64 + 8 * 3600 - 1_000 * DAY;
        let answers: Vec<(i64, bool)> = answers.iter().map(|(day, right)| (noon + day * DAY, *right == 1)).collect();
        Held::of(&answers).map(|h| (h.stuck.map(|ts| day::from_to(noon as f64, ts as f64)), h.days))
    }

    #[test]
    fn a_word_has_stuck_when_it_is_right_again_on_a_later_day() {
        assert_eq!(of(&[]), None);
        assert_eq!(of(&[(0, 1)]), Some((None, 0)));
        // however often, a day is a day
        assert_eq!(of(&[(0, 1), (0, 1), (0, 1)]), Some((None, 0)));
        assert_eq!(of(&[(0, 1), (0, 1), (2, 1)]), Some((Some(2), 2)));
        assert_eq!(of(&[(0, 1), (2, 1), (9, 1), (40, 1)]), Some((Some(2), 40)));
    }

    #[test]
    fn a_miss_starts_the_count_again() {
        assert_eq!(of(&[(0, 1), (2, 1), (9, 0)]), None);
        // right after it was shown again is not right on another day
        assert_eq!(of(&[(0, 1), (2, 1), (9, 0), (9, 1)]), Some((None, 0)));
        assert_eq!(of(&[(0, 1), (2, 1), (9, 0), (9, 1), (10, 1)]), Some((Some(10), 1)));
        // and what was missed first is as good as any, once it is right
        assert_eq!(of(&[(0, 0), (1, 1), (9, 1)]), Some((Some(9), 8)));
    }

    #[test]
    fn a_situation_that_is_not_whole_is_told_by_its_line() {
        let whole = "# about\n\n## uno\ndecir uno\n= say one\ntense: futuro\n? Un uno.\n= A one.\n@ 7 ana maría\n";
        let read = parse(whole).unwrap().remove(0);
        assert_eq!((read.title.en.as_str(), read.tense.unwrap().key), ("say one", "futuro"));
        assert_eq!((read.sentences[0].number, read.sentences[0].author.as_str()), (7, "ana maría"));
        for (from, to, error) in [
            ("## uno\n", "", "line 3: \"decir uno\""),
            ("= say one\n", "", "line 3: the English"),
            ("futuro", "mañana", "\"mañana\" is no tense"),
            ("@ 7 ana maría\n", "", "line 7: where it is from"),
            ("@ 7", "@ siete", "line 7: its number"),
        ] {
            let said = parse(&whole.replace(from, to)).err().unwrap();
            assert!(said.contains(error), "{from:?}: {said}");
        }
    }
}
