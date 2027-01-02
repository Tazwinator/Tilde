//! Read-only access to the bundled content database.

use crate::adults;
use crate::ear;
use crate::reading::ReadingIndex;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use std::sync::{Arc, OnceLock};
use tilde_core::CONTENT_VERSION;
use tilde_core::types::{ConjRow, Phrase, SynonymGroup, WordCard, WordLink};

pub struct ContentDb {
    pub conn: Connection,
    ids: HashSet<i64>,
    /// The words that are only for adults: in no list but theirs.
    adult_ids: HashSet<i64>,
    /// The sentences and the set phrases that are, read when first asked for.
    adult_texts: OnceLock<[HashSet<i64>; 2]>,
    /// Shared with the thread that `warm_up` starts.
    reading: Arc<OnceLock<Arc<ReadingIndex>>>,
}

/// A word that may be taught in any session: it has a meaning to show, and is
/// neither for adults only nor used only outside Spain. Every query that picks
/// words to introduce, to place by or to offer as a wrong answer goes through
/// this, so they can't disagree about which words those are.
const TEACHABLE: &str = "(gloss_en IS NOT NULL AND register IS NULL AND region IS NULL)";

/// The same of the words that only the sessions for adults teach.
const TEACHABLE_TO_ADULTS: &str = "(gloss_en IS NOT NULL AND register IS NOT NULL AND region IS NULL)";

/// What `word_from_row` reads, in its order. Opening a database reads these
/// too, so one built before a column existed is refused there, not in the
/// middle of a session.
const WORD: &str = "id, lemma, pos, rank, gloss_en, gloss_es, article, gender, ipa";

/// An example sentence for a word.
pub struct Example {
    pub id: i64,
    pub es: String,
    pub en: Option<String>,
    /// The word as the sentence has it ("comió" for "comer"), in lowercase:
    /// the token the pipeline linked the sentence to the word by.
    pub form: String,
    /// Whose it is: see `credit`.
    pub credit: Option<String>,
}

impl ContentDb {
    /// Opens the bundled DB as immutable: installed resources live in read-only
    /// directories, where SQLite can't create the -shm file a WAL-mode database
    /// (as built by older pipelines) needs even for reads.
    pub fn open(path: &std::path::Path) -> Result<ContentDb, String> {
        let wrong = |e: String| format!("{}: {e}", path.display());
        let conn = open_immutable(path).map_err(|e| wrong(e.to_string()))?;
        // opening is lazy; read something so that what is no database at all,
        // or was built for another Tilde, fails here and says so, and not in
        // the middle of a session
        conn.query_row(&format!("SELECT {WORD} FROM words LIMIT 1"), [], |_| Ok(())).map_err(|e| wrong(e.to_string()))?;
        let version = conn
            .query_row("SELECT value FROM meta WHERE key = 'version'", [], |r| r.get::<_, String>(0))
            .map_err(|e| wrong(e.to_string()))?;
        if version != CONTENT_VERSION {
            return Err(wrong(format!("es la versión {version} del diccionario, y este Tilde necesita la {CONTENT_VERSION}")));
        }
        undamaged(path, &conn).map_err(wrong)?;
        ContentDb::over(conn).map_err(|e| wrong(e.to_string()))
    }

    fn over(conn: Connection) -> rusqlite::Result<ContentDb> {
        let mut stmt = conn.prepare("SELECT id, register IS NOT NULL FROM words")?;
        let words: Vec<(i64, bool)> = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect::<rusqlite::Result<_>>()?;
        drop(stmt);
        let these = |adult: bool| words.iter().filter(|word| word.1 == adult).map(|word| word.0).collect();
        Ok(ContentDb { ids: these(false), adult_ids: these(true), conn, adult_texts: OnceLock::new(), reading: Arc::default() })
    }

    /// The id of every word but those for adults only: what sessions are made
    /// of and what is counted. The file never changes while it is open, so
    /// this is read once. A card whose word isn't here (the word left the list
    /// in a later build) is kept, but must not be served or counted: see
    /// `deck`.
    pub fn word_ids(&self) -> &HashSet<i64> {
        &self.ids
    }

    /// The id of every word that is for adults only: see `adults`. None of
    /// them is among `word_ids`.
    pub fn adult_ids(&self) -> &HashSet<i64> {
        &self.adult_ids
    }

    pub fn is_adult(&self, word_id: i64) -> bool {
        self.adult_ids.contains(&word_id)
    }

    /// Whether the dictionary has this word, for adults or not.
    pub fn has_word(&self, word_id: i64) -> bool {
        self.ids.contains(&word_id) || self.is_adult(word_id)
    }

    fn adult_texts(&self) -> &[HashSet<i64>; 2] {
        self.adult_texts.get_or_init(|| {
            let read = |ids: rusqlite::Result<HashSet<i64>>| ids.expect("the dictionary's marks can be read");
            [read(adults::sentences(&self.conn)), read(adults::phrases(&self.conn))]
        })
    }

    fn is_adult_sentence(&self, sentence_id: i64) -> bool {
        self.adult_texts()[0].contains(&sentence_id)
    }

    pub fn is_adult_phrase(&self, phrase_id: i64) -> bool {
        self.adult_texts()[1].contains(&phrase_id)
    }

    /// What each example sentence asks of its reader. Worked out on first use
    /// (well under a second in a release build) and then kept: the file never
    /// changes while it is open.
    pub fn reading(&self) -> Arc<ReadingIndex> {
        Arc::clone(self.reading.get_or_init(|| read_sentences(&self.conn)))
    }

    /// Has `reading` ready before it is asked for. Whoever asks while it is
    /// being worked out waits for that, and doesn't start again.
    pub fn warm_up(&self) {
        let Some(path) = self.conn.path().map(std::path::PathBuf::from) else { return };
        let reading = Arc::clone(&self.reading);
        std::thread::spawn(move || {
            // on a connection of its own, so that nobody waits for this one
            if let Ok(conn) = open_immutable(&path) {
                reading.get_or_init(|| read_sentences(&conn));
            }
        });
    }

    /// The words that were in the dictionary once and are part of another one
    /// now, each with that one: see `moved`.
    pub fn merged(&self) -> rusqlite::Result<Vec<(i64, i64)>> {
        self.conn.prepare("SELECT id, word_id FROM merged ORDER BY id")?.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect()
    }

    pub fn meta(&self, key: &str) -> Option<String> {
        self.conn
            .query_row("SELECT value FROM meta WHERE key = ?1", [key], |r| r.get(0))
            .ok()
    }

    pub fn word(&self, id: i64) -> Option<WordCard> {
        self.conn.query_row(&format!("SELECT {WORD} FROM words WHERE id = ?1"), [id], word_from_row).ok()
    }

