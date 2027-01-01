//! Content database schema and writer.

use crate::lexicon::{Lemma, Synonym};
use crate::phrases::Kept;
use crate::sentences::Picked;
use rusqlite::{params, Connection};
use std::path::Path;
use tilde_core::{search_key, CONTENT_VERSION};

const SCHEMA: &str = "
CREATE TABLE meta(key TEXT PRIMARY KEY, value TEXT NOT NULL);
CREATE TABLE words(
  id INTEGER PRIMARY KEY,
  lang TEXT NOT NULL DEFAULT 'es',
  lemma TEXT NOT NULL,
  lemma_key TEXT NOT NULL,  -- tilde_core::search_key(lemma): what a search is matched against
  pos TEXT,
  rank INTEGER NOT NULL,
  gloss_en TEXT,
  gloss_es TEXT,
  gender TEXT,   -- of a noun: 'm', 'f', or 'mf' for one that takes either
  article TEXT,  -- the one it is learned with: 'el', 'la', 'el/la', 'los', 'las'
  ipa TEXT,      -- how it is said in Spain, '/ˈkasa/'
  region TEXT,   -- 'latam' when every sense is labelled as used outside Spain
  register TEXT, -- a word for the 18+ sessions: 'vulgar', or 'slur' when it insults people for what they are
  homograph INTEGER NOT NULL DEFAULT 0  -- 1 when it is written like a form of a commoner word, and mostly is that: 'llama'
);
CREATE TABLE merged(  -- words that were in the list once, and are part of another word now
  id INTEGER PRIMARY KEY,
  word_id INTEGER NOT NULL REFERENCES words(id));
CREATE UNIQUE INDEX idx_words_rank ON words(rank);
CREATE UNIQUE INDEX idx_words_lemma ON words(lemma COLLATE NOCASE);
CREATE INDEX idx_words_key ON words(lemma_key);
CREATE TABLE forms(
  form TEXT NOT NULL,
  word_id INTEGER NOT NULL REFERENCES words(id),
  tag TEXT NOT NULL DEFAULT '',  -- '', 'plural', 'feminine plural', 'participio', 'tense|person'
  PRIMARY KEY(form, word_id, tag)) WITHOUT ROWID;
CREATE INDEX idx_forms_word ON forms(word_id);
CREATE TABLE form_keys(  -- search keys of forms whose key differs from the form itself
  key TEXT NOT NULL,
  word_id INTEGER NOT NULL REFERENCES words(id),
  PRIMARY KEY(key, word_id)) WITHOUT ROWID;
CREATE TABLE conjugations(
  word_id INTEGER NOT NULL REFERENCES words(id),
  tense TEXT NOT NULL,
  person TEXT NOT NULL,  -- '' for gerundio and participio
  form TEXT NOT NULL,
  PRIMARY KEY(word_id, tense, person)) WITHOUT ROWID;
CREATE TABLE sentences(
  id INTEGER PRIMARY KEY,
  lang TEXT NOT NULL DEFAULT 'es',
  es TEXT NOT NULL,
  en TEXT,
  source TEXT NOT NULL,     -- 'tatoeba' or 'wiktionary'
  reference TEXT NOT NULL,  -- its number on Tatoeba, or the Wiktionary entry
  author TEXT,              -- who wrote it, where the source says
  en_reference TEXT,        -- the same of the English, on Tatoeba
  en_author TEXT,
  register TEXT);           -- 'vulgar' when only the 18+ sessions may show it
CREATE TABLE sentence_links(
  sentence_id INTEGER NOT NULL REFERENCES sentences(id),
  word_id INTEGER NOT NULL REFERENCES words(id),
  form TEXT NOT NULL DEFAULT '',      -- the token, lowercased, that is this word in the sentence
  quality INTEGER NOT NULL DEFAULT 1, -- 0 = the English shows this word's gloss
  PRIMARY KEY(sentence_id, word_id)) WITHOUT ROWID;
CREATE INDEX idx_sentence_links_word ON sentence_links(word_id, quality, sentence_id);
CREATE TABLE synonyms(  -- both ways round
  word_id INTEGER NOT NULL REFERENCES words(id),
  position INTEGER NOT NULL,
  synonym_id INTEGER NOT NULL REFERENCES words(id),
  meaning TEXT NOT NULL,  -- the part of the word's gloss_en it is a synonym in
  PRIMARY KEY(word_id, position)) WITHOUT ROWID;
