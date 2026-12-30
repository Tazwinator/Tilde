//! Mini stories to read. Each is written for a player who has met about so
//! many words, with those words, and is a text file in `stories/`: what its
//! lines mean is in docs/ARCHITECTURE.md ("Stories").
//!
//! A form can be several words of the dictionary ("vino" is what somebody
//! did, or what is in the glass). Which one it is in a story was decided when
//! the story was written, and its file says so. `tests/stories.rs` holds
//! every file to that, to its level and to its tenses.

use crate::content::ContentDb;
use crate::reading::words_in;
use crate::tenses::{self, Tense, TenseSet};
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use tilde_core::types::{Bilingual, StoryInfo, StoryPiece, StoryQuestion, StorySentence};

/// The stories, easiest first, each by the name of its file. That is what a
/// story goes by in `finished`, so it never changes.
const FILES: &[(&str, &str)] = &[("eres-tu-hijo", include_str!("../stories/eres-tu-hijo.txt"))];

/// The numbers of words that stories are written for.
const LEVELS: [usize; 3] = [150, 500, 1200];

/// The share of its words to have met before a story is an easy read: fewer
/// than one in twenty is new. Advice, not a lock.
const READY: f64 = 0.95;

/// The kind a story goes by in `finished`, and in `events`.
pub const KIND: &str = "story";

/// What reading a story earns, and each question answered right at once.
const XP: i64 = 20;
const QUESTION_XP: i64 = 10;

/// The most that one reading counts for: a story left open is not being read.
pub const MS_CAP: i64 = 20 * 60 * 1000;

static STORIES: LazyLock<Vec<Story>> = LazyLock::new(|| {
    let story = |(id, file): &(&'static str, &str)| parse(id, file).unwrap_or_else(|e| panic!("stories/{id}.txt: {e}"));
    FILES.iter().map(story).collect()
});

pub fn all() -> &'static [Story] {
    &STORIES
}

pub fn by_id(id: &str) -> Option<&'static Story> {
    all().iter().find(|story| story.id == id)
}

pub struct Story {
    pub id: &'static str,
    title: Bilingual,
    about: Bilingual,
    /// How many words its reader has met.
    pub level: usize,
    /// The tenses its verbs are in.
    pub tenses: Vec<&'static Tense>,
    pub paragraphs: Vec<Vec<Sentence>>,
    pub questions: Vec<StoryQuestion>,
}

pub struct Sentence {
    pub text: Bilingual,
    pub pieces: Vec<Piece>,
}

/// A word of a sentence, or what stands between two of them.
pub struct Piece {
    pub text: String,
    /// The dictionary's word; none for a name, a space or a comma.
    pub lemma: Option<String>,
    pub is_word: bool,
    /// What it means here, where the dictionary would mislead ("hace buen
    /// tiempo" makes nothing), with the words that mean it together.
    pub note: Option<Bilingual>,
}

/// The words of a story by their ids in the dictionary.
pub type Ids = HashMap<&'static str, i64>;

impl Story {
    pub fn sentences(&self) -> impl Iterator<Item = &Sentence> {
        self.paragraphs.iter().flatten()
    }

    /// Its words, one after another.
    pub fn words(&self) -> impl Iterator<Item = &Piece> {
        self.sentences().flat_map(|s| &s.pieces).filter(|p| p.is_word)
    }

    pub fn ids(&'static self, content: &ContentDb) -> Ids {
        let lemmas: HashSet<&str> = self.words().filter_map(|w| w.lemma.as_deref()).collect();
        lemmas.into_iter().filter_map(|lemma| Some((lemma, *content.word_ids_by_lemma(lemma).first()?))).collect()
    }