    pub fn word_ids_by_lemma(&self, lemma: &str) -> Vec<i64> {
        let mut stmt = self
            .conn
            .prepare("SELECT id FROM words WHERE lemma = ?1 COLLATE NOCASE")
            .unwrap();
        stmt.query_map([lemma], |r| r.get(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    }

    /// The words a search in Explorar finds, best first. It is matched without
    /// accents or "ñ" (`tilde_core::search_key`), so that any keyboard can
    /// type it, against lemmas, written forms and English glosses:
    ///
    /// 0. the word spelled exactly as typed ("ano" before "año"),
    /// 1. the word spelled so but for its accents,
    /// 2. the words it is a form of ("fue": "ser" and "ir"), those that have
    ///    it as typed before those that have it with other accents,
    /// 3. the words that start with it,
    /// 4. the words whose gloss has it as whole words ("have": "haber"),
    /// 5. the words that have it anywhere in their lemma or gloss,
    ///
    /// and the commonest first within each. A query with "ñ" in it was typed
    /// on a keyboard that has the letter, so past the first three tiers only
    /// words that have "ñ" there are found: "ñ" alone lists "ñu" and "año",
    /// not every word that starts with "n". ("año" still finds "ano", spelled
    /// so but for it, in tier 1.) A form is what the player typed
    /// in full, so it comes before words that merely start the same way:
    /// "vas" is "ir" before it is "vaso". A negative `limit` is none, as in
    /// SQL.
    ///
    /// "la casa" and "the house" are looked for as they stand ("a lot" is a
    /// meaning), and then without their article.
    pub fn search(&self, query: &str, limit: i64) -> Vec<WordCard> {
        let asked = as_asked(query);
        let mut found = self.search_by_tier(query, limit);
        if let Some(rest) = without_article(&asked) {
            found.retain(|(tier, _)| *tier <= MEANS_SO);
            let whole: HashSet<i64> = found.iter().map(|(_, word)| word.word_id).collect();
            found.extend(self.search_by_tier(rest, limit).into_iter().filter(|(_, word)| !whole.contains(&word.word_id)));
            found.truncate(usize::try_from(limit).unwrap_or(usize::MAX));
        }
        found.into_iter().map(|(_, word)| word).collect()
    }

    /// `search`, with the tier each word was found in.
    pub(crate) fn search_by_tier(&self, query: &str, limit: i64) -> Vec<(u8, WordCard)> {
        let most = usize::try_from(limit).unwrap_or(usize::MAX);
        let raw = as_asked(query);
        let q = tilde_core::search_key(&raw);
        // the query folded like `q`, but keeping its "ñ", when it has one
        let enye = raw.contains('ñ').then(|| enye_key(&raw));
        if q.is_empty() && !query.trim().is_empty() {
            return Vec::new(); // "%" or "¿?" is no word, and no wish to browse
        }
        if q.is_empty() {
            // nothing typed yet: the commonest words, to browse. Not the ones
            // for adults, which are here for whoever looks for them
            let mut stmt = self
                .conn
                .prepare(&format!("SELECT {WORD} FROM words WHERE register IS NULL ORDER BY rank LIMIT ?1"))
                .unwrap();
            return stmt
                .query_map([limit], |r| Ok((STARTS_SO, word_from_row(r)?)))
                .map(|rows| rows.filter_map(|r| r.ok()).collect())
                .unwrap_or_default();
        }

        // The words the query is a form of, and whether as typed. Forms that
        // have accents are found without them through `form_keys`.
        let mut form_hits: HashMap<i64, bool> = HashMap::new();
        {
            let mut stmt = self
                .conn
                .prepare(
                    "SELECT word_id, form = ?1 FROM forms WHERE form IN (?1, ?2)
                     UNION ALL SELECT word_id, 0 FROM form_keys WHERE key = ?2",
                )
                .unwrap();
            let rows = stmt.query_map([&raw, &q], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, bool>(1)?)));
            for (word_id, as_typed) in rows.into_iter().flatten().filter_map(|r| r.ok()) {
                *form_hits.entry(word_id).or_default() |= as_typed;
            }
        }

        // Everything that could match; which tier each belongs to is decided
        // here rather than in SQL, where "as whole words" is hard to say. One
        // letter is in nearly every word or its meaning, so a row is only
        // looked at here, and read in full once it is among the best.
        const COLUMNS: &str = "id, lemma, rank, gloss_en, lemma_key";
        let wanted = key_words(&q);
        // (tier, a form of it only with other accents, rank, id)
        let order = |r: &rusqlite::Row| -> rusqlite::Result<(u8, bool, i64, i64)> {
            let id: i64 = r.get(0)?;
            let (lemma, lemma_key) = (r.get_ref(1)?.as_str()?, r.get_ref(4)?.as_str()?);
            let as_form = form_hits.get(&id);
            let tier = if lemma == raw {
                0
            } else if lemma_key == q {
                1
            } else if as_form.is_some() {
                FORM_OF
            } else if enye.as_ref().is_some_and(|qe| !enye_key(lemma).contains(qe.as_str())) {
                NOT_FOUND
            } else if match &enye {
                Some(qe) => enye_key(lemma).starts_with(qe.as_str()),
                None => lemma_key.starts_with(&q),
            } {
                STARTS_SO
            } else if has_words(r.get_ref(3)?.as_str_or_null()?.unwrap_or(""), &wanted) {
                MEANS_SO
            } else {
                5
            };
            Ok((tier, tier == FORM_OF && as_form == Some(&false), r.get(2)?, id))
        };
        let mut ranked: Vec<(u8, bool, i64, i64)> = {
            let mut stmt = self
                .conn
                .prepare(&format!(
                    "SELECT {COLUMNS} FROM words WHERE instr(lemma_key, ?1) > 0 OR instr(LOWER(gloss_en), ?1) > 0"
                ))
                .unwrap();
            stmt.query_map([&q], order).map(|rows| rows.filter_map(|r| r.ok()).collect()).unwrap_or_default()
        };
        // a form need not look like its word at all ("fue", "ir")
        let unseen: Vec<i64> = form_hits.keys().filter(|id| !ranked.iter().any(|found| found.3 == **id)).copied().collect();
        {
            let mut stmt = self.conn.prepare(&format!("SELECT {COLUMNS} FROM words WHERE id = ?1")).unwrap();
            ranked.extend(unseen.into_iter().filter_map(|word_id| stmt.query_row([word_id], order).ok()));
        }
        ranked.retain(|row| row.0 != NOT_FOUND);
        ranked.sort_unstable();
        ranked.into_iter().take(most).filter_map(|(tier, .., id)| Some((tier, self.word(id)?))).collect()
    }

    /// The words that sound like this one, or nearly, to somebody who writes
    /// it down by ear (see `ear`): those that sound the most like it first,
    /// then those that are spelled the most like it, then the commonest. Each
    /// comes with how far off it sounds, 0 for one that sounds the same. It
    /// goes through every form there is, which takes some 100 ms.
    pub fn sounds_like(&self, heard: &str, limit: usize) -> Vec<(usize, WordCard)> {
        let spelled = tilde_core::srt::strip_accents(&heard.to_lowercase());
        let heard = ear::key(heard);
        let most = ear::slips(&heard);
        let mut off: HashMap<i64, (usize, usize)> = HashMap::new();
        let mut stmt = self.conn.prepare("SELECT DISTINCT form, word_id FROM forms").unwrap();
        let mut rows = stmt.query([]).unwrap();
        while let Ok(Some(r)) = rows.next() {
            let (Ok(form), Ok(word_id)) = (r.get_ref(0).and_then(|form| Ok(form.as_str()?)), r.get::<_, i64>(1)) else { continue };
            if form.len().abs_diff(heard.len()) > most + 4 {
                continue;
            }
            if let Some(sound) = ear::distance(&ear::key(form), &heard, most) {
                let spelling = ear::distance(&tilde_core::srt::strip_accents(form), &spelled, usize::MAX).unwrap_or(usize::MAX);
                off.entry(word_id).and_modify(|best| *best = (sound, spelling).min(*best)).or_insert((sound, spelling));
            }
        }
        let mut found: Vec<_> = off.into_iter().filter_map(|(id, off)| Some((off, self.word(id)?))).collect();
        found.sort_by_key(|(off, word)| (*off, word.rank));
        found.into_iter().take(limit).map(|((sound, _), word)| (sound, word)).collect()
    }

