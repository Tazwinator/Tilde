//! What is only for adults: the words that the dictionary marks as vulgar or
//! as a slur, and the sentences and set phrases that have one or are rude in
//! themselves. None is blocked, and none turns up by itself: they are taught,
//! asked about and shown in the sessions for adults (`session::adults`), and
//! nowhere else but where the player looks a word up.
//!
//! What is marked is the word database's to say (`register`). What there is to
//! say about a word is in `adults.txt`:
//!
//! ```text
//! ## cabrón 2 insult            the word, how strong it is (0 for one that is
//!                               no swear word, up to 3), and its groups
//! Un insulto fuerte.            what to know before saying it
//! = A strong insult.
//!
//! ## negrata slur               a slur has no strength
//! Un insulto racista.
//! = A racist insult.
//! ! las personas negras         it always says who it hurts
//! = Black people
//! ```
//!
//! Two words of one group could stand for each other, or nearly, so neither is
//! a wrong answer to the other: "¿Qué ___ es eso?" takes half of them.

use crate::content::ContentDb;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use tilde_core::srt::{tokenize_es, WordMatcher};
use tilde_core::types::{AdultNote, Bilingual, WordCard};

/// What there is to say about a word, and the words it could be taken for.
struct Entry {
    note: AdultNote,
    groups: Vec<&'static str>,
}

static ENTRIES: LazyLock<HashMap<&'static str, Entry>> =
    LazyLock::new(|| parse(include_str!("../adults.txt")).unwrap_or_else(|e| panic!("adults.txt: {e}")));

/// What the card of a word says, if it is only for adults. There is a note on
/// some that aren't, which a build of the dictionary may mark.
pub fn note_on(content: &ContentDb, word: &WordCard) -> Option<AdultNote> {
    note(&word.lemma).filter(|_| content.is_adult(word.word_id)).cloned()
}

/// What to know about a word before saying it, if it is one of these.
pub fn note(lemma: &str) -> Option<&'static AdultNote> {
    ENTRIES.get(lemma).map(|entry| &entry.note)
}

/// Whether it is an insult to a group of people: something to understand and
/// not to practise. It gets its card and is asked for its meaning, and never
/// for more.
pub fn is_slur(lemma: &str) -> bool {
    note(lemma).is_some_and(|note| note.against.is_some())
}

/// Whether one word would do, or nearly, where the other is meant.
pub fn alike(a: &str, b: &str) -> bool {
    match (ENTRIES.get(a), ENTRIES.get(b)) {
        (Some(a), Some(b)) => a.groups.iter().any(|group| b.groups.contains(group)),
        _ => false,
    }
}

/// Whether a text of the player's own is for adults: it has one of the words,
/// or is a set phrase that is.
pub fn is_text(content: &ContentDb, text: &str) -> bool {
    let has_one = tokenize_es(text).iter().any(|token| content.lookup(token).iter().any(|word| content.is_adult(*word)));
    has_one || content.phrase_that_is(text).is_some_and(|phrase| content.is_adult_phrase(phrase))
}

/// The sentences of the dictionary that are for adults: those marked, and
/// those that a marked word is linked to.
pub fn sentences(conn: &Connection) -> rusqlite::Result<HashSet<i64>> {
    marked(conn, "sentences", "SELECT sentence_id FROM sentence_links WHERE word_id")
}

/// The same of the set phrases.
pub fn phrases(conn: &Connection) -> rusqlite::Result<HashSet<i64>> {
    marked(conn, "phrases", "SELECT phrase_id FROM phrase_words WHERE word_id")
}

fn marked(conn: &Connection, table: &str, linked_to: &str) -> rusqlite::Result<HashSet<i64>> {
    let mut sql = format!("{linked_to} IN (SELECT id FROM words WHERE register IS NOT NULL)");
    // a database built before these had marks of their own has none to read
    let has_marks = "SELECT EXISTS(SELECT 1 FROM pragma_table_info(?1) WHERE name = 'register')";
    if conn.query_row(has_marks, [table], |r| r.get(0))? {
        sql += &format!(" UNION SELECT id FROM {table} WHERE register IS NOT NULL");
    }
    conn.prepare(&sql)?.query_map([], |r| r.get(0))?.collect()
}

