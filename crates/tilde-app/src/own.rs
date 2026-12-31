//! What the player heard somewhere and typed in ("Mis palabras"): a word of
//! the dictionary, or a text of their own with the meaning they give it.
//!
//! The `own` table only says that it is theirs and since when. How well they
//! know it is kept where the sessions look: a word has its card in `cards`,
//! and a text one in `items`, under the kind and the key that a set phrase
//! has, since that is what most of them are.

use crate::content::{ContentDb, FORM_OF, MEANS_SO, STARTS_SO};
use crate::deck::{self, Card, Subject};
use crate::{adults, phrases, session};
use rusqlite::{Connection, OptionalExtension};
use std::collections::HashSet;
use tilde_core::srt::{match_sentence, nfc, sentence_key, strip_accents, tokenize_es, WordMatcher};
use tilde_core::types::{OwnState, Phrase, WordCard};

/// How long a text may be, in characters. It is something somebody said, to
/// be remembered whole.
pub const MOST_CHARS: usize = 120;

#[derive(Debug, Clone, PartialEq)]
pub struct Own {
    pub id: i64,
    /// The word of the dictionary that it is, if it is one.
    pub word_id: Option<i64>,
    pub es: String,
    pub en: Option<String>,
    pub added_ts: f64,
}

impl Own {
    pub fn subject(&self) -> Subject {
        match self.word_id {
            Some(word_id) => Subject::Word(word_id),
            None => session::phrases::subject(&self.es),
        }
    }

    /// Whether it is only for adults: see `crate::adults`.
    pub fn is_adult(&self, content: &ContentDb) -> bool {
        self.word_id.map_or_else(|| adults::is_text(content, &self.es), |word| content.is_adult(word))
    }

    pub fn state(&self, card: Option<&Card>) -> OwnState {
        if self.word_id.is_none() && self.en.is_none() {
            return OwnState::NoMeaning;
        }
        match card {
            // Not asked about since it was typed in. That goes for a word they
            // knew too: they typed it in to see it.
            Some(card) if card.last_review_ts.is_some_and(|asked| asked >= self.added_ts) => {
                if card.is_known() { OwnState::Known } else { OwnState::Learning }
            }
            _ => OwnState::Waiting,
        }
    }
}

const COLUMNS: &str = "id, word_id, es, en, added_ts";

fn from_row(r: &rusqlite::Row) -> rusqlite::Result<Own> {
    Ok(Own { id: r.get(0)?, word_id: r.get(1)?, es: r.get(2)?, en: r.get(3)?, added_ts: r.get(4)? })
}

/// Everything the player typed in, the latest first.
pub fn list(conn: &Connection) -> Vec<Own> {
    conn.prepare(&format!("SELECT {COLUMNS} FROM own ORDER BY added_ts DESC, id DESC"))
        .and_then(|mut stmt| stmt.query_map([], from_row)?.collect())
        .unwrap_or_default()
}

pub fn get(conn: &Connection, id: i64) -> rusqlite::Result<Option<Own>> {
    conn.query_row(&format!("SELECT {COLUMNS} FROM own WHERE id = ?1"), [id], from_row).optional()
}

pub fn has_word(conn: &Connection, word_id: i64) -> bool {
    conn.query_row("SELECT EXISTS(SELECT 1 FROM own WHERE word_id = ?1)", [word_id], |r| r.get(0)).unwrap_or(false)
}

/// What the player typed in, as a session starts.
#[derive(Debug, Default)]
pub struct Mine {
    /// What they are still to be shown, in the order to do it: the one typed
    /// in last, which they have in mind, and then the ones that have waited
    /// longest.
    pub waiting: Vec<Own>,
    /// The texts of their own that they have been asked about, with their
    /// cards. Not those that the dictionary has as set phrases: they are
    /// asked about with the others.
    pub texts: Vec<(Own, Card)>,
}

impl Mine {
    /// What is only for adults, or everything else: each has its own
    /// sessions (see `crate::adults`).
    pub fn read(conn: &Connection, content: &ContentDb, for_adults: bool) -> Mine {
        let mut all = list(conn);
        // a word that has left the dictionary may come back with its next build
        all.retain(|own| own.word_id.is_none_or(|word| content.has_word(word)) && own.is_adult(content) == for_adults);
        if all.is_empty() {
            return Mine::default();
        }
        let set: HashSet<String> = content.every_phrase().into_iter().map(|p| p.es).filter(|es| phrases::is_asked(es)).collect();
        let mut mine = Mine::default();
        for own in all {
            let card = deck::load(conn, &own.subject()).unwrap_or_default();
            match (own.state(card.as_ref()), card) {
                (OwnState::NoMeaning, _) => {}
                (OwnState::Waiting, _) => mine.waiting.push(own),
                (_, Some(card)) if own.word_id.is_none() && !set.contains(&own.es) => mine.texts.push((own, card)),
                _ => {}
            }
        }
        if let Some((_last, others)) = mine.waiting.split_first_mut() {
            others.reverse();
        }
        mine
    }