    /// The example sentence that says exactly this, however its accents and
    /// its punctuation were typed, if it has its English.
    pub fn sentence_that_says(&self, text: &str) -> Option<(String, String)> {
        let key = tilde_core::srt::sentence_key(text);
        let length = text.chars().count() as i64;
        // what was typed may lack a "¿", a comma or a full stop here and there
        let mut stmt = self
            .conn
            .prepare("SELECT es, en FROM sentences WHERE LENGTH(es) BETWEEN ?1 - 3 AND ?1 + 6 AND en != '' ORDER BY id")
            .unwrap();
        let mut rows = stmt.query_map([length], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?))).ok()?.flatten();
        rows.find(|(es, _)| tilde_core::srt::sentence_key(es) == key)
    }

    /// The `limit` most frequent teachable words not in `skip` (every word
    /// the player already has a card for): what to teach next. Starting from
    /// the commonest word each time, rather than from a rank placement once
    /// set, is what leaves no gap between the words a player knows and the
    /// ones they are taught.
    pub fn new_candidates(&self, limit: usize, skip: &HashSet<i64>) -> Vec<WordCard> {
        self.teachable("", limit, skip)
    }

    /// The same, of nouns and adjectives only.
    pub fn new_things(&self, limit: usize, skip: &HashSet<i64>) -> Vec<WordCard> {
        self.teachable("AND pos IN ('noun', 'adj')", limit, skip)
    }

    fn teachable(&self, which: &str, limit: usize, skip: &HashSet<i64>) -> Vec<WordCard> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT {WORD} FROM words WHERE {TEACHABLE} {which} ORDER BY rank"))
            .unwrap();
        // rows are stepped lazily, so this reads only as far as it needs to
        stmt.query_map([], word_from_row)
            .map(|rows| {
                rows.filter_map(|r| r.ok())
                    .filter(|w| !skip.contains(&w.word_id))
                    .take(limit)
                    .collect()
            })
            .unwrap_or_default()
    }

    /// The words that the sessions for adults teach, commonest first.
    pub fn adult_words(&self) -> Vec<WordCard> {
        self.conn
            .prepare(&format!("SELECT {WORD} FROM words WHERE {TEACHABLE_TO_ADULTS} ORDER BY rank"))
            .and_then(|mut stmt| stmt.query_map([], word_from_row)?.collect())
            .unwrap_or_default()
    }

    /// The teachable words among these.
    pub fn teachable_called(&self, lemmas: &HashSet<&str>) -> Vec<WordCard> {
        if lemmas.is_empty() {
            return Vec::new();
        }
        let mut stmt = self.conn.prepare(&format!("SELECT {WORD} FROM words WHERE {TEACHABLE}")).unwrap();
        stmt.query_map([], word_from_row)
            .map(|rows| rows.flatten().filter(|word| lemmas.contains(word.lemma.as_str())).collect())
            .unwrap_or_default()
    }

    /// Ids of the teachable words more frequent than `max_rank`: the ones
    /// placement marks as known.
    pub fn teachable_below(&self, max_rank: i64) -> Vec<i64> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT id FROM words WHERE rank < ?1 AND {TEACHABLE} ORDER BY rank"))
            .unwrap();
        stmt.query_map([max_rank], |r| r.get(0))
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    }

    /// The teachable nouns, verbs and adjectives of these ranks: the words that
    /// have a meaning to ask for, for the placement questions.
    pub fn words_with_a_meaning(&self, ranks: std::ops::Range<i64>) -> Vec<WordCard> {
        let which = format!("AND pos IN ('noun', 'verb', 'adj') AND rank >= {} AND rank < {}", ranks.start, ranks.end);
        self.teachable(&which, usize::MAX, &HashSet::new())
    }

    /// Teachable words from `min_rank` up, for tests.
    #[cfg(test)]
    pub fn words_by_rank(&self, min_rank: i64, limit: i64) -> Vec<WordCard> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {WORD} FROM words
                 WHERE rank >= ?1 AND {TEACHABLE} ORDER BY rank LIMIT ?2"
            ))
            .unwrap();
        stmt.query_map(rusqlite::params![min_rank, limit], word_from_row)
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    }

    /// Distractors for `word` from its own part of speech: teachable words of
    /// similar frequency with no meaning in common. Sharing any gloss part
    /// makes two answers both right: "ser" and "estar" are both "to be", "tu"
    /// and "su" both "your". For rounds where a word of another class would
    /// stand out (a noun offered for a gap that takes a verb).
    pub fn similar_words(&self, word: &WordCard, limit: i64) -> Vec<WordCard> {
        let meanings = gloss_parts(word.gloss_en.as_deref());
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {WORD} FROM words
                 WHERE id != ?1 AND lemma != ?2 AND (pos IS ?3 OR pos IS NULL)
                   AND ABS(rank - ?4) < 4000 AND {TEACHABLE}
                 ORDER BY ABS(rank - ?4), rank"
            ))
            .unwrap();
        stmt.query_map(
            rusqlite::params![word.word_id, word.lemma, word.pos, word.rank],
            word_from_row,
        )
        .map(|rows| {
            rows.filter_map(|r| r.ok())
                .filter(|w| gloss_parts(w.gloss_en.as_deref()).is_disjoint(&meanings))
                .take(limit.max(0) as usize)
                .collect()
        })
        .unwrap_or_default()
    }

    /// Wrong answers to offer next to `word`, best first: teachable words
    /// with no meaning in common, those of its own part of speech before the
    /// rest, and the nearest in frequency first within each. Unlike
    /// `similar_words` this never runs dry: "sí" is the only word of its
    /// class and the articles all mean "the", and a question with one or two
    /// options is no question.
    pub fn distractor_candidates(&self, word: &WordCard, limit: usize) -> Vec<WordCard> {
        let meanings = gloss_parts(word.gloss_en.as_deref());
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {WORD} FROM words
                 WHERE id != ?1 AND lemma != ?2 AND ABS(rank - ?4) < 4000 AND {TEACHABLE}
                 ORDER BY (pos IS NOT ?3), ABS(rank - ?4), rank"
            ))
            .unwrap();
        stmt.query_map(
            rusqlite::params![word.word_id, word.lemma, word.pos, word.rank],
            word_from_row,
        )
        .map(|rows| {
            rows.filter_map(|r| r.ok())
                .filter(|w| gloss_parts(w.gloss_en.as_deref()).is_disjoint(&meanings))
                .take(limit)
                .collect()
        })
        .unwrap_or_default()
    }

    /// Whether another word has a meaning of this one, the same first letter
    /// and the same length: "los" and "las", "allí" and "allá". A verb and
    /// another word don't count, since "to love" isn't "love". A rude word
    /// does: whoever knows it may well write it.
    pub fn has_a_double(&self, word: &WordCard) -> bool {
        let meanings = gloss_parts(word.gloss_en.as_deref());
        let is_verb = |w: &WordCard| w.pos.as_deref() == Some("verb");
        self.conn
            .prepare(&format!(
                "SELECT {WORD} FROM words
                 WHERE id != ?1 AND lemma != ?2 AND LENGTH(lemma) = LENGTH(?2)
                   AND SUBSTR(lemma, 1, 1) = SUBSTR(?2, 1, 1) AND ({TEACHABLE} OR {TEACHABLE_TO_ADULTS})"
            ))
            .and_then(|mut stmt| {
                let mut others = stmt.query_map(rusqlite::params![word.word_id, word.lemma], word_from_row)?.filter_map(Result::ok);
                Ok(others.any(|w| is_verb(&w) == is_verb(word) && !gloss_parts(w.gloss_en.as_deref()).is_disjoint(&meanings)))
            })
            .unwrap_or(false)
    }

    /// Example sentences for a word, those whose translation shows the
    /// meaning on the word's card first. Within each kind they come as the
    /// pipeline numbered them: the more of a sentence's words the dictionary
    /// has the earlier, and the shorter first among those. One that is only
    /// for adults is there for a word that is, and for no other.
    pub fn sentences_for_word(&self, word_id: i64, limit: usize) -> Vec<Example> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT s.id, s.es, s.en, l.form, s.source, s.author, s.en_author FROM sentences s
                 JOIN sentence_links l ON l.sentence_id = s.id
                 WHERE l.word_id = ?1 AND LENGTH(s.es) BETWEEN 15 AND 140
                 ORDER BY l.quality, l.sentence_id",
            )
            .unwrap();
        let fits = |s: &Example| self.is_adult(word_id) || !self.is_adult_sentence(s.id);
        stmt.query_map([word_id], example_from_row)
            .map(|rows| rows.filter_map(|r| r.ok()).filter(fits).take(limit).collect())
            .unwrap_or_default()
    }

    /// One example sentence of a word; none if it isn't one.
    pub fn example(&self, word_id: i64, sentence_id: i64) -> Option<Example> {
        self.conn
            .query_row(
                "SELECT s.id, s.es, s.en, l.form, s.source, s.author, s.en_author FROM sentences s
                 JOIN sentence_links l ON l.sentence_id = s.id
                 WHERE l.word_id = ?1 AND s.id = ?2",
                rusqlite::params![word_id, sentence_id],
                example_from_row,
            )
            .ok()
    }

    /// The ids of the example sentences with these numbers on Tatoeba, by
    /// number. One that the dictionary doesn't have is left out.
    pub fn by_tatoeba_number(&self, numbers: impl Iterator<Item = i64>) -> HashMap<i64, i64> {
        let wanted: HashSet<i64> = numbers.collect();
        // read through once: there is no index on `reference`
        self.conn
            .prepare("SELECT CAST(reference AS INTEGER), id FROM sentences WHERE source = 'tatoeba'")
            .and_then(|mut stmt| {
                let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?;
                rows.filter(|row| !matches!(row, Ok((number, _)) if !wanted.contains(number))).collect()
            })
            .unwrap_or_default()
    }

    /// What an example sentence says, in Spanish and in English.
    pub fn sentence(&self, sentence_id: i64) -> Option<(String, String)> {
        self.conn
            .query_row("SELECT es, COALESCE(en, '') FROM sentences WHERE id = ?1", [sentence_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .ok()
    }

    /// The words that mean the same as this one, under the part of its
    /// meaning they share: "pasar" is "suceder" in "to happen", and no
    /// synonym of it in "to pass". The meanings come in the order its gloss
    /// has them, and the closest synonyms first within each.
    pub fn synonyms(&self, word_id: i64) -> Vec<SynonymGroup> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT s.meaning, w.id, w.lemma FROM synonyms s JOIN words w ON w.id = s.synonym_id
                 WHERE s.word_id = ?1 ORDER BY s.position",
            )
            .unwrap();
        let rows = stmt.query_map([word_id], |r| {
            Ok((r.get::<_, String>(0)?, WordLink { word_id: r.get(1)?, lemma: r.get(2)? }))
        });
        let mut groups: Vec<SynonymGroup> = Vec::new();
        for (meaning, word) in rows.into_iter().flatten().filter_map(|r| r.ok()) {
            match groups.iter_mut().find(|group| group.meaning == meaning) {
                Some(group) => group.words.push(word),
                None => groups.push(SynonymGroup { meaning, words: vec![word] }),
            }
        }
        groups
    }

    /// Set phrases a word is in ("echar de menos" for "echar"), commonest
    /// first. Those for adults only as with `sentences_for_word`.
    pub fn phrases_of(&self, word_id: i64, limit: usize) -> Vec<Phrase> {
        let mut phrases = self.phrases("JOIN phrase_words w ON w.phrase_id = p.id WHERE w.word_id = ?1 ORDER BY p.id", [word_id]);
        phrases.retain(|phrase| self.is_adult(word_id) || !self.is_adult_phrase(phrase.id));
        phrases.truncate(limit);
        phrases
    }

    /// The set phrases a search finds, matched as words are (see `search`):
    /// the one typed, then those that start with it, then those that mean
    /// just that ("of course", before "of course not"), then those that have
    /// it as whole words, in Spanish or in English. A lone word finds none:
    /// the ones it is in are on its own card.
    pub fn search_phrases(&self, query: &str, limit: usize) -> Vec<Phrase> {
        let q = tilde_core::search_key(&as_asked(query));
        let wanted = key_words(&q);
        if wanted.len() < 2 {
            return Vec::new();
        }
        // `gloss_parts` has verbs without their "to"
        let meant = if wanted[0] == "to" { &wanted[1..] } else { &wanted[..] };
        let tier = |phrase: &Phrase| {
            let key = tilde_core::search_key(&phrase.es);
            if key == q {
                Some(0)
            } else if key.starts_with(&q) {
                Some(1)
            } else if gloss_parts(Some(&phrase.gloss_en)).iter().any(|part| key_words(part) == meant) {
                Some(2)
            } else if has_words(&key, &wanted) || has_words(&phrase.gloss_en, &wanted) {
                Some(3)
            } else {
                None
            }
        };
        let mut found: Vec<(u8, Phrase)> =
            self.every_phrase().into_iter().filter_map(|p| Some((tier(&p)?, p))).collect();
        found.sort_by_key(|(tier, _)| *tier);
        found.into_iter().take(limit).map(|(_, phrase)| phrase).collect()
    }

    /// The id of the set phrase that is exactly this.
    pub fn phrase_that_is(&self, es: &str) -> Option<i64> {
        self.conn.query_row("SELECT id FROM phrases WHERE es = ?1", [es], |r| r.get(0)).ok()
    }

    /// Every set phrase there is, commonest first.
    pub fn every_phrase(&self) -> Vec<Phrase> {
        self.phrases("ORDER BY p.id", [])
    }

    fn phrases(&self, rest: &str, params: impl rusqlite::Params) -> Vec<Phrase> {
        let mut stmt = self
            .conn
            .prepare(&format!("SELECT p.id, p.es, p.gloss_en, p.example_es, p.example_en, p.source, p.author, p.en_author FROM phrases p {rest}"))
            .unwrap();
        stmt.query_map(params, |r| {
            let credit = credit(r.get(5)?, r.get(6)?, r.get(7)?);
            Ok(Phrase { id: r.get(0)?, es: r.get(1)?, gloss_en: r.get(2)?, example_es: r.get(3)?, example_en: r.get(4)?, credit })
        })
        .map(|rows| rows.filter_map(|r| r.ok()).collect())
        .unwrap_or_default()
    }

    /// Most common verbs with a conjugation table, for conjugation rounds.
    pub fn verbs(&self, limit: i64) -> Vec<WordCard> {
        let mut stmt = self
            .conn
            .prepare(&format!(
                "SELECT {WORD} FROM words w
                 WHERE pos = 'verb' AND register IS NULL AND region IS NULL
                   AND EXISTS (SELECT 1 FROM conjugations c WHERE c.word_id = w.id)
                 ORDER BY rank LIMIT ?1"
            ))
            .unwrap();
        stmt.query_map(rusqlite::params![limit], word_from_row)
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    }

    /// Every known form (lemmas, plurals, conjugations), for matching free
    /// text such as imported subtitles back to word ids. Built on each call
    /// (about 0.2 s in a release build, 0.6 s in a debug one) rather than
    /// kept: it is some 200,000 strings, wanted only when subtitles are
    /// imported or a mined sentence is added to the deck.
    pub fn form_index(&self) -> FormIndex {
        // What each word brings to the choice between the words a form could
        // belong to. Read once, not joined to every form.
        let words: HashMap<i64, (String, i64, bool, bool)> = self
            .conn
            .prepare(&format!("SELECT id, lemma, rank, {TEACHABLE}, homograph FROM words"))
            .unwrap()
            .query_map([], |r| Ok((r.get(0)?, (r.get(1)?, r.get(2)?, r.get(3)?, r.get(4)?))))
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default();
        // One row per (form, word). A form can be listed for a word under
        // several tags, or under none: the empty tag is the word itself, but
        // also spellings that come with it without a place in its tables
        // ("dame" with "dar"), so only its lemma says which of them is the
        // word.
        let mut stmt = self
            .conn
            .prepare(
                "SELECT form, word_id, MAX(tag != ''), MAX(tag != '' AND tag NOT LIKE 'imperativo|%')
                 FROM forms GROUP BY form, word_id",
            )
            .unwrap();
        let rows: Vec<(String, i64, bool, bool)> = stmt
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default();
        let mut index = FormIndex { exact: HashMap::new(), folded: HashMap::new() };
        for (form, word_id, tagged, not_just_imperative) in rows {
            let Some((lemma, rank, teachable, homograph)) = words.get(&word_id) else {
                continue;
            };
            let fit = fit(form != *lemma || *homograph, *teachable, tagged, not_just_imperative, *rank, word_id);
            // A form without accents is found as it is spelled, so only the
            // others need an entry to be found without theirs.
            let unaccented = tilde_core::srt::strip_accents(&form);
            if unaccented != form {
                keep_better(&mut index.folded, unaccented, fit);
            }
            keep_better(&mut index.exact, form, fit);
        }
        index
    }

    /// A verb (by its main part of speech) with a conjugation table. Nouns that
    /// happen to end in -ar/-er/-ir ("mujer", "lugar") are not.
    pub fn is_verb(&self, word_id: i64) -> bool {
        self.conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM words w WHERE w.id = ?1 AND w.pos = 'verb'
                   AND EXISTS (SELECT 1 FROM conjugations c WHERE c.word_id = w.id))",
                [word_id],
                |r| r.get::<_, bool>(0),
            )
            .unwrap_or(false)
    }

    /// Wiktionary's conjugation table: gerundio and participio first, then
    /// each tense in person order.
    pub fn conjugations(&self, word_id: i64) -> Vec<ConjRow> {
        let mut stmt = self
            .conn
            .prepare(
                "SELECT tense, person, form FROM conjugations WHERE word_id = ?1
                 ORDER BY CASE tense
                     WHEN 'gerundio' THEN 0 WHEN 'participio' THEN 1 WHEN 'presente' THEN 2
                     WHEN 'pretérito' THEN 3 WHEN 'imperfecto' THEN 4 WHEN 'futuro' THEN 5
                     WHEN 'condicional' THEN 6 WHEN 'subjuntivo presente' THEN 7
                     WHEN 'subjuntivo imperfecto' THEN 8 WHEN 'imperativo' THEN 9 ELSE 10 END,
                   CASE person
                     WHEN '' THEN 0 WHEN 'yo' THEN 1 WHEN 'tú' THEN 2 WHEN 'él/ella/usted' THEN 3
                     WHEN 'nosotros' THEN 4 WHEN 'vosotros' THEN 5 ELSE 6 END",
            )
            .unwrap();
        stmt.query_map([word_id], |r| {
            Ok(ConjRow { tense: r.get(0)?, person: r.get(1)?, form: r.get(2)? })
        })
        .map(|rows| rows.filter_map(|r| r.ok()).collect())
        .unwrap_or_default()
    }

    /// (form, tag) for every written form of a word; see the pipeline's
    /// `forms` table for the tag values.
    pub fn forms_of(&self, word_id: i64) -> Vec<(String, String)> {
        let mut stmt = self
            .conn
            .prepare("SELECT form, tag FROM forms WHERE word_id = ?1")
            .unwrap();
        stmt.query_map([word_id], |r| Ok((r.get(0)?, r.get(1)?)))
            .map(|rows| rows.filter_map(|r| r.ok()).collect())
            .unwrap_or_default()
    }

    /// The word's form with a given tag ("pretérito|yo", "plural"); the lemma
    /// itself for an empty tag.
    pub fn form_with_tag(&self, word_id: i64, tag: &str) -> Option<String> {
        if tag.is_empty() {
            return self.word(word_id).map(|w| w.lemma);
        }
        self.conn
            .query_row(
                "SELECT form FROM forms WHERE word_id = ?1 AND tag = ?2 ORDER BY form LIMIT 1",
                rusqlite::params![word_id, tag],
                |r| r.get(0),
            )
            .ok()
    }
}

