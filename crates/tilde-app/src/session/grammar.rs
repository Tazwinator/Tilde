//! The questions about grammar: ten at the end of a lesson, and one now and
//! then in an ordinary session, when what the lesson taught is due again.

use super::{shuffle, GenCtx, Generated};
use crate::content::ContentDb;
use crate::deck;
use crate::lessons::{self, Lesson, Question};
use crate::reading::ReadingIndex;
use crate::tenses::TenseSet;
use crate::tts::Tts;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use tilde_core::types::{GrammarNote, Round};

/// How many questions a lesson asks, out of those it has.
pub const LESSON_ROUNDS: usize = 10;

/// Which questions a player can read: they have met every word, and the
/// tenses are open.
pub struct Reads<'a> {
    index: &'a ReadingIndex,
    met: &'a HashSet<i64>,
    open: TenseSet,
    /// The sentences of the questions in the dictionary, by their number.
    sentences: HashMap<i64, i64>,
}

impl<'a> Reads<'a> {
    /// `index` is that of `content`.
    pub fn new(content: &ContentDb, index: &'a ReadingIndex, met: &'a HashSet<i64>, open: TenseSet) -> Reads<'a> {
        let numbers = lessons::all().iter().flat_map(|lesson| &lesson.questions).map(|q| q.number);
        Reads { index, met, open, sentences: content.by_tatoeba_number(numbers) }
    }

    /// The id of its sentence, if the player can read that.
    fn sentence(&self, question: &Question, open: TenseSet) -> Option<i64> {
        self.sentences.get(&question.number).copied().filter(|id| self.index.can_read(*id, self.met, open))
    }

    /// Whether they can read it in its lesson, which teaches a tense of its
    /// own if it opens one.
    fn in_lesson(&self, lesson: &Lesson, question: &Question) -> bool {
        let open = lesson.opens.map_or(self.open, |tense| self.open.with(TenseSet::of(tense.key)));
        self.sentence(question, open).is_some()
    }

    /// How many of the questions a lesson would ask they can read.
    pub fn count(&self, lesson: &Lesson) -> usize {
        lesson.questions.iter().filter(|q| self.in_lesson(lesson, q)).count().min(LESSON_ROUNDS)
    }
}

/// The questions to ask in a lesson: those the player can read before any
/// other, and about each point in turn.
pub(super) fn choose(lesson: &Lesson, reads: impl Fn(&Question) -> bool) -> Vec<&Question> {
    let mut chosen = Vec::new();
    for readable in [true, false] {
        let of_point = |point: &str| lesson.questions.iter().filter(|q| q.point == point && reads(q) == readable).collect();
        let mut piles: Vec<Vec<&Question>> = lesson.points().into_iter().map(|point| shuffle(of_point(point))).collect();
        while chosen.len() < LESSON_ROUNDS && piles.iter().any(|pile| !pile.is_empty()) {
            let turn: Vec<&Question> = piles.iter_mut().filter_map(Vec::pop).take(LESSON_ROUNDS - chosen.len()).collect();
            chosen.extend(turn);
        }
    }
    chosen
}

/// The practice of a lesson.
pub fn lesson(content: &ContentDb, user: &Connection, tts: &Tts, lesson: &Lesson) -> Generated {
    let index = content.reading();
    let ctx = GenCtx::new(content, &index, user, tts, "en");
    let reads = Reads::new(content, &index, ctx.reader.all_met(), ctx.reader.open());
    let chosen = shuffle(choose(lesson, |q| reads.in_lesson(lesson, q)));
    let rounds = chosen.into_iter().enumerate().map(|(i, question)| round(&ctx, i as i64, question)).collect();
    Generated::new(rounds, ctx.to_speak.take())
}

/// Up to `n` rounds for an ordinary session, about what is due.
pub(super) fn practice(ctx: &mut GenCtx, first_id: i64, n: usize) -> Vec<(Round, &'static str)> {
    let due = deck::due_items(ctx.user, lessons::POINT);
    if due.is_empty() {
        return Vec::new();
    }
    let reads = Reads::new(ctx.content, ctx.reader.index(), ctx.reader.all_met(), ctx.reader.open());
    let mut rounds = Vec::new();
    for point in due {
        if rounds.len() == n {
            break;
        }
        let mut questions = shuffle(lessons::questions_about(&point).collect()).into_iter();
        let unused = |q| reads.sentence(q, ctx.reader.open()).filter(|id| !ctx.used_sentences.contains(id));
        let readable = questions.find_map(|q| Some((q, unused(q)?)));
        if let Some((question, sentence)) = readable {
            ctx.used_sentences.insert(sentence);
            rounds.push(round(ctx, first_id + rounds.len() as i64, question));
        }
    }
    rounds
}

fn round(ctx: &GenCtx, id: i64, question: &Question) -> (Round, &'static str) {
    let right = question.right();
    let options = shuffle(question.wrong.iter().cloned().chain([right.to_string()]).collect());
    let answer_index = options.iter().position(|option| option == right).unwrap_or(0) as i32;
    let grammar = Some(GrammarNote { point: question.point.clone(), why: question.why.clone() });
    let es = &question.es;
    match question.gap.clone() {
        Some(gap) => (
            Round::Cloze {
                id,
                word_id: 0,
                sentence_es: format!("{}___{}", &es[..gap.start], &es[gap.end..]),
                sentence_en: question.en.clone(),
                options,
                answer_index,
                grammar,
                phrase: None,
            },
            "cloze",
        ),
        None => (
            Round::Choice {
                id,
                word_id: 0,
                prompt: es.clone(),
                prompt_lang: "es".into(),
                options,
                answer_index,
                audio_base64: ctx.audio(es),
                grammar,
                phrase: None,
            },
            "choice",
        ),
    }
}
