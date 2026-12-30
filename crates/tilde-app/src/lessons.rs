//! The grammar lessons. Each is a text file in `lessons/`, built into the
//! app: half a screen of simple Spanish, and the questions that practise it.
//!
//! A file is read line by line, and the first character says what a line is.
//! Every Spanish text has its English on the line below it, after `=`.
//!
//! ```text
//! # Ser o estar                 the title
//! = Ser or estar
//! opens: perfecto               the verb tense it opens, if it is about one
//!
//! Con *ser* decimos qué es.     a paragraph; *this* stands out on screen
//! = With *ser* we say what it is.
//! - Ana *es* mi amiga.          an example of the paragraph above it
//! = Ana is my friend.
//!
//! ## ser-que-es                 what the questions below it are about
//!
//! ? Tom [es] mi amigo.          a question: what goes in the gap?
//! = Tom is my friend.
//! x está / eres / estás         the wrong answers
//! @ 576768 Shishir              the sentence's number on Tatoeba, and author
//! ! Decimos quién es Tom.       why the right answer is right
//! = We are saying who Tom is.
//! ```
//!
//! A question whose sentence has no gap asks what the sentence means, and its
//! wrong answers are in English.
//!
//! What questions are about, a point, has review dates of its own: its name
//! is the key of its row in `items`, so it stays as it is once players have
//! it. Every sentence is one of the word database, which is how Tilde knows
//! who can read it.

use crate::tenses::{self, Tense};
use rusqlite::Connection;
use std::collections::HashSet;
use std::sync::LazyLock;
use tilde_core::types::{Bilingual, LessonPart};

/// The kind a lesson goes by in `finished`.
pub const KIND: &str = "lesson";

/// The kind that what a lesson teaches goes by in `items`.
pub const POINT: &str = "grammar";

/// The lessons, in the order to take them in.
const FILES: &[(&str, &str)] = &[("ser-estar", include_str!("../lessons/ser-estar.txt"))];

#[derive(Debug)]
pub struct Lesson {
    pub id: String,
    pub title: Bilingual,
    /// The tense that opens when the lesson is finished.
    pub opens: Option<&'static Tense>,
    pub parts: Vec<LessonPart>,
    pub questions: Vec<Question>,
}

#[derive(Debug)]
pub struct Question {
    pub point: String,
    /// The sentence, whole.
    pub es: String,
    pub en: String,
    /// The part of `es` to fill in, in bytes; none if the question is what
    /// the sentence means.
    pub gap: Option<std::ops::Range<usize>>,
    pub wrong: Vec<String>,
    /// The sentence's number on Tatoeba, and who wrote it there.
    pub number: i64,
    pub author: String,
    pub why: Bilingual,
}

impl Question {
    /// The right answer.
    pub fn right(&self) -> &str {
        self.gap.clone().map_or(&self.en, |gap| &self.es[gap])
    }
}

impl Lesson {
    /// What it teaches, each point once, in the order of the file.
    pub fn points(&self) -> Vec<&str> {
        let mut points: Vec<&str> = Vec::new();
        for question in &self.questions {
            if !points.contains(&question.point.as_str()) {
                points.push(&question.point);
            }
        }
        points
    }

    /// Who wrote its sentences, each once.
    pub fn authors(&self) -> Vec<String> {
        let mut authors: Vec<String> = self.questions.iter().map(|q| q.author.clone()).collect();
        authors.sort_by_key(|author| author.to_lowercase());
        authors.dedup();
        authors
    }
}

/// Every lesson, in order. A file that can't be read is a mistake in Tilde,
/// and the tests read them all.
pub fn all() -> &'static [Lesson] {
    static LESSONS: LazyLock<Vec<Lesson>> = LazyLock::new(|| {
        let read = |(id, text): &(&str, &str)| parse(id, text).unwrap_or_else(|e| panic!("lessons/{id}.txt: {e}"));
        FILES.iter().map(read).collect()
    });
    &LESSONS
}

pub fn by_id(id: &str) -> Option<&'static Lesson> {
    all().iter().find(|lesson| lesson.id == id)
}

/// Every question there is about a point.
pub fn questions_about(point: &str) -> impl Iterator<Item = &'static Question> + '_ {
    all().iter().flat_map(|lesson| &lesson.questions).filter(move |q| q.point == point)
}