CREATE TABLE phrases(  -- 'echar de menos', commonest first
  id INTEGER PRIMARY KEY,
  es TEXT NOT NULL UNIQUE,
  key TEXT NOT NULL,  -- tilde_core::search_key(es)
  gloss_en TEXT NOT NULL,
  example_es TEXT,
  example_en TEXT,
  source TEXT,        -- of the example: see sentences
  reference TEXT,
  author TEXT,
  en_reference TEXT,
  en_author TEXT,
  register TEXT);     -- 'vulgar' when only the 18+ sessions may show it
CREATE TABLE phrase_words(  -- the words a phrase is shown with
  word_id INTEGER NOT NULL REFERENCES words(id),
  phrase_id INTEGER NOT NULL REFERENCES phrases(id),
  PRIMARY KEY(word_id, phrase_id)) WITHOUT ROWID;
";

/// Everything the database holds.
#[derive(Default)]
pub struct Content<'a> {
    /// In frequency order, so `rank` is the position (1 = most common).
    pub words: &'a [Lemma],
    /// `ids[i]` is the stable id of `words[i]` (see `ids.rs`), which is what
    /// every other table refers to.
    pub ids: &'a [i64],
    pub sentences: &'a [Picked],
    /// word id → its synonyms, in the order to show them
    pub synonyms: &'a [(i64, Vec<Synonym>)],
    pub phrases: &'a [Kept],
    /// (id of a word that is none any more, id of the one it is part of)
    pub merged: &'a [(i64, i64)],
    pub meta: &'a [(&'a str, String)],
}

/// Writes the database next to `out` and renames it into place once complete.
pub fn write(out: &Path, content: &Content) -> Result<(), String> {
    let (words, ids) = (content.words, content.ids);
    if ids.len() != words.len() {
        return Err(format!("{} ids for {} words", ids.len(), words.len()));
    }
    let tmp = out.with_extension("db.tmp");
    let _ = std::fs::remove_file(&tmp);
    build(&tmp, content).map_err(|e| format!("write {}: {e}", tmp.display()))?;
    std::fs::rename(&tmp, out).map_err(|e| format!("rename to {}: {e}", out.display()))
}

/// The words of an existing content database, to check a build against.
pub fn read_words(path: &Path) -> rusqlite::Result<Vec<crate::ids::Listed>> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    let mut stmt = conn.prepare(
        "SELECT lemma, id, rank, COALESCE(gloss_en, ''), article, gloss_es,
           (SELECT es FROM sentence_links l JOIN sentences s ON s.id = sentence_id
            WHERE word_id = words.id AND s.register IS NULL
            ORDER BY quality, sentence_id LIMIT 1)
         FROM words ORDER BY rank",
    )?;
    let rows = stmt.query_map([], |r| {
        Ok(crate::ids::Listed {
            lemma: r.get(0)?,
            id: r.get(1)?,
            rank: r.get(2)?,
            gloss: r.get(3)?,
            article: r.get(4)?,
            definition: r.get(5)?,
            example: r.get(6)?,
        })
    })?;
    rows.collect()
}

/// How many sentences an existing content database has.
pub fn count_sentences(path: &Path) -> rusqlite::Result<usize> {
    let conn = Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
    conn.query_row("SELECT COUNT(*) FROM sentences", [], |r| r.get::<_, i64>(0))
        .map(|n| n as usize)
}

/// What the source doesn't say is NULL.
fn known(text: &str) -> Option<&str> {
    Some(text).filter(|t| !t.is_empty())
}