fn open_immutable(path: &std::path::Path) -> rusqlite::Result<Connection> {
    Connection::open_with_flags(
        sqlite_file_uri(&path.to_string_lossy(), cfg!(windows)),
        rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI,
    )
}

/// Reads the whole file once, which takes a tenth of a second: a page that is
/// damaged would only be noticed by whoever needs it, in some session.
fn undamaged(path: &std::path::Path, conn: &Connection) -> Result<(), String> {
    // the tests open the same file hundreds of times
    #[cfg(test)]
    {
        static SOUND: std::sync::Mutex<Option<HashSet<(std::path::PathBuf, u64)>>> = std::sync::Mutex::new(None);
        let size = std::fs::metadata(path).map_or(0, |file| file.len());
        if !SOUND.lock().unwrap().get_or_insert_default().insert((path.into(), size)) {
            return Ok(());
        }
    }
    let _ = path;
    match crate::db::check(conn) {
        crate::db::Health::Ok => Ok(()),
        crate::db::Health::Damaged => Err("el archivo está dañado".into()),
        crate::db::Health::Unknown(e) => Err(e),
    }
}

fn read_sentences(conn: &Connection) -> Arc<ReadingIndex> {
    let read = || Arc::new(ReadingIndex::build(conn).expect("the dictionary's sentences can be read"));
    // The tests open the same file hundreds of times, and this takes seconds
    // in a debug build: they share one.
    #[cfg(test)]
    if let Some(path) = conn.path().filter(|path| !path.is_empty()) {
        static SHARED: std::sync::Mutex<Option<HashMap<String, Arc<ReadingIndex>>>> = std::sync::Mutex::new(None);
        let mut shared = SHARED.lock().unwrap();
        return Arc::clone(shared.get_or_insert_default().entry(path.into()).or_insert_with(read));
    }
    read()
}

