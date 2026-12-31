//! The topics a player picks ("Temas"): which new words they want first.
//!
//! A topic is a list of words and nothing more. Any number of them can be on,
//! or none; the player takes words out of one, puts others in, and makes
//! their own. All a topic does is to bring its words forward among the new
//! ones (`session::teach`). No card and no answer is ever touched here, so
//! whatever they switch, nothing that they have learned changes.
//!
//! The ones that come with Tilde are in `topics/`, a file each:
//!
//! ```text
//! icon: 🏠
//! es: En casa
//! en: At home
//!
//! # a comment
//! casa hogar piso            words as the dictionary has them, in any order
//! ```

use crate::content::ContentDb;
use crate::db;
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::collections::{BTreeMap, HashMap, HashSet};
use tilde_core::types::{Bilingual, TopicShare, WordCard};

/// The name of a topic's file is its key: it is what is stored, so it never
/// changes. They are shown in this order.
const FILES: [(&str, &str); 14] = [
    ("casa", include_str!("../topics/casa.txt")),
    ("comida", include_str!("../topics/comida.txt")),
    ("familia", include_str!("../topics/familia.txt")),
    ("cotilleo", include_str!("../topics/cotilleo.txt")),
    ("charla", include_str!("../topics/charla.txt")),
    ("sentimientos", include_str!("../topics/sentimientos.txt")),
    ("bares", include_str!("../topics/bares.txt")),
    ("viajes", include_str!("../topics/viajes.txt")),
    ("compras", include_str!("../topics/compras.txt")),
    ("ocio", include_str!("../topics/ocio.txt")),
    ("salud", include_str!("../topics/salud.txt")),
    ("trabajo", include_str!("../topics/trabajo.txt")),
    ("tecnologia", include_str!("../topics/tecnologia.txt")),
    ("naturaleza", include_str!("../topics/naturaleza.txt")),
];

/// The row of `settings` that holds the player's choice.
const SETTING: &str = "topics";

/// How long the name of a topic of their own may be, in characters.
const MOST_CHARS: usize = 30;

/// What the player chose, as it is stored.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
pub struct Choice {
    /// The keys of the topics that are on.
    pub on: Vec<String>,
    /// How many of the new words are from them.
    pub share: TopicShare,
    /// What they changed in a topic, by its key.
    changes: BTreeMap<String, Changes>,
    /// The topics they made.
    own: Vec<OwnTopic>,
}

/// Words by id, which every build of the word database keeps.
#[derive(Debug, Clone, Default, PartialEq, Serialize, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Changes {
    added: Vec<i64>,
    left_out: Vec<i64>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct OwnTopic {
    key: String,
    icon: String,
    name: String,
}

impl Choice {
    pub fn read(conn: &Connection) -> Choice {
        db::get_setting(conn, SETTING).and_then(|json| serde_json::from_str(&json).ok()).unwrap_or_default()
    }

    pub fn save(&self, tx: &Connection) -> rusqlite::Result<()> {
        let json = serde_json::to_string(self).map_err(|e| rusqlite::Error::ToSqlConversionFailure(e.into()))?;
        db::set_setting(tx, SETTING, &json)
    }

    /// Whether there is a topic with this key.
    pub fn has(&self, key: &str) -> bool {
        FILES.iter().any(|(built_in, _)| *built_in == key) || self.own.iter().any(|own| own.key == key)
    }

    pub fn is_own(&self, key: &str) -> bool {
        self.own.iter().any(|own| own.key == key)
    }

    /// Has these topics on, and no others.
    pub fn switch(&mut self, on: Vec<String>, share: TopicShare) {
        let mut seen = HashSet::new();
        self.on = on.into_iter().filter(|key| self.has(key) && seen.insert(key.clone())).collect();
        self.share = share;
    }

    /// Puts a word in a topic, or takes it out.
    pub fn set_word(&mut self, key: &str, word: i64, belongs: bool) {
        let comes_with_it = built_in_words(key).is_some();
        let changes = self.changes.entry(key.into()).or_default();
        changes.added.retain(|id| *id != word);
        changes.left_out.retain(|id| *id != word);
        if belongs {
            changes.added.push(word);
        } else if comes_with_it {
            changes.left_out.push(word);
        }
    }