fn parse(text: &'static str) -> Result<HashMap<&'static str, Entry>, String> {
    let mut entries = HashMap::new();
    let lines = text.lines().enumerate().map(|(i, line)| (i + 1, line.trim()));
    let mut lines = lines.filter(|(_, line)| !line.is_empty() && !line.starts_with("# ")).peekable();
    while let Some((at, line)) = lines.next() {
        let Some(head) = line.strip_prefix("## ") else { return Err(format!("line {at}: \"{line}\" is not where a word starts")) };
        let mut head = head.split_whitespace();
        let (lemma, strength) = (head.next().unwrap_or_default(), head.next().unwrap_or_default());
        let missing = |what: &str| format!("line {at}: \"{lemma}\" has no {what}");
        let mut next = |mark: &str| lines.next_if(|(_, line)| line.starts_with(mark)).map(|(_, line)| line[mark.len()..].trim().to_string());
        let es = next("").filter(|es| !es.starts_with(['=', '!', '#'])).ok_or_else(|| missing("text"))?;
        let en = next("= ").ok_or_else(|| missing("English"))?;
        let against = match next("! ") {
            Some(es) => Some(Bilingual { es, en: next("= ").ok_or_else(|| missing("English of who it hurts"))? }),
            None => None,
        };
        let strength = match (strength, &against) {
            ("slur", Some(_)) => None,
            ("slur", None) => return Err(missing("line that says who it hurts")),
            (strength, None) => Some(strength.parse().ok().filter(|n| *n <= 3).ok_or_else(|| missing("strength from 0 to 3"))?),
            (_, Some(_)) => return Err(format!("line {at}: \"{lemma}\" hurts somebody, so it is a slur")),
        };
        let entry = Entry { note: AdultNote { strength, text: Bilingual { es, en }, against }, groups: head.collect() };
        if entries.insert(lemma, entry).is_some() {
            return Err(format!("line {at}: \"{lemma}\" is there twice"));
        }
    }
    Ok(entries)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> ContentDb {
        ContentDb::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db"))).unwrap()
    }

    #[test]
    fn every_word_that_is_marked_says_what_to_know_about_it() {
        let content = content();
        let mut stmt = content.conn.prepare("SELECT lemma, register FROM words WHERE register IS NOT NULL AND region IS NULL").unwrap();
        let marked: Vec<(String, String)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap().map(Result::unwrap).collect();
        assert!(marked.len() > 30, "{}", marked.len());
        let silent: Vec<_> = marked.iter().filter(|(lemma, _)| note(lemma).is_none()).collect();
        assert!(silent.is_empty(), "not in adults.txt: {silent:?}");
        // the database may say which are slurs, and then the two say the same
        let slurs_marked = marked.iter().any(|(_, register)| register == "slur");
        for (lemma, register) in marked.iter().filter(|_| slurs_marked) {
            assert_eq!(register == "slur", is_slur(lemma), "{lemma}");
        }
    }

    #[test]
    fn a_group_is_of_two_or_more() {
        let mut sizes: HashMap<&str, usize> = HashMap::new();
        ENTRIES.values().flat_map(|entry| &entry.groups).for_each(|group| *sizes.entry(group).or_default() += 1);
        assert!(sizes.len() > 5 && sizes.values().all(|n| *n > 1), "misspelled? {sizes:?}");
        assert!(alike("coño", "hostia") && alike("polla", "verga") && !alike("polla", "gilipollas"));
        assert!(!alike("casa", "casa"), "it says nothing about other words");
        assert!(is_slur("negrata") && !is_slur("cabrón") && !is_slur("casa"));
    }

    #[test]
    fn an_entry_that_is_not_whole_is_told_by_its_line() {
        let error = |text: &'static str| parse(text).err().unwrap_or_default();
        assert_eq!(error("## uno 2 a\nSí.\n= Yes.\n\n## dos slur\nNo.\n= No.\n! ellos\n= them\n"), "");
        assert!(error("# about\n\nuno\n").starts_with("line 3"));
        assert!(error("## uno 2\n= Yes.\n").contains("no text"));
        assert!(error("## uno 2\nSí.\n").contains("no English"));
        assert!(error("## uno 4\nSí.\n= Yes.\n").contains("no strength"));
        assert!(error("## uno slur\nSí.\n= Yes.\n").contains("who it hurts"));
        assert!(error("## uno 3\nSí.\n= Yes.\n! ellos\n= them\n").contains("so it is a slur"));
        assert!(error("## uno 1\nSí.\n= Yes.\n## uno 1\nSí.\n= Yes.\n").contains("twice"));
    }
}