/// The SQLite URI that opens `path` as an immutable file. `windows` says
/// which platform's paths to expect: a parameter, not a `cfg`, so the Windows
/// half is tested wherever the tests run.
fn sqlite_file_uri(path: &str, windows: bool) -> String {
    let mut p = path.to_string();
    if windows {
        // A verbatim path (`\\?\C:\...`, as Windows gives for an install
        // dir) can't go in as it is: its "?" lands where a URI has its
        // authority, and SQLite refuses to open it. SQLite puts the prefix
        // back itself for a path long enough to need it.
        if let Some(rest) = p.strip_prefix(r"\\?\UNC\") {
            p = format!(r"\\{rest}");
        } else if let Some(rest) = p.strip_prefix(r"\\?\") {
            p = rest.to_string();
        }
        p = p.replace('\\', "/");
        // a drive path is written "/C:/..." in an SQLite URI
        let mut start = p.chars();
        if start.next().is_some_and(|c| c.is_ascii_alphabetic()) && start.next() == Some(':') {
            p.insert(0, '/');
        }
    }
    // only these three are special in the path part of an SQLite URI
    let p = p.replace('%', "%25").replace('?', "%3f").replace('#', "%23");
    // A path starting "//" (a network share) needs the empty authority
    // spelled out, or its server name would be read as one.
    let scheme = if p.starts_with("//") { "file://" } else { "file:" };
    format!("{scheme}{p}?immutable=1")
}

fn example_from_row(r: &rusqlite::Row) -> rusqlite::Result<Example> {
    let credit = credit(r.get(4)?, r.get(5)?, r.get(6)?);
    Ok(Example { id: r.get(0)?, es: r.get(1)?, en: r.get(2)?, form: r.get(3)?, credit })
}

/// Whose an example is, as it is shown with it, which the licences ask for:
/// who wrote the Spanish on Tatoeba and who the English, where it says so, or
/// Wiktionary, whose pages are the work of many.
fn credit(source: Option<String>, author: Option<String>, en_author: Option<String>) -> Option<String> {
    if source? == "wiktionary" {
        return Some("Wiktionary".into());
    }
    let mut names: Vec<String> = author.into_iter().chain(en_author).collect();
    names.dedup();
    Some(if names.is_empty() { "Tatoeba".into() } else { format!("{} · Tatoeba", names.join(", ")) })
}

fn word_from_row(r: &rusqlite::Row) -> rusqlite::Result<WordCard> {
    Ok(WordCard {
        word_id: r.get(0)?,
        lemma: r.get(1)?,
        pos: r.get(2)?,
        rank: r.get(3)?,
        gloss_en: r.get(4)?,
        gloss_es: r.get(5)?,
        article: r.get(6)?,
        gender: r.get(7)?,
        ipa: r.get(8)?,
    })
}

/// The separate meanings in a gloss: "to be; to be present" → {"be", "be present"}.
/// Without the "to" of an infinitive or of an indirect object, so that
/// "begin" and "to begin", or "them" and "to them", are one meaning, and
/// without a note in brackets, so that "car" and "car (in Latin America)" are.
pub(crate) fn gloss_parts(gloss: Option<&str>) -> HashSet<String> {
    let mut depth = 0;
    let plain: String = gloss
        .unwrap_or("")
        .chars()
        .filter(|c| {
            depth += i32::from(*c == '(');
            let inside = depth > 0;
            depth -= i32::from(*c == ')' && inside);
            !inside
        })
        .collect();
    plain
        .split([';', ','])
        .map(|p| p.trim().to_lowercase())
        .map(|p| p.strip_prefix("to ").map(|rest| rest.trim_start().to_string()).unwrap_or(p))
        .filter(|p| !p.is_empty())
        .collect()
}

/// The tier of a row that a search turns out not to have found after all.
const NOT_FOUND: u8 = u8::MAX;

/// The tier of the words that what was typed is a form of. In those before it
/// the word itself was typed.
pub(crate) const FORM_OF: u8 = 2;

/// The tier of the words that only start with what was typed.
pub(crate) const STARTS_SO: u8 = 3;

/// The tier of the words that mean what was typed, in English.
pub(crate) const MEANS_SO: u8 = 4;

/// What a search may begin with and not be about. ("a" is also a Spanish word,
/// but "a casa" is about "casa" too.)
const ARTICLES: [&str; 11] = ["el", "la", "los", "las", "un", "una", "unos", "unas", "the", "a", "an"];

/// What follows the article that `asked` begins with, if it begins with one and
/// something does.
pub(crate) fn without_article(asked: &str) -> Option<&str> {
    asked.split_once(' ').filter(|(article, _)| ARTICLES.contains(article)).map(|(_, rest)| rest)
}

/// A search as it is matched, however it was typed or pasted: lowercase, its
/// accents part of their letters, straight apostrophes, one space between
/// words, and no punctuation around them. "¿Casa?" is "casa", and "don’t"
/// keeps its apostrophe, as the glosses do.
pub(crate) fn as_asked(query: &str) -> String {
    let text = tilde_core::srt::nfc(query).to_lowercase().replace(['’', '‘', 'ʼ'], "'");
    let words = text.split_whitespace().map(|word| word.trim_matches(|c: char| !c.is_alphanumeric()));
    words.filter(|word| !word.is_empty()).collect::<Vec<_>>().join(" ")
}

/// `tilde_core::search_key`, but keeping "ñ" a letter of its own: what a
/// query typed with "ñ" is matched against.
fn enye_key(text: &str) -> String {
    text.to_lowercase().split('ñ').map(tilde_core::search_key).collect::<Vec<_>>().join("ñ")
}

/// The words of `text` as a search compares them: its search key, cut at
/// everything that is not a letter or a digit.
fn key_words(text: &str) -> Vec<String> {
    let key = tilde_core::search_key(text);
    words_of(&key).map(String::from).collect()
}

fn words_of(key: &str) -> impl Iterator<Item = &str> {
    key.split(|c: char| !c.is_alphanumeric()).filter(|word| !word.is_empty())
}