    /// What the list says of it to a player who has met these words, has
    /// these tenses open, and last finished it then.
    pub fn info(&'static self, content: &ContentDb, met: &HashSet<i64>, open: TenseSet, finished: Option<i64>) -> StoryInfo {
        let ids = self.ids(content);
        let words = self.words().count();
        // a name is no word to learn
        let is_new = |w: &&Piece| w.lemma.as_deref().and_then(|lemma| ids.get(lemma)).is_some_and(|id| !met.contains(id));
        let known = 1.0 - self.words().filter(is_new).count() as f64 / words as f64;
        let closed: Vec<String> = self.tenses.iter().filter(|t| !open.has(t)).map(|t| t.key.to_string()).collect();
        StoryInfo {
            id: self.id.into(),
            title: self.title.clone(),
            about: self.about.clone(),
            level: self.level as i64,
            words: words as i64,
            known,
            ready: known >= READY && closed.is_empty(),
            closed_tenses: closed,
            finished_at: finished,
        }
    }

    /// Its text, for the screen.
    pub fn text(&'static self, ids: &Ids) -> Vec<Vec<StorySentence>> {
        let piece = |p: &Piece| StoryPiece {
            text: p.text.clone(),
            word_id: p.lemma.as_deref().and_then(|lemma| ids.get(lemma)).copied(),
            note: p.note.clone(),
        };
        let sentence = |s: &Sentence| StorySentence {
            es: s.text.es.clone(),
            en: s.text.en.clone(),
            pieces: s.pieces.iter().map(piece).collect(),
        };
        self.paragraphs.iter().map(|p| p.iter().map(sentence).collect()).collect()
    }

    /// What it earns, with so many questions answered right at once.
    pub fn xp(&self, correct: usize) -> i64 {
        XP + QUESTION_XP * correct as i64
    }
}

/// When the player last finished each story.
pub fn finished(conn: &Connection) -> HashMap<String, i64> {
    conn.prepare("SELECT id, MAX(ts) FROM finished WHERE kind = ?1 GROUP BY id")
        .and_then(|mut stmt| {
            let rows = stmt.query_map([KIND], |r| Ok((r.get(0)?, r.get(1)?)))?;
            rows.collect()
        })
        .unwrap_or_default()
}

// ---------------------------------------------------------------------------
// The files
// ---------------------------------------------------------------------------

/// The dictionary's word for each form that isn't one itself, or that is
/// another word here; `None` for a name.
type Meant = HashMap<String, Option<String>>;

/// A sentence as its file has it, before its words are looked up: that takes
/// the list at the end.
struct Draft {
    text: Bilingual,
    notes: Vec<Bilingual>,
    /// Where a form is another word than in the rest of the story.
    meant: Meant,
}