/// The ids of the lessons this player has finished.
pub fn finished(conn: &Connection) -> HashSet<String> {
    conn.prepare("SELECT DISTINCT id FROM finished WHERE kind = ?1")
        .and_then(|mut stmt| stmt.query_map([KIND], |r| r.get(0))?.collect())
        .unwrap_or_default()
}

/// Notes that the player got through a lesson, with the share of its
/// questions answered right, and opens its tense. The tense if that was
/// closed until now.
pub fn finish(conn: &Connection, lesson: &Lesson, score: f64) -> rusqlite::Result<Option<&'static Tense>> {
    // the tense first: if only one of the two can be saved, the lesson is
    // still there to be finished
    let opened = lesson.opens.filter(|tense| !tenses::open(conn).has(tense));
    if let Some(tense) = opened {
        tenses::set_open(conn, tense, Some(score))?;
    }
    conn.execute(
        "INSERT INTO finished(kind, id, ts, score) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![KIND, lesson.id, crate::deck::now() as i64, score],
    )?;
    Ok(opened)
}

/// Reads a lesson's file. The error says which line it is about.
pub(crate) fn parse(id: &str, text: &str) -> Result<Lesson, String> {
    let mut lines = text.lines().enumerate().map(|(i, line)| (i + 1, line.trim())).filter(|(_, line)| !line.is_empty()).peekable();
    let mut title = None;
    let mut opens = None;
    let mut parts: Vec<LessonPart> = Vec::new();
    let mut point: Option<String> = None;
    let mut questions: Vec<Question> = Vec::new();
    while let Some((at, line)) = lines.next() {
        // what comes on the next line, after `mark`
        let mut next = |mark: &str, what: &str| match lines.next_if(|(_, line)| line.starts_with(mark)) {
            Some((_, line)) => Ok(line[mark.len()..].trim().to_string()),
            None => Err(format!("line {at}: {what} (\"{mark}\") is missing below it")),
        };
        if let Some(name) = line.strip_prefix("## ") {
            point = Some(name.trim().into());
        } else if let Some(es) = line.strip_prefix("# ") {
            title = Some(Bilingual { es: es.trim().into(), en: next("= ", "the English")? });
        } else if let Some(key) = line.strip_prefix("opens: ") {
            opens = Some(tenses::by_key(key.trim()).ok_or(format!("line {at}: there is no tense \"{key}\""))?);
        } else if let Some(es) = line.strip_prefix("- ") {
            let part = parts.last_mut().ok_or(format!("line {at}: an example of nothing"))?;
            part.examples.push(Bilingual { es: es.trim().into(), en: next("= ", "the English")? });
        } else if let Some(asked) = line.strip_prefix("? ") {
            let point = point.clone().ok_or(format!("line {at}: a question about nothing"))?;
            let (es, gap) = without_brackets(asked.trim()).ok_or(format!("line {at}: a gap is [one word]"))?;
            let en = next("= ", "the English")?;
            let wrong = next("x ", "the wrong answers")?.split(" / ").map(|w| w.trim().to_string()).collect();
            let source = next("@ ", "where it is from")?;
            let (number, author) = source.split_once(' ').ok_or(format!("line {at}: a number and an author"))?;
            let number = number.parse().map_err(|_| format!("line {at}: \"{number}\" is no number"))?;
            let why = Bilingual { es: next("! ", "why")?, en: next("= ", "why, in English,")? };
            questions.push(Question { point, es, en, gap, wrong, number, author: author.trim().into(), why });
        } else if point.is_none() && line.starts_with(|c: char| c.is_alphabetic() || "«¿¡*".contains(c)) {
            parts.push(LessonPart { text: Bilingual { es: line.into(), en: next("= ", "the English")? }, examples: Vec::new() });
        } else {
            return Err(format!("line {at}: what is \"{line}\"?"));
        }
    }
    Ok(Lesson { id: id.into(), title: title.ok_or("it has no title")?, opens, parts, questions })
}

/// "Tom [es] mi amigo." as "Tom es mi amigo." and where the gap is, if there
/// is one. `None` for brackets that don't match.
fn without_brackets(asked: &str) -> Option<(String, Option<std::ops::Range<usize>>)> {
    let whole = asked.replace(['[', ']'], "");
    match (asked.find('['), asked.find(']')) {
        (None, None) => Some((whole, None)),
        // the closing one is a byte further on than in `whole`
        (Some(open), Some(close)) if open + 1 < close && whole.len() + 2 == asked.len() => Some((whole, Some(open..close - 1))),
        _ => None,
    }
}