/// Whether `gloss` has `wanted` as whole words, one after the other: "to
/// have" is in "to have; to hold", and "ave" is not in "to have".
fn has_words(gloss: &str, wanted: &[String]) -> bool {
    let key = tilde_core::search_key(gloss);
    let words: Vec<&str> = words_of(&key).collect();
    !wanted.is_empty() && words.windows(wanted.len()).any(|words| words == wanted)
}

/// Subtitle word lookup: each written form leads to the one word it most
/// likely belongs to. A card for every word a form could belong to would
/// teach "crear" to someone whose film said "creo".
///
/// A form that is itself a dictionary word is that word: "madre" is also
/// listed as the feminine of "padre", and "casa" as a form of "casar", but a
/// sentence saying "madre" or "casa" is about those words. Not so the few that
/// the dictionary marks as `homograph`: "llama" is hardly ever a flame, and
/// "era" no age, but "llamar" and "ser". Otherwise it goes
/// to a word that can be taught, for which it is a regular form rather than
/// a spelling only listed with it ("ves" is in the tables of "ver", and
/// merely listed with "ir"), and not only as an imperative ("sé" is "I know"
/// far more often than "be!"); among those, to the commonest.
///
/// Exact spelling wins over the accent-free fallback, so "mi" (my) and "mí"
/// (me) stay apart.
pub struct FormIndex {
    /// Each form, with the word that fits it best.
    exact: HashMap<String, Fit>,
    /// The forms that have accents, without them.
    folded: HashMap<String, Fit>,
}

impl tilde_core::srt::WordMatcher for FormIndex {
    fn lookup(&self, form: &str) -> Vec<i64> {
        self.exact
            .get(form)
            .or_else(|| self.folded.get(form))
            .map(|fit| vec![fit.5])
            .unwrap_or_default()
    }

    fn knows(&self, form: &str) -> bool {
        self.exact.contains_key(form)
    }
}

/// How well a word fits a written form, smallest first: (not its dictionary
/// form, or seldom that word, not teachable, only listed with it, only an imperative, rank, word id).
/// The id is last: it settles a tie, and it is what a lookup answers with.
type Fit = (bool, bool, bool, bool, i64, i64);

fn fit(inflected: bool, teachable: bool, tagged: bool, not_just_imperative: bool, rank: i64, word_id: i64) -> Fit {
    (inflected, !teachable, !tagged, tagged && !not_just_imperative, rank, word_id)
}

/// The same answers as a `FormIndex` gives, looked up one at a time: for a
/// sentence or two, where building the index would take longer.
impl tilde_core::srt::WordMatcher for ContentDb {
    fn lookup(&self, form: &str) -> Vec<i64> {
        let best = |which: &str, key: &str, unaccented: bool| -> Option<i64> {
            let mut stmt = self
                .conn
                .prepare_cached(&format!(
                    "SELECT f.form, w.id, w.lemma, w.rank, {TEACHABLE}, MAX(f.tag != ''), MAX(f.tag != '' AND f.tag NOT LIKE 'imperativo|%'),
                            w.homograph
                     FROM forms f JOIN words w ON w.id = f.word_id WHERE {which} GROUP BY f.form, w.id"
                ))
                .ok()?;
            let rows = stmt.query_map([key], |r| {
                let (written, lemma): (String, String) = (r.get(0)?, r.get(2)?);
                let fits = !unaccented || (written != form && tilde_core::srt::strip_accents(&written) == form);
                Ok(fits.then_some(fit(written != lemma || r.get(7)?, r.get(4)?, r.get(5)?, r.get(6)?, r.get(3)?, r.get(1)?)))
            });
            let fits: Vec<Fit> = rows.ok()?.filter_map(|r| r.ok().flatten()).collect();
            fits.into_iter().min().map(|fit| fit.5)
        };
        best("f.form = ?1", form, false)
            .or_else(|| best("f.word_id IN (SELECT word_id FROM form_keys WHERE key = ?1)", &tilde_core::search_key(form), true))
            .into_iter()
            .collect()
    }

    fn knows(&self, form: &str) -> bool {
        self.conn.query_row("SELECT EXISTS(SELECT 1 FROM forms WHERE form = ?1)", [form], |r| r.get(0)).unwrap_or(false)
    }
}

/// Keeps under `form` whichever word fits it better.
fn keep_better(map: &mut HashMap<String, Fit>, form: String, fit: Fit) {
    map.entry(form).and_modify(|best| *best = fit.min(*best)).or_insert(fit);
}