    pub fn waits_word(&self, word_id: i64) -> bool {
        self.waiting.iter().any(|own| own.word_id == Some(word_id))
    }

    pub fn waits_text(&self, es: &str) -> bool {
        self.waiting.iter().any(|own| own.word_id.is_none() && own.es == es)
    }

    /// The texts that are due, those that are due longest first.
    pub fn due(&self) -> Vec<&Own> {
        let mut due: Vec<&(Own, Card)> = self.texts.iter().filter(|(_, card)| card.is_due()).collect();
        due.sort_by(|(_, a), (_, b)| a.due_ts.total_cmp(&b.due_ts));
        due.into_iter().map(|(own, _)| own).collect()
    }
}

/// Puts a word of the dictionary on the player's list, and in their deck. One
/// that is there already is shown to them again as if it were new. `heard`:
/// what they typed, if it isn't the word itself.
pub fn add_word(tx: &Connection, word: &WordCard, heard: Option<&str>) -> rusqlite::Result<i64> {
    tx.execute(
        "INSERT INTO own(word_id, es, added_ts) VALUES (?1, COALESCE(?2, ?3), ?4)
         ON CONFLICT(word_id) DO UPDATE SET es = COALESCE(?2, es), added_ts = ?4",
        rusqlite::params![word.word_id, heard, word.lemma, deck::now()],
    )?;
    deck::introduce(tx, word.word_id)?;
    tx.query_row("SELECT id FROM own WHERE word_id = ?1", [word.word_id], |r| r.get(0))
}

/// The player's own text that says this, however it was written.
pub fn text_like(conn: &Connection, es: &str) -> Option<Own> {
    let key = sentence_key(es);
    list(conn).into_iter().find(|own| own.word_id.is_none() && sentence_key(&own.es) == key)
}

/// Puts a text on the player's list. One that is there already is shown to
/// them again, with its new meaning if there is one.
pub fn add_text(tx: &Connection, es: &str, en: Option<&str>) -> rusqlite::Result<i64> {
    if let Some(there) = text_like(tx, es) {
        tx.execute(
            "UPDATE own SET en = COALESCE(?2, en), added_ts = ?3 WHERE id = ?1",
            rusqlite::params![there.id, en, deck::now()],
        )?;
        return Ok(there.id);
    }
    tx.execute("INSERT INTO own(es, en, added_ts) VALUES (?1, ?2, ?3)", rusqlite::params![es, en, deck::now()])?;
    Ok(tx.last_insert_rowid())
}

/// Corrects a text, or what it means. What the player knows of it stays.
pub fn edit_text(tx: &Connection, own: &Own, es: &str, en: Option<&str>) -> rusqlite::Result<()> {
    if own.es != es {
        deck::rename(tx, &own.subject(), es)?;
    }
    tx.execute("UPDATE own SET es = ?2, en = ?3 WHERE id = ?1", rusqlite::params![own.id, es, en])?;
    Ok(())
}

/// Takes it off the list. Its card goes too if nothing was ever answered on
/// it; what was learned stays.
pub fn remove(tx: &Connection, own: &Own) -> rusqlite::Result<()> {
    tx.execute("DELETE FROM own WHERE id = ?1", [own.id])?;
    let card = deck::load(tx, &own.subject())?;
    if card.is_some_and(|card| card.last_review_ts.is_none()) {
        deck::reset(tx, own.subject())?;
    }
    Ok(())
}

/// The set phrases that a text has in it, longest first: "echar de menos", of
/// "te echo de menos".
fn phrases_in(content: &ContentDb, text: &str) -> Vec<Phrase> {
    let plain = |text: &str| tokenize_es(text).iter().map(|token| strip_accents(token)).collect::<Vec<_>>();
    let said = tokenize_es(text);
    let said_plain = plain(text);
    let starts_with = |at: usize, first: &str| {
        said_plain[at] == strip_accents(first)
            // a verb, in any of its forms, and with or without its "se"
            || content.lookup(&said[at]).iter().filter_map(|id| content.word(*id)).any(|word| {
                word.pos.as_deref() == Some("verb") && first.strip_suffix("se").unwrap_or(first) == word.lemma
            })
    };
    let mut found: Vec<Phrase> = content.every_phrase();
    found.retain(|phrase| {
        let Some((first, rest)) = phrase.es.split_once(' ') else { return false };
        let rest = plain(rest);
        (0..said.len()).any(|at| said_plain[at + 1..].starts_with(&rest) && starts_with(at, first))
    });
    found.sort_by_key(|phrase| std::cmp::Reverse(phrase.es.len()));
    found
}

/// The dictionary's set phrase that says this, however it was written.
pub fn set_phrase(content: &ContentDb, es: &str) -> Option<Phrase> {
    let key = sentence_key(es);
    content.every_phrase().into_iter().find(|phrase| sentence_key(&phrase.es) == key)
}