fn build(path: &Path, content: &Content) -> rusqlite::Result<()> {
    {
        let mut conn = Connection::open(path)?;
        conn.execute_batch("PRAGMA journal_mode=OFF; PRAGMA synchronous=OFF;")?;
        conn.execute_batch(SCHEMA)?;
        let tx = conn.transaction()?;
        {
            let mut word = tx.prepare(
                "INSERT INTO words(
                   id, lemma, lemma_key, pos, rank, gloss_en, gloss_es,
                   gender, article, ipa, region, register, homograph)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12, ?13)",
            )?;
            let mut form =
                tx.prepare("INSERT OR IGNORE INTO forms(form, word_id, tag) VALUES (?1, ?2, ?3)")?;
            let mut form_key =
                tx.prepare("INSERT OR IGNORE INTO form_keys(key, word_id) VALUES (?1, ?2)")?;
            let mut conj = tx.prepare(
                "INSERT INTO conjugations(word_id, tense, person, form) VALUES (?1, ?2, ?3, ?4)",
            )?;
            for (i, (w, id)) in content.words.iter().zip(content.ids).enumerate() {
                let rank = i as i64 + 1;
                word.execute(params![
                    id,
                    w.lemma,
                    search_key(&w.lemma),
                    w.pos,
                    rank,
                    w.gloss,
                    w.gloss_es,
                    w.gender,
                    w.article,
                    w.ipa,
                    w.region,
                    w.register,
                    crate::lexicon::mostly_another(&w.lemma)
                ])?;
                for (f, tag) in &w.forms {
                    form.execute(params![f, id, tag])?;
                    // a form that is its own key ("tengo") is found in
                    // `forms`; only the others ("tendrá") need a row
                    let key = search_key(f);
                    if key != *f {
                        form_key.execute(params![key, id])?;
                    }
                }
                for c in &w.conjugations {
                    conj.execute(params![id, c.tense, c.person, c.form])?;
                }
            }
            let mut merged = tx.prepare("INSERT INTO merged(id, word_id) VALUES (?1, ?2)")?;
            for (id, word_id) in content.merged {
                merged.execute(params![id, word_id])?;
            }
            let mut sentence = tx.prepare(
                "INSERT INTO sentences(
                   es, en, source, reference, author, en_reference, en_author, register)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8)",
            )?;
            let mut link = tx.prepare(
                "INSERT OR IGNORE INTO sentence_links(sentence_id, word_id, form, quality)
                 VALUES (?1, ?2, ?3, ?4)",
            )?;
            for s in content.sentences {
                sentence.execute(params![
                    s.es,
                    s.en,
                    s.credit.source,
                    s.credit.reference,
                    known(&s.credit.author),
                    known(&s.credit.en_reference),
                    known(&s.credit.en_author),
                    s.adult.then_some("vulgar")
                ])?;
                let sid = tx.last_insert_rowid();
                for l in &s.links {
                    link.execute(params![sid, l.word_id, l.form, l.quality])?;
                }
            }
            let mut synonym = tx
                .prepare("INSERT INTO synonyms(word_id, position, synonym_id, meaning) VALUES (?1, ?2, ?3, ?4)")?;
            for (word_id, others) in content.synonyms {
                for (i, other) in others.iter().enumerate() {
                    synonym.execute(params![word_id, i as i64, other.id, other.meaning])?;
                }
            }
            let mut phrase = tx.prepare(
                "INSERT INTO phrases(
                   id, es, key, gloss_en, example_es, example_en,
                   source, reference, author, en_reference, en_author, register)
                 VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7, ?8, ?9, ?10, ?11, ?12)",
            )?;
            let mut phrase_word =
                tx.prepare("INSERT INTO phrase_words(word_id, phrase_id) VALUES (?1, ?2)")?;
            for (i, p) in content.phrases.iter().enumerate() {
                let id = i as i64 + 1;
                let key = search_key(&p.text);
                let register = p.adult.then_some("vulgar");
                phrase.execute(params![
                    id,
                    p.text,
                    key,
                    p.gloss,
                    p.example.es,
                    p.example.en,
                    p.example.credit.source,
                    p.example.credit.reference,
                    known(&p.example.credit.author),
                    known(&p.example.credit.en_reference),
                    known(&p.example.credit.en_author),
                    register
                ])?;
                for word_id in &p.word_ids {
                    phrase_word.execute(params![word_id, id])?;
                }
            }
            let mut m = tx.prepare("INSERT INTO meta(key, value) VALUES (?1, ?2)")?;
            m.execute(params!["version", CONTENT_VERSION])?;
            for (k, v) in content.meta {
                m.execute(params![k, v])?;
            }
        }
        tx.commit()?;
        // one self-contained file: WAL side files can't be created next to a
        // read-only installed resource
        conn.execute_batch("PRAGMA journal_mode=DELETE; VACUUM;")?;
    }
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sentences::{Credit, Link, Pair};

    fn lemma(word: &str) -> Lemma {
        Lemma {
            lemma: word.to_string(),
            pos: "noun".to_string(),
            gloss: "gloss".to_string(),
            passed_over: None,
            gloss_es: None,
            gender: None,
            article: None,
            ipa: None,
            synonyms: Vec::new(),
            region: None,
            register: None,
            forms: vec![(word.to_string(), String::new())],
            conjugations: Vec::new(),
            voseo: Vec::new(),
        }
    }

    fn scratch(name: &str) -> std::path::PathBuf {
        std::env::temp_dir().join(format!("tilde_pipeline_{}_{name}.db", std::process::id()))
    }

    #[test]
    fn write_uses_given_ids_not_positions() {
        let out = scratch("ids");
        let words = [lemma("casa"), lemma("perro")];
        let link = |word_id, form: &str, quality| Link {
            word_id,
            form: form.into(),
            quality,
        };
        let picked = [
            Picked {
                es: "El perro duerme.".into(),
                en: "The dog sleeps.".into(),
                links: vec![link(3, "perro", 0)],
                credit: Credit::default(),
                adult: false,
            },
            Picked {
                es: "Perros en casa.".into(),
                en: "Pets indoors.".into(),
                links: vec![link(3, "perros", 1), link(7, "casa", 1)],
                credit: Credit::default(),
                adult: false,
            },
        ];
        let content = Content {
            words: &words,
            ids: &[7, 3],
            sentences: &picked,
            ..Content::default()
        };
        write(&out, &content).unwrap();

        let conn = Connection::open(&out).unwrap();
        let rows = |sql: &str| -> Vec<(String, i64)> {
            let mut stmt = conn.prepare(sql).unwrap();
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            rows.map(|r| r.unwrap()).collect()
        };
        assert_eq!(
            rows("SELECT lemma, id * 100 + rank FROM words ORDER BY rank"),
            [("casa".to_string(), 701), ("perro".to_string(), 302)]
        );
        assert_eq!(
            rows("SELECT form, word_id FROM forms ORDER BY form"),
            [("casa".to_string(), 7), ("perro".to_string(), 3)]
        );
        assert_eq!(
            rows(
                "SELECT es || '|' || form, word_id * 10 + quality
                 FROM sentences JOIN sentence_links ON sentence_id = id
                 ORDER BY sentence_id, word_id"
            ),
            [
                ("El perro duerme.|perro".to_string(), 30),
                ("Perros en casa.|perros".to_string(), 31),
                ("Perros en casa.|casa".to_string(), 71)
            ]
        );
        // a word's examples are read confirmed ones first, off the index
        let plan: Vec<String> = conn
            .prepare(
                "EXPLAIN QUERY PLAN SELECT sentence_id, form FROM sentence_links
                 WHERE word_id = 3 ORDER BY quality, sentence_id",
            )
            .unwrap()
            .query_map([], |r| r.get(3))
            .unwrap()
            .map(|r| r.unwrap())
            .collect();
        assert!(
            plan.len() == 1 && plan[0].contains("idx_sentence_links_word"),
            "{plan:?}"
        );
        assert_eq!(
            rows("SELECT value, 0 FROM meta WHERE key = 'version'"),
            [("5".to_string(), 0)]
        );
        drop(conn);
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn writes_what_a_card_shows_beside_the_meaning() {
        let out = scratch("extras");
        let mut agua = lemma("agua");
        (agua.gender, agua.article) = (Some("f"), Some("el"));
        agua.ipa = Some("/ˈaɡwa/".into());
        let words = [agua, lemma("perro")];
        let picked = [Picked {
            es: "El agua está fría.".into(),
            en: "The water is cold.".into(),
            links: Vec::new(),
            credit: Credit {
                source: "tatoeba",
                reference: "42".into(),
                author: "ana".into(),
                en_reference: "43".into(),
                en_author: "bob".into(),
            },
            adult: false,
        }];
        let synonym = |id| Synonym {
            id,
            meaning: "water".into(),
        };
        let phrases = [Kept {
            text: "Más claro que el agua".into(),
            gloss: "crystal clear".into(),
            example: Pair {
                es: "Es más claro que el agua.".into(),
                en: "It's crystal clear.".into(),
                ..Pair::default()
            },
            uses: 3,
            word_ids: vec![7],
            adult: false,
        }];
        let content = Content {
            words: &words,
            ids: &[7, 3],
            sentences: &picked,
            synonyms: &[(7, vec![synonym(3)]), (3, vec![synonym(7)])],
            phrases: &phrases,
            ..Content::default()
        };
        write(&out, &content).unwrap();
        let conn = Connection::open(&out).unwrap();
        let row = |sql: &str| -> String {
            let sql = format!("SELECT GROUP_CONCAT(x, '; ') FROM ({sql})");
            conn.query_row(&sql, [], |r| r.get(0)).unwrap()
        };
        assert_eq!(
            row("SELECT CONCAT_WS(' ', article, lemma, gender, ipa) AS x FROM words ORDER BY rank"),
            "el agua f /ˈaɡwa/; perro"
        );
        assert_eq!(
            row("SELECT CONCAT_WS(' ', source, reference, author) AS x FROM sentences"),
            "tatoeba 42 ana"
        );
        assert_eq!(
            row("SELECT CONCAT_WS(' ', word_id, synonym_id, meaning) AS x FROM synonyms ORDER BY word_id"),
            "3 7 water; 7 3 water"
        );
        assert_eq!(
            row("SELECT CONCAT_WS('|', key, gloss_en, word_id) AS x FROM phrases JOIN phrase_words ON phrase_id = id"),
            "mas claro que el agua|crystal clear|7"
        );
        drop(conn);
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn writes_what_only_the_adult_sessions_may_show() {
        let out = scratch("register");
        let (mut joder, mut furcia) = (lemma("joder"), lemma("furcia"));
        (joder.register, furcia.register) = (Some("vulgar"), Some("slur"));
        let words = [lemma("casa"), joder, furcia];
        let sentence = |es: &str, adult| Picked {
            es: es.into(),
            en: String::new(),
            links: Vec::new(),
            credit: Credit::default(),
            adult,
        };
        let phrase = |text: &str, adult| Kept {
            text: text.into(),
            gloss: String::new(),
            example: Pair::default(),
            uses: 3,
            word_ids: Vec::new(),
            adult,
        };
        let content = Content {
            words: &words,
            ids: &[1, 2, 3],
            sentences: &[sentence("En casa.", false), sentence("¡Joder!", true)],
            phrases: &[phrase("en casa", false), phrase("que te jodan", true)],
            ..Content::default()
        };
        write(&out, &content).unwrap();
        let conn = Connection::open(&out).unwrap();
        let marked = |table: &str, text: &str| -> String {
            let sql = format!(
                "SELECT GROUP_CONCAT({text} || ' ' || IFNULL(register, '-'), '; ') FROM {table}"
            );
            conn.query_row(&sql, [], |r| r.get(0)).unwrap()
        };
        assert_eq!(
            marked("words", "lemma"),
            "casa -; joder vulgar; furcia slur"
        );
        assert_eq!(marked("sentences", "es"), "En casa. -; ¡Joder! vulgar");
        assert_eq!(marked("phrases", "es"), "en casa -; que te jodan vulgar");
        drop(conn);
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn writes_search_keys() {
        let out = scratch("keys");
        let mut nino = lemma("niño");
        nino.forms.push(("niños".to_string(), "plural".to_string()));
        let mut tener = lemma("tener");
        for (form, tag) in [
            ("tengo", "presente|yo"),
            ("tendrá", "futuro|él"),
            // one key for two forms of a word is one row
            ("tendrá", "futuro|usted"),
        ] {
            tener.forms.push((form.to_string(), tag.to_string()));
        }
        let content = Content {
            words: &[nino, tener],
            ids: &[186, 15],
            ..Content::default()
        };
        write(&out, &content).unwrap();

        let conn = Connection::open(&out).unwrap();
        let rows = |sql: &str| -> Vec<(String, i64)> {
            let mut stmt = conn.prepare(sql).unwrap();
            let rows = stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?))).unwrap();
            rows.map(|r| r.unwrap()).collect()
        };
        assert_eq!(
            rows("SELECT lemma_key, id FROM words ORDER BY rank"),
            [("nino".to_string(), 186), ("tener".to_string(), 15)]
        );
        // only forms whose key differs from the form: "tengo" and "tener"
        // are found in `forms` as they are
        assert_eq!(
            rows("SELECT key, word_id FROM form_keys ORDER BY key"),
            [
                ("nino".to_string(), 186),
                ("ninos".to_string(), 186),
                ("tendra".to_string(), 15)
            ]
        );
        // a search by key has to use the index, not scan 12,000 lemmas
        let plan: String = conn
            .query_row(
                "EXPLAIN QUERY PLAN SELECT id FROM words WHERE lemma_key = 'nino'",
                [],
                |r| r.get(3),
            )
            .unwrap();
        assert!(plan.contains("idx_words_key"), "{plan}");
        drop(conn);
        let _ = std::fs::remove_file(&out);
    }

    #[test]
    fn write_rejects_mismatched_ids_and_duplicate_lemmas() {
        let out = scratch("bad");
        fn content(words: &[Lemma]) -> Content<'_> {
            Content {
                words,
                ids: &[1, 2],
                ..Content::default()
            }
        }
        assert!(write(&out, &content(&[lemma("casa")])).is_err());
        // the registry is keyed by lemma, so two rows for one lemma can't be allowed
        assert!(write(&out, &content(&[lemma("casa"), lemma("Casa")])).is_err());
        assert!(!out.exists());
        let _ = std::fs::remove_file(out.with_extension("db.tmp"));
    }
}