#[cfg(test)]
impl ContentDb {
    /// A dictionary of a test's own making, in memory: the bundled one's
    /// tables and indexes (so it can't drift from what the pipeline writes)
    /// with nothing in them but `rows`.
    pub(crate) fn scratch(rows: &str) -> ContentDb {
        let bundled = Connection::open_with_flags(
            concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db"),
            rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY,
        )
        .unwrap();
        let schema: Vec<String> = bundled
            .prepare("SELECT sql FROM sqlite_master WHERE sql IS NOT NULL ORDER BY rowid")
            .and_then(|mut stmt| stmt.query_map([], |r| r.get(0))?.collect())
            .unwrap();
        let conn = Connection::open_in_memory().unwrap();
        conn.execute_batch(&schema.join(";\n")).unwrap();
        conn.execute_batch(rows).unwrap();
        ContentDb::over(conn).unwrap()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn content_uris_for_windows_paths_are_valid_sqlite_uris() {
        let program_files = "file:/C:/Program Files/Tilde/resources/content.db?immutable=1";
        let share = "file:////srv/share/T/content.db?immutable=1";
        let windows = [
            (r"C:\Program Files\Tilde\resources\content.db", program_files),
            (r"\\?\C:\Program Files\Tilde\resources\content.db", program_files),
            (r"\\?\UNC\srv\share\T\content.db", share),
            (r"\\srv\share\T\content.db", share),
            (r"resources\content.db", "file:resources/content.db?immutable=1"),
            (r"C:\a%b#c?d\x.db", "file:/C:/a%25b%23c%3fd/x.db?immutable=1"),
        ];
        for (path, uri) in windows {
            assert_eq!(sqlite_file_uri(path, true), uri, "{path}");
            // SQLite must take the URI for that file: open it if it is there
            // (the relative one is, when the tests run in src-tauri), and
            // otherwise object to nothing but its absence. A URI it can't
            // parse fails differently ("invalid uri authority").
            let there = [path.to_string(), path.replace('\\', "/")].iter().any(|p| std::path::Path::new(p).exists());
            let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY | rusqlite::OpenFlags::SQLITE_OPEN_URI;
            match Connection::open_with_flags(uri, flags) {
                Ok(_) => assert!(there, "{uri} opened, but there is no {path}"),
                Err(e) => {
                    assert!(!there, "{uri} did not open {path}: {e}");
                    assert_eq!(e.sqlite_error_code(), Some(rusqlite::ErrorCode::CannotOpen), "{uri}: {e}");
                    assert!(!e.to_string().contains("authority"), "{uri}: {e}");
                }
            }
        }
        // off Windows a path is left as it is, backslashes and all
        assert_eq!(sqlite_file_uri("/home/a b/x.db", false), "file:/home/a b/x.db?immutable=1");
        assert_eq!(sqlite_file_uri(r"/home/a\b/x?.db", false), r"file:/home/a\b/x%3f.db?immutable=1");
        assert_eq!(sqlite_file_uri("resources/content.db", false), "file:resources/content.db?immutable=1");
    }

    /// A WAL-mode DB in a read-only directory (as when installed) must still be
    /// readable. Only a non-root run exercises the permission part; the odd
    /// directory name also covers URI escaping either way.
    #[cfg(unix)]
    #[test]
    fn opens_wal_db_in_read_only_dir() {
        use std::os::unix::fs::PermissionsExt;
        let dir = std::env::temp_dir().join(format!("tilde ro ?#%41 ñ {}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let path = dir.join("content.db");
        {
            let conn = Connection::open(&path).unwrap();
            conn.execute_batch(
                "PRAGMA journal_mode=WAL;
                 CREATE TABLE words(id INTEGER PRIMARY KEY, lemma TEXT, pos TEXT, rank INTEGER,
                                    gloss_en TEXT, gloss_es TEXT, article TEXT, gender TEXT, ipa TEXT, register TEXT);
                 CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
                 INSERT INTO words VALUES (1, 'hablar', 'verb', 1, 'to speak', NULL, NULL, NULL, NULL, NULL);",
            )
            .unwrap();
            conn.execute("INSERT INTO meta VALUES ('version', ?1)", [CONTENT_VERSION]).unwrap();
        }
        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o555)).unwrap();

        let lemma = ContentDb::open(&path).map(|c| c.word(1).map(|w| w.lemma));

        std::fs::set_permissions(&dir, std::fs::Permissions::from_mode(0o755)).unwrap();
        std::fs::remove_dir_all(&dir).unwrap();
        assert_eq!(lemma.unwrap(), Some("hablar".to_string()));
    }

    #[test]
    fn every_word_is_in_one_of_the_two_id_sets() {
        let content = bundled();
        let words: i64 = content.conn.query_row("SELECT COUNT(*) FROM words", [], |r| r.get(0)).unwrap();
        assert!(!content.adult_ids().is_empty() && content.adult_ids().is_disjoint(content.word_ids()));
        assert_eq!((content.word_ids().len() + content.adult_ids().len()) as i64, words);
        let (lowest, highest): (i64, i64) = content.conn.query_row("SELECT MIN(id), MAX(id) FROM words", [], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
        assert!(content.has_word(lowest) && content.has_word(highest) && !content.has_word(highest + 1));
        let rude = content.word_ids_by_lemma("mierda")[0];
        assert!(content.is_adult(rude) && content.has_word(rude) && !content.word_ids().contains(&rude));
    }

    const BUNDLED: &str = concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db");

    fn bundled() -> ContentDb {
        ContentDb::open(std::path::Path::new(BUNDLED)).unwrap()
    }

    #[test]
    fn a_gloss_is_split_into_its_meanings() {
        let parts = |gloss: &str| {
            let mut parts: Vec<String> = gloss_parts(Some(gloss)).into_iter().collect();
            parts.sort();
            parts
        };
        assert_eq!(parts("to be; to be present, To exist"), ["be", "be present", "exist"]);
        // "begin" is "to begin", and "them" is "to them"...
        assert_eq!(parts("to begin"), parts("begin; "));
        assert_eq!(parts("they, them"), ["them", "they"]);
        assert_eq!(parts("to them, for them"), ["for them", "them"]);
        // ...but "to" is a meaning itself, and so is what only starts with it
        assert_eq!(parts("to; at; today, tomorrow"), ["at", "to", "today", "tomorrow"]);
        // a note says when a word means it, not another meaning
        assert_eq!(parts("car (mainly Latin America, colloquial); court ruling"), ["car", "court ruling"]);
        assert_eq!(parts("(formal) you"), ["you"]);
        assert!(gloss_parts(None).is_empty() && gloss_parts(Some("(used in questions)")).is_empty());
    }

    #[test]
    fn a_written_form_links_to_one_word() {
        use tilde_core::srt::WordMatcher;
        let content = bundled();
        let index = content.form_index();
        let lemma = |form: &str| -> Vec<String> {
            index.lookup(form).iter().map(|id| content.word(*id).unwrap().lemma).collect()
        };
        for (form, word) in [
            // a form of two verbs goes to the commoner one,
            ("creo", "creer"),
            // the plural to its noun, not to the noun's feminine,
            ("niños", "niño"),
            // a form in one word's tables to that word, not to a commoner
            // one it is only listed with,
            ("ves", "ver"),
            // a form that is one word's imperative and nothing else to the
            // word where it is more,
            ("sé", "saber"),
            // and a dictionary form to its own word, as spelled
            ("madre", "madre"),
            ("mi", "mi"),
            ("mí", "mí"),
        ] {
            assert_eq!(lemma(form), [word], "{form}");
        }
        // without its accent a form is still found, where no other word is spelled so
        assert_eq!(lemma("tambien"), ["también"]);
        assert!(index.knows("también") && !index.knows("tambien"));
        assert!(lemma("zzzz").is_empty());

        // never more than one, whatever the form
        let forms: Vec<String> = {
            let mut stmt = content.conn.prepare("SELECT DISTINCT form FROM forms").unwrap();
            let rows = stmt.query_map([], |r| r.get(0)).unwrap();
            rows.map(|r| r.unwrap()).collect()
        };
        assert!(forms.len() > 100_000);
        for form in &forms {
            assert_eq!(index.lookup(form).len(), 1, "{form}");
            assert!(index.knows(form), "{form}");
            assert!(index.lookup(&tilde_core::srt::strip_accents(form)).len() == 1, "{form} without accents");
        }
        // and a word's own name always leads to it, unless the dictionary says
        // that it mostly is a form of another
        let mut stmt = content.conn.prepare("SELECT id, lemma FROM words WHERE NOT homograph").unwrap();
        let words = stmt.query_map([], |r| Ok((r.get::<_, i64>(0)?, r.get::<_, String>(1)?))).unwrap();
        for (id, lemma) in words.map(|r| r.unwrap()) {
            assert_eq!(index.lookup(&lemma), [id], "{lemma}");
        }

        // The order of preference, over every form: the word it is the name
        // of, else a word that can be taught, else one that has it in its
        // tables. Each word a form is listed with, as (id, those three).
        let mut listed: HashMap<String, Vec<(i64, [bool; 3])>> = HashMap::new();
        let mut stmt = content
            .conn
            .prepare(&format!(
                "SELECT f.form, f.word_id, f.form = w.lemma AND NOT w.homograph, {TEACHABLE}, MAX(f.tag != '')
                 FROM forms f JOIN words w ON w.id = f.word_id GROUP BY f.form, f.word_id"
            ))
            .unwrap();
        let rows = stmt
            .query_map([], |r| Ok((r.get::<_, String>(0)?, (r.get(1)?, [r.get(2)?, r.get(3)?, r.get(4)?]))))
            .unwrap();
        for (form, word) in rows.map(|r| r.unwrap()) {
            listed.entry(form).or_default().push(word);
        }
        // how many forms each preference decided
        let mut decided = [0; 3];
        for (form, words) in &listed {
            let picked = index.lookup(form)[0];
            let (_, pick) = words.iter().find(|(id, _)| *id == picked).unwrap_or_else(|| panic!("{form} is not a form of the word it leads to"));
            let mut rivals: Vec<[bool; 3]> = words.iter().map(|(_, is)| *is).collect();
            for (i, count) in decided.iter_mut().enumerate() {
                if rivals.iter().any(|is| is[i]) {
                    assert!(pick[i], "{form}: preference {i} was passed over");
                    *count += usize::from(rivals.iter().any(|is| !is[i]));
                    rivals.retain(|is| is[i]);
                }
            }
        }
        assert!(decided.iter().all(|n| *n > 0), "a preference never decided anything: {decided:?}");
    }

    #[test]
    fn sentences_for_word_serves_confirmed_examples_first() {
        // Sentence 1 has the word, but its translation doesn't show the
        // meaning on the card (quality 1); sentences 2 and 4 do.
        let content = ContentDb::scratch(
            "INSERT INTO words(id, lemma, lemma_key, pos, rank, gloss_en) VALUES
               (7, 'vino', 'vino', 'noun', 1, 'wine'), (8, 'venir', 'venir', 'verb', 2, 'to come');
             INSERT INTO sentences(id, es, en, source, reference, author, en_author) VALUES
               (1, 'El vino no es para mí.', 'It is not for me.', 'tatoeba', '101', NULL, NULL),
               (2, '¿Ustedes beben vino?', 'Do you drink wine?', 'tatoeba', '102', 'ana', 'luis'),
               (3, 'Él vino corriendo.', 'He came running.', 'tatoeba', '103', 'ana', 'ana'),
               (4, 'Compramos dos Vinos tintos.', 'We bought two red wines.', 'wiktionary', 'vino', NULL, NULL),
               (5, 'Vino.', 'Wine.', 'tatoeba', '105', 'ana', NULL);
             INSERT INTO sentence_links(sentence_id, word_id, form, quality) VALUES
               (1, 7, 'vino', 1), (2, 7, 'vino', 0), (3, 8, 'vino', 0), (4, 7, 'vinos', 0), (5, 7, 'vino', 0);",
        );
        let served = |word_id: i64, limit: usize| -> Vec<(i64, String)> {
            content.sentences_for_word(word_id, limit).into_iter().map(|s| (s.id, s.form)).collect()
        };
        let these = |rows: &[(i64, &str)]| -> Vec<(i64, String)> { rows.iter().map(|(id, form)| (*id, form.to_string())).collect() };
        // confirmed ones first, in their own order; each with the token that
        // is the word in it; and never another word's sentence, or one too
        // short to show anything
        assert_eq!(served(7, 6), these(&[(2, "vino"), (4, "vinos"), (1, "vino")]));
        assert_eq!(served(7, 1), these(&[(2, "vino")]));
        assert_eq!(served(8, 6), these(&[(3, "vino")]));
        let first = content.sentences_for_word(7, 1).remove(0);
        assert_eq!((first.es.as_str(), first.en.as_deref()), ("¿Ustedes beben vino?", Some("Do you drink wine?")));
        // whose they are: both of them, the Spanish and the English
        let credits = |word_id: i64| -> Vec<String> { content.sentences_for_word(word_id, 6).into_iter().map(|s| s.credit.unwrap()).collect() };
        assert_eq!(credits(7), ["ana, luis · Tatoeba", "Wiktionary", "Tatoeba"]);
        assert_eq!(credits(8), ["ana · Tatoeba"]);
    }

    #[test]
    fn synonyms_come_by_the_meaning_they_share() {
        let content = ContentDb::scratch(
            "INSERT INTO words(id, lemma, lemma_key, pos, rank, gloss_en) VALUES
               (1, 'pasar', 'pasar', 'verb', 1, 'to pass; to happen'), (2, 'suceder', 'suceder', 'verb', 2, 'to happen (events)'),
               (3, 'cruzar', 'cruzar', 'verb', 3, 'to cross, to pass'), (4, 'ocurrir', 'ocurrir', 'verb', 4, 'to happen'),
               (5, 'mirar', 'mirar', 'verb', 5, 'to look');
             INSERT INTO synonyms(word_id, position, synonym_id, meaning) VALUES
               (1, 0, 3, 'to pass'), (1, 1, 4, 'to happen'), (1, 2, 2, 'to happen'), (2, 0, 1, 'to happen');",
        );
        let groups: Vec<(String, Vec<String>)> =
            content.synonyms(1).into_iter().map(|g| (g.meaning, g.words.into_iter().map(|w| w.lemma).collect())).collect();
        assert_eq!(groups, [("to pass".into(), vec!["cruzar".into()]), ("to happen".into(), vec!["ocurrir".into(), "suceder".into()])]);
        assert!(content.synonyms(5).is_empty());
        // and none of them is ever offered as a wrong answer for it
        let pasar = content.word(1).unwrap();
        for offered in [content.distractor_candidates(&pasar, 10), content.similar_words(&pasar, 10)] {
            assert_eq!(offered.iter().map(|w| w.lemma.as_str()).collect::<Vec<_>>(), ["mirar"]);
        }
    }

    #[test]
    fn phrases_are_found_as_typed_then_by_their_start_then_by_their_words() {
        let content = ContentDb::scratch(
            "INSERT INTO words(id, lemma, lemma_key, pos, rank, gloss_en) VALUES (1, 'vez', 'vez', 'noun', 1, 'time, occasion');
             INSERT INTO phrases(id, es, key, gloss_en, example_es, example_en) VALUES
               (1, 'otra vez', 'otra vez', 'again', NULL, NULL),
               (2, 'de una vez', 'de una vez', 'once and for all', '¡Dilo de una vez!', 'Say it once and for all!'),
               (3, 'una vez más', 'una vez mas', 'once again', NULL, NULL),
               (4, 'una vez', 'una vez', 'once', NULL, NULL);
             INSERT INTO phrase_words(word_id, phrase_id) VALUES (1, 3), (1, 2), (1, 1);",
        );
        let found = |query: &str| -> Vec<String> { content.search_phrases(query, 10).into_iter().map(|p| p.es).collect() };
        assert_eq!(found(" Una vez "), ["una vez", "una vez más", "de una vez"]);
        assert_eq!(found("una vez mas"), ["una vez más"]);
        assert_eq!(found("once and for all"), ["de una vez"]);
        // half a word is a start of one, not one in the middle
        assert_eq!(found("una v"), ["una vez más", "una vez"]);
        // a lone word has a card that lists its phrases
        assert!(found("vez").is_empty() && found("").is_empty());
        assert_eq!(content.search_phrases("una vez", 1).len(), 1);
        let on_the_card: Vec<String> = content.phrases_of(1, 2).into_iter().map(|p| p.es).collect();
        assert_eq!(on_the_card, ["otra vez", "de una vez"]);
    }

    #[test]
    fn one_letter_words_are_words_and_are_taught() {
        let content = bundled();
        let mut stmt = content.conn.prepare("SELECT lemma FROM words WHERE LENGTH(lemma) < 2 ORDER BY lemma").unwrap();
        let letters: Vec<String> = stmt.query_map([], |r| r.get(0)).unwrap().map(|r| r.unwrap()).collect();
        // The prepositions and conjunctions that are one letter long, and no
        // letter of the alphabet that subtitles happen to be full of ("x",
        // "r", "q"): those are kept out by the pipeline, not by a rule here.
        assert_eq!(letters, ["a", "e", "o", "u", "y"]);
        let taught: HashSet<String> = content.new_candidates(12_000, &HashSet::new()).into_iter().map(|w| w.lemma).collect();
        for letter in &letters {
            assert!(taught.contains(letter), "\"{letter}\" is never introduced");
        }
        // and they can be a wrong answer next to a word of their kind
        let ni = content.word(content.word_ids_by_lemma("ni")[0]).unwrap();
        let offered: Vec<String> = content.similar_words(&ni, 12_000).into_iter().map(|w| w.lemma).collect();
        assert!(offered.iter().any(|lemma| lemma == "o") && offered.iter().any(|lemma| lemma == "u"), "{offered:?}");
    }

    #[test]
    fn the_word_list_has_everyday_words_and_no_junk() {
        let content = bundled();
        let gloss = |lemma: &str| -> Option<String> {
            let ids = content.word_ids_by_lemma(lemma);
            ids.first().and_then(|id| content.word(*id)).and_then(|w| w.gloss_en)
        };
        // words that a list made from verb tables alone had lost to a verb
        for lemma in ["fuera", "vaya", "idea", "hotel", "ni", "ti"] {
            assert!(gloss(lemma).is_some_and(|g| !g.trim().is_empty()), "{lemma} is missing or has no meaning");
        }
        // names, English and forms of other words that had made it in
        for lemma in ["charles", "lindar", "to", "boy", "tenia"] {
            assert!(content.word_ids_by_lemma(lemma).is_empty(), "{lemma} is in the word list");
        }
        let patata = gloss("patata").unwrap_or_default();
        assert!(patata.starts_with("potato"), "patata: {patata}");
    }

    #[test]
    fn a_missing_or_damaged_content_db_is_an_error_not_a_panic() {
        let dir = std::env::temp_dir().join(format!("tilde_content_bad_{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        assert!(ContentDb::open(&dir.join("missing.db")).is_err());
        let junk = dir.join("junk.db");
        std::fs::write(&junk, b"this is not a database at all, just bytes").unwrap();
        assert!(ContentDb::open(&junk).is_err());

        // one page gone bad in the last table of a file that is fine
        let whole = std::fs::read(BUNDLED).unwrap();
        let mut bad = whole.clone();
        let at = bad.len() / 4096 * 3 / 4 * 4096;
        bad[at..at + 4096].fill(0xA5);
        let damaged = dir.join("damaged.db");
        std::fs::write(&damaged, &bad).unwrap();
        let e = ContentDb::open(&damaged).err().expect("is refused");
        assert!(e.contains("dañado") || e.contains("malformed"), "{e}");

        // and the dictionary of another Tilde
        let older = dir.join("older.db");
        std::fs::write(&older, &whole).unwrap();
        Connection::open(&older).unwrap().execute("UPDATE meta SET value = '4' WHERE key = 'version'", []).unwrap();
        let e = ContentDb::open(&older).err().expect("is refused");
        assert!(e.contains("versión 4") && e.contains(CONTENT_VERSION), "{e}");
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_form_is_looked_up_alone_as_in_the_index_of_them_all() {
        use tilde_core::srt::WordMatcher;
        let content = bundled();
        let index = content.form_index();
        let known = [
            "fui", "sé", "creo", "para", "niños", "vino", "como", "dame", "sobre", "casa", "té", "está", "nada", "vi",
            // without their accents, and with an "ñ" among them
            "murcielago", "añadio", "jamon", "cancion", "dimelo", "manana", "mañana", "nino", "salio", "avion",
        ];
        for form in known.iter().chain(["llama", "era", "espera", "baja"].iter()) {
            assert_eq!(content.lookup(form), index.lookup(form), "{form}");
            assert_eq!(content.knows(form), index.knows(form), "{form}");
        }
        assert!(content.lookup("xyz").is_empty() && content.lookup("").is_empty());
        // "me llama" is no flame, and "era" seldom an age; "casa" is a house
        let word = |form: &str| index.lookup(form).first().and_then(|id| content.word(*id)).map(|w| w.lemma);
        for (form, lemma) in [("llama", "llamar"), ("era", "ser"), ("casa", "casa"), ("llamas", "llamar"), ("vela", "vela")] {
            assert_eq!(word(form).as_deref(), Some(lemma), "{form}");
        }
    }
}