/// What was typed, as it is kept: without the spaces, quotes and full stops
/// that came with it, and no longer than it may be.
pub fn tidy(typed: &str) -> String {
    let around = |c: char| c.is_whitespace() || "\"'«»“”‘’.,;:-–—".contains(c);
    let text = nfc(typed).split_whitespace().collect::<Vec<_>>().join(" ");
    let text: String = text.trim_matches(around).chars().take(MOST_CHARS).collect();
    let mut text = text.trim_end().to_string();
    // "¡nevera!" is the word "nevera"; "¡Qué guay!" is said like that
    if !text.contains(' ') {
        text = text.trim_matches(|c: char| !c.is_alphanumeric()).to_string();
    }
    text
}

/// What the dictionary makes of a text.
#[derive(Debug, Default)]
pub struct Found {
    pub words: Vec<WordCard>,
    /// See `OwnLookup`.
    pub exact: bool,
    pub phrases: Vec<Phrase>,
    pub parts: Vec<WordCard>,
    pub meaning: Option<String>,
}

/// The most words to offer for what was typed.
const MOST_WORDS: usize = 6;

/// Looks up what the player typed, which may be the word, a form of it, how it
/// sounded to them, or what it means.
pub fn look_up(content: &ContentDb, text: &str) -> Found {
    let tokens: Vec<&str> = text.split(' ').collect();
    match tokens.as_slice() {
        [] | [""] => Found::default(),
        [word] => one_word(content, word),
        [article, noun] if ["el", "la", "los", "las", "un", "una"].contains(&article.to_lowercase().as_str()) => {
            let mut found = one_word(content, noun);
            // "la nevera" is the noun; "la vi" isn't "vi"
            let is_noun = |word: &WordCard| word.article.is_some();
            if found.exact && found.words.iter().any(is_noun) {
                found.words.retain(is_noun);
                return found;
            }
            several_words(content, text)
        }
        _ => several_words(content, text),
    }
}

fn one_word(content: &ContentDb, word: &str) -> Found {
    let hits = content.search_by_tier(word, 60);
    let of_tier = |from: u8, to: u8, most: usize| {
        hits.iter().filter(move |(tier, _)| (from..=to).contains(tier)).take(most).map(|(_, word)| word.clone())
    };
    let mut words: Vec<WordCard> = of_tier(0, FORM_OF, 4).chain(of_tier(MEANS_SO, MEANS_SO, 4)).take(MOST_WORDS).collect();
    let exact = !words.is_empty();
    let alike = content.sounds_like(word, MOST_WORDS);
    if exact {
        // They may have heard another that sounds just the same. Not for
        // "a", which sounds like "ah" and "ha".
        let same = alike.into_iter().filter(|(off, _)| *off == 0 && word.chars().count() > 2);
        words.extend(same.map(|(_, word)| word).take(2));
    } else {
        let (same, near): (Vec<_>, Vec<_>) = alike.into_iter().partition(|(off, _)| *off == 0);
        // with one that sounds just so, the others are far-fetched
        let near_enough = if same.is_empty() { MOST_WORDS } else { 2 };
        words.extend(same.into_iter().map(|(_, word)| word));
        words.extend(of_tier(STARTS_SO, STARTS_SO, 3));
        words.extend(near.into_iter().map(|(_, word)| word).take(near_enough));
    }
    let mut seen = HashSet::new();
    words.retain(|word| seen.insert(word.word_id));
    words.truncate(MOST_WORDS);
    Found { words, exact, ..Found::default() }
}

fn several_words(content: &ContentDb, text: &str) -> Found {
    // "to miss", "of course": what it means may have been typed
    let hits = content.search_by_tier(text, 20).into_iter().filter(|(tier, _)| *tier <= FORM_OF || *tier == MEANS_SO);
    let words: Vec<WordCard> = hits.take(4).map(|(_, word)| word).collect();
    let mut phrases = content.search_phrases(text, 3);
    for phrase in phrases_in(content, text) {
        if phrases.len() < 3 && !phrases.iter().any(|p| p.id == phrase.id) {
            phrases.push(phrase);
        }
    }
    let key = sentence_key(text);
    let same = phrases.iter().find(|p| sentence_key(&p.es) == key);
    let meaning = same.map(|p| p.gloss_en.clone()).or_else(|| content.sentence_that_says(text).map(|(_, en)| en));
    let said = match_sentence(text, content);
    let mut seen = HashSet::new();
    let parts = if said.coverage >= 0.5 {
        let ids = said.words.into_iter().flat_map(|word| word.word_ids).filter(|id| seen.insert(*id));
        ids.filter_map(|id| content.word(id)).collect()
    } else {
        Vec::new()
    };
    Found { exact: !words.is_empty(), words, phrases, parts, meaning }
}