    /// Makes a topic of the player's own, and gives its key. It is on: they
    /// have just asked for it.
    pub fn create(&mut self, name: &str, icon: &str) -> String {
        let number = |own: &OwnTopic| own.key.strip_prefix("own-")?.parse::<u32>().ok();
        let next = self.own.iter().filter_map(number).max().unwrap_or(0) + 1;
        let key = format!("own-{next}");
        self.own.push(OwnTopic { key: key.clone(), icon: icon.into(), name: name.into() });
        self.on.push(key.clone());
        key
    }

    pub fn rename(&mut self, key: &str, name: &str, icon: &str) {
        for own in self.own.iter_mut().filter(|own| own.key == key) {
            (own.name, own.icon) = (name.into(), icon.into());
        }
    }

    /// Deletes a topic of the player's own.
    pub fn delete(&mut self, key: &str) {
        self.own.retain(|own| own.key != key);
        if !self.has(key) {
            self.on.retain(|on| on != key);
            self.changes.remove(key);
        }
    }
}

/// A topic as the player has it.
#[derive(Debug, Clone)]
pub struct Topic {
    pub key: String,
    pub icon: String,
    pub title: Bilingual,
    /// Whether they made it.
    pub own: bool,
    pub on: bool,
    /// The commonest first.
    pub words: Vec<WordCard>,
    /// The ones they took out.
    pub left_out: Vec<WordCard>,
}

/// The topics that `wanted` picks by key, with their words: the ones that
/// come with Tilde, and then the player's own.
pub fn read(content: &ContentDb, choice: &Choice, wanted: impl Fn(&str) -> bool) -> Vec<Topic> {
    let files: Vec<&(&str, &str)> = FILES.iter().filter(|(key, _)| wanted(key)).collect();
    let lemmas: HashSet<&str> = files.iter().flat_map(|(_, file)| words_of(file)).collect();
    let by_lemma: HashMap<String, WordCard> =
        content.teachable_called(&lemmas).into_iter().map(|word| (word.lemma.clone(), word)).collect();

    let none = Changes::default();
    let topic = |key: &str, icon: &str, title: Bilingual, own: bool, mut words: Vec<WordCard>| {
        let changes = choice.changes.get(key).unwrap_or(&none);
        let mut left_out: Vec<WordCard> = words.extract_if(.., |word| changes.left_out.contains(&word.word_id)).collect();
        for id in &changes.added {
            if !words.iter().any(|word| word.word_id == *id) {
                words.extend(content.word(*id));
            }
        }
        words.sort_by_key(|word| word.rank);
        left_out.sort_by_key(|word| word.rank);
        Topic { key: key.into(), icon: icon.into(), title, own, on: choice.on.iter().any(|on| on == key), words, left_out }
    };
    let built_in = files.into_iter().map(|(key, file)| {
        let head = |name: &str| file.lines().find_map(|line| line.strip_prefix(name)?.strip_prefix(": ")).unwrap_or_default();
        let title = Bilingual { es: head("es").into(), en: head("en").into() };
        topic(key, head("icon"), title, false, words_of(file).filter_map(|lemma| by_lemma.get(lemma).cloned()).collect())
    });
    let own = choice.own.iter().filter(|own| wanted(&own.key)).map(|own| {
        let title = Bilingual { es: own.name.clone(), en: own.name.clone() };
        topic(&own.key, &own.icon, title, true, Vec::new())
    });
    built_in.chain(own).collect()
}

/// The topics that are on, without the words that are only for adults: those
/// are new in the sessions for adults, and a topic brings none forward there.
pub fn on(conn: &Connection, content: &ContentDb) -> (Vec<Topic>, TopicShare) {
    let choice = Choice::read(conn);
    if choice.on.is_empty() {
        return (Vec::new(), choice.share);
    }
    let mut topics = read(content, &choice, |key| choice.on.iter().any(|on| on == key));
    topics.iter_mut().for_each(|topic| topic.words.retain(|word| !content.is_adult(word.word_id)));
    (topics, choice.share)
}

/// The words of a file: whatever is below its head and isn't a comment.
fn words_of(file: &'static str) -> impl Iterator<Item = &'static str> {
    let body = file.split_once("\n\n").map_or("", |(_, body)| body);
    body.lines().filter(|line| !line.starts_with('#')).flat_map(str::split_whitespace)
}

fn built_in_words(key: &str) -> Option<impl Iterator<Item = &'static str>> {
    FILES.iter().find(|(built_in, _)| *built_in == key).map(|(_, file)| words_of(file))
}