fn parse(id: &'static str, file: &str) -> Result<Story, String> {
    // (number, line), without the comments
    let mut lines = file.lines().enumerate().map(|(i, l)| (i + 1, l.trim_end())).filter(|(_, l)| !l.starts_with('#'));
    let mut section = "";
    let mut head: HashMap<&str, Bilingual> = HashMap::new();
    let mut paragraphs: Vec<Vec<Draft>> = vec![Vec::new()];
    // (question, the sentence that answers it)
    let mut questions: Vec<(StoryQuestion, String)> = Vec::new();
    let mut meant = Meant::new();

    while let Some((n, line)) = lines.next() {
        let at = |e: &str| format!("line {n}: {e}: {line}");
        // a text in Spanish has its English on the next line
        let mut text = |es: &str| match lines.next() {
            Some((_, next)) if next.starts_with("= ") => Ok(Bilingual { es: es.trim().into(), en: next[2..].trim().into() }),
            _ => Err(at("no English under it")),
        };
        // "key: value"
        let pair = |s: &'static str| line[s.len()..].split_once(':').map(|(a, b)| (a.trim(), b.trim())).ok_or_else(|| at("no colon in it"));
        if let Some(name) = line.strip_prefix("-- ") {
            section = name;
            continue;
        }
        match section {
            _ if line.is_empty() => {
                if section == "story" && paragraphs.last().is_some_and(|p| !p.is_empty()) {
                    paragraphs.push(Vec::new());
                }
            }
            "" => {
                let (key, value) = pair("")?;
                let value = if matches!(key, "title" | "about") { text(value)? } else { Bilingual { es: value.into(), en: String::new() } };
                head.insert(key, value);
            }
            "story" => {
                let paragraph = paragraphs.last_mut().expect("there is always one");
                if line.starts_with("~ ") {
                    let (es, en) = pair("~ ")?;
                    let sentence = paragraph.last_mut().ok_or_else(|| at("no sentence above it"))?;
                    sentence.notes.push(Bilingual { es: es.into(), en: en.into() });
                } else if line.starts_with("> ") {
                    let (lemma, forms) = pair("> ")?;
                    let sentence = paragraph.last_mut().ok_or_else(|| at("no sentence above it"))?;
                    add_forms(&mut sentence.meant, lemma, forms);
                } else {
                    paragraph.push(Draft { text: text(line)?, notes: Vec::new(), meant: Meant::new() });
                }
            }
            "questions" => {
                if let Some(option) = line.strip_prefix("+ ").or(line.strip_prefix("- ")) {
                    let option = text(option)?;
                    let (question, _) = questions.last_mut().ok_or_else(|| at("no question above it"))?;
                    if line.starts_with('+') {
                        question.answer_index = question.options.len() as i32;
                    }
                    question.options.push(option);
                } else if let Some(sentence) = line.strip_prefix("@ ") {
                    questions.last_mut().ok_or_else(|| at("no question above it"))?.1 = sentence.into();
                } else {
                    let question = StoryQuestion { question: text(line)?, options: Vec::new(), answer_index: -1, because: Bilingual::default() };
                    questions.push((question, String::new()));
                }
            }
            "words" => {
                let (lemma, forms) = pair("")?;
                add_forms(&mut meant, lemma, forms);
            }
            _ => return Err(at("no such section")),
        }
    }
    paragraphs.retain(|p| !p.is_empty());

    let used: HashSet<String> = paragraphs.iter().flatten().flat_map(|d| forms_in(&d.text.es)).collect();
    if let Some(form) = meant.keys().find(|form| !used.contains(*form)) {
        return Err(format!("\"{form}\" is among its words and not in its text"));
    }
    let because = |sentence: &str| paragraphs.iter().flatten().map(|d| &d.text).find(|text| text.es == sentence);
    let questions = questions
        .into_iter()
        .map(|(mut question, sentence)| {
            question.because = because(&sentence).ok_or_else(|| format!("no such sentence for a question: {sentence}"))?.clone();
            Ok(question)
        })
        .collect::<Result<_, String>>()?;
    let mut value = |key: &str| head.remove(key).ok_or_else(|| format!("no {key}"));
    Ok(Story {
        id,
        title: value("title")?,
        about: value("about")?,
        level: value("level")?.es.parse().ok().filter(|level| LEVELS.contains(level)).ok_or("no such level")?,
        tenses: {
            let keys = value("tenses")?.es;
            let tense = |key: &str| tenses::by_key(key.trim()).ok_or_else(|| format!("no such tense: {key}"));
            keys.split(',').map(tense).collect::<Result<_, _>>()?
        },
        questions,
        paragraphs: paragraphs
            .into_iter()
            .map(|p| p.into_iter().map(|draft| draft.finish(&meant)).collect())
            .collect::<Result<_, _>>()?,
    })
}

/// "ser: eres soy". The names are the words of "-".
fn add_forms(meant: &mut Meant, lemma: &str, forms: &str) {
    for form in forms.split_whitespace() {
        meant.insert(form.to_lowercase(), (lemma != "-").then(|| lemma.to_string()));
    }
}

fn forms_in(text: &str) -> Vec<String> {
    words_in(text).into_iter().map(|(_, word)| word.to_lowercase()).collect()
}

impl Draft {
    /// Cuts the sentence up into its words and what is between them.
    fn finish(self, meant: &Meant) -> Result<Sentence, String> {
        let es = &self.text.es;
        let forms = forms_in(es);
        let mut notes: Vec<Option<&Bilingual>> = vec![None; forms.len()];
        for note in &self.notes {
            let run = forms_in(&note.es);
            let at = (0..forms.len()).find(|&i| forms[i..].starts_with(&run) && notes[i].is_none());
            let at = at.filter(|_| !run.is_empty()).ok_or_else(|| format!("a note on «{}», which is not in: {es}", note.es))?;
            notes[at..at + run.len()].fill(Some(note));
        }
        let mut pieces = Vec::with_capacity(forms.len() * 2 + 1);
        let between = |pieces: &mut Vec<Piece>, text: &str| {
            if !text.is_empty() {
                pieces.push(Piece { text: text.into(), lemma: None, is_word: false, note: None });
            }
        };
        let mut end = 0;
        for (((at, word), form), note) in words_in(es).into_iter().zip(&forms).zip(notes) {
            between(&mut pieces, &es[end..at]);
            end = at + word.len();
            let lemma = match self.meant.get(form).or_else(|| meant.get(form)) {
                Some(meant) => meant.clone(),
                None => Some(form.clone()),
            };
            pieces.push(Piece { text: word.into(), lemma, is_word: true, note: note.cloned() });
        }
        between(&mut pieces, &es[end..]);
        Ok(Sentence { text: self.text, pieces })
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
# a comment
title: El vino
= The wine
about: Uno.
= One.
level: 500
tenses: presente, pretérito

-- story

Ana vino tarde, y no hay pan.
= Ana came late, and there is no bread.
~ no hay: there is no
> venir: vino

—¿Qué?
= \"What?\"
Hay vino.
= There's wine.

-- questions

¿Qué no hay?
= What isn't there?
- Vino.
= Wine.
+ Pan.
= Bread.
@ Ana vino tarde, y no hay pan.

-- words
-: Ana
haber: hay
";

    #[test]
    fn a_story_is_read_from_its_file() {
        let story = parse("vino", SAMPLE).unwrap();
        assert_eq!((story.title.es.as_str(), story.title.en.as_str(), story.level), ("El vino", "The wine", 500));
        assert_eq!(story.tenses.iter().map(|t| t.key).collect::<Vec<_>>(), ["presente", "pretérito"]);
        assert_eq!(story.paragraphs.iter().map(Vec::len).collect::<Vec<_>>(), [1, 2]);

        // cut up, a sentence is still what it was
        for sentence in story.sentences() {
            assert_eq!(sentence.pieces.iter().map(|p| p.text.as_str()).collect::<String>(), sentence.text.es);
        }
        let words: Vec<(&str, Option<&str>, Option<&str>)> =
            story.words().map(|w| (w.text.as_str(), w.lemma.as_deref(), w.note.as_ref().map(|n| n.en.as_str()))).collect();
        assert_eq!(
            words,
            [
                ("Ana", None, None),
                ("vino", Some("venir"), None),
                ("tarde", Some("tarde"), None),
                ("y", Some("y"), None),
                ("no", Some("no"), Some("there is no")),
                ("hay", Some("haber"), Some("there is no")),
                ("pan", Some("pan"), None),
                ("Qué", Some("qué"), None),
                ("Hay", Some("haber"), None),
                ("vino", Some("vino"), None),
            ]
        );
        let question = &story.questions[0];
        assert_eq!((question.options.len(), question.answer_index), (2, 1));
        assert_eq!(question.because.en, "Ana came late, and there is no bread.");
    }

    #[test]
    fn a_file_with_a_mistake_says_where() {
        let broken = |from: &str, to: &str| parse("vino", &SAMPLE.replacen(from, to, 1)).err().unwrap_or_default();
        assert_eq!(broken("= There's wine.\n", ""), "line 18: no English under it: Hay vino.");
        assert!(broken("~ no hay", "~ sí hay").contains("sí hay"));
        assert!(broken("@ Ana", "@ Eva").contains("Eva vino"));
        assert!(broken("haber: hay", "haber: hay ha").contains("\"ha\" is among its words"));
        assert!(broken("level: 500", "level: 501").contains("level"));
        assert!(broken("presente,", "presente y").contains("presente y"));
        assert!(broken("-- words", "-- wrods").contains("no such section"));
        assert!(broken("about: Uno.\n= One.\n", "").contains("no about"));
    }
}