/// A name for a topic as it is kept, if there is one.
pub fn tidy_name(typed: &str) -> Option<String> {
    let name = typed.split_whitespace().collect::<Vec<_>>().join(" ");
    let name: String = name.chars().take(MOST_CHARS).collect();
    let name = name.trim_end();
    (!name.is_empty()).then(|| name.to_string())
}

/// How many of `new` new words are to be from the topics: one, two or three
/// in four. A short session has only two or three new words, so `chance`, any
/// number, evens out what doesn't divide. Never all of them for good: no
/// sentence can be read without the commonest words.
pub fn places(share: TopicShare, new: usize, chance: u64) -> usize {
    let in_four = match share {
        TopicShare::Little => 1,
        TopicShare::Half => 2,
        TopicShare::Most => 3,
    };
    (new * in_four + (chance % 4) as usize) / 4
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> ContentDb {
        ContentDb::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db"))).unwrap()
    }

    #[test]
    fn every_topic_has_a_head_and_words_that_can_be_taught() {
        let content = content();
        let all = read(&content, &Choice::default(), |_| true);
        assert_eq!(all.len(), FILES.len());
        for (topic, (key, file)) in all.iter().zip(FILES) {
            assert_eq!(topic.key, key);
            assert!(!topic.icon.is_empty() && !topic.title.es.is_empty() && !topic.title.en.is_empty(), "{key}");
            let listed: Vec<&str> = words_of(file).collect();
            let unknown: Vec<&&str> = listed.iter().filter(|lemma| !topic.words.iter().any(|w| w.lemma == ***lemma)).collect();
            assert!(unknown.is_empty(), "{key}: not words to teach: {unknown:?}");
            let mut once = HashSet::new();
            let twice: Vec<&&str> = listed.iter().filter(|lemma| !once.insert(**lemma)).collect();
            assert!(twice.is_empty(), "{key}: twice: {twice:?}");
            assert!((80..=170).contains(&listed.len()), "{key}: {} words", listed.len());
        }
    }

    #[test]
    fn a_word_goes_in_and_out() {
        let content = content();
        let id = |lemma: &str| content.word_ids_by_lemma(lemma)[0];
        let lemmas = |choice: &Choice, key: &str| {
            let topic = read(&content, choice, |k| k == key).remove(0);
            let names = |words: Vec<WordCard>| words.into_iter().map(|w| w.lemma).collect::<Vec<_>>();
            (names(topic.words), names(topic.left_out))
        };
        let mut choice = Choice::default();
        let (before, _) = lemmas(&choice, "casa");

        choice.set_word("casa", id("fregona"), false);
        choice.set_word("casa", id("murciélago"), true);
        choice.set_word("casa", id("mesa"), true); // it is there already
        let (words, left_out) = lemmas(&choice, "casa");
        assert_eq!(left_out, ["fregona"]);
        assert_eq!(words.len(), before.len());
        assert!(words.contains(&"murciélago".into()) && !words.contains(&"fregona".into()));

        choice.set_word("casa", id("fregona"), true);
        choice.set_word("casa", id("murciélago"), false);
        assert_eq!(lemmas(&choice, "casa").0, before);

        let own = choice.create("Mi perro", "🐶");
        assert_eq!(choice.on, std::slice::from_ref(&own));
        choice.set_word(&own, id("ladrar"), true);
        choice.set_word(&own, id("perro"), true);
        choice.set_word(&own, id("ladrar"), false);
        assert_eq!(lemmas(&choice, &own), (vec!["perro".to_string()], vec![]));
        let second = choice.create("Otro", "⭐");
        assert_ne!(second, own);
        choice.delete(&own);
        choice.delete("casa");
        assert!(!choice.has(&own) && choice.has("casa"));
        assert_eq!(choice.on, [second]);
    }

    #[test]
    fn the_places_come_to_the_share_that_was_chosen() {
        for new in 0..=20 {
            for (share, in_four) in [(TopicShare::Little, 1), (TopicShare::Half, 2), (TopicShare::Most, 3)] {
                let of_four = (0..4).map(|chance| places(share, new, chance));
                assert_eq!(of_four.clone().sum::<usize>(), new * in_four, "{new} {share:?}");
                assert!(of_four.max() <= Some(new));
            }
        }
    }

    #[test]
    fn what_is_stored_can_be_read_by_another_version() {
        let old: Choice = serde_json::from_str(r#"{"on":["casa","gone"],"later":true}"#).unwrap();
        assert_eq!(old.share, TopicShare::Half);
        assert_eq!(read(&content(), &old, |key| old.on.iter().any(|on| on == key)).len(), 1);
    }
}
