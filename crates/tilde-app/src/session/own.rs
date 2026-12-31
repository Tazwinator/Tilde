//! The rounds about what the player typed in themselves (see `crate::own`).
//!
//! A word of the dictionary gets the rounds that every word gets. This is for
//! what comes before those, the card that shows it to them, and for the texts
//! that the dictionary doesn't have: a card to turn over, and once the meaning
//! has stuck, the text to write or to put together, unless it is a long one.

use super::conjugation::hint;
use super::options::{options_from, Shown};
use super::phrases::{self, meaning_stuck};
use super::rounds::{build_tiles, choice_round, graded_as, SPEAK_MAX_CHARS};
use super::{shuffle, GenCtx, Rounds};
use crate::adults;
use crate::own::Own;
use tilde_core::types::{PhraseCard, Round, WordCard};

/// The card of something that waits, and a question on it. Nothing if there
/// is no longer anything to show.
pub(super) fn meet(ctx: &mut GenCtx, id: i64, own: &Own) -> Rounds {
    if let Some(word_id) = own.word_id {
        let Some(w) = ctx.content.word(word_id) else { return Rounds::new() };
        ctx.reader.meet(word_id);
        let (example_es, example_en) = ctx.example_for_card(word_id);
        let audio_base64 = ctx.audio(&w.lemma);
        let question = choice_round(ctx, id + 1, &w, Shown::Meaning);
        let adult_note = adults::note_on(ctx.content, &w);
        let card = Round::NewWord { id, word: w, own: true, topic: None, adult_note, example_es, example_en, audio_base64 };
        return vec![(card, "new_word"), question];
    }
    if let Some(phrase) = ctx.index.phrases().iter().find(|p| p.phrase.es == own.es) {
        return phrases::meet(ctx, id, phrase, true).into();
    }
    let Some(phrase) = card_of(own) else { return Rounds::new() };
    let audio_base64 = ctx.audio(&own.es);
    let question = build(id + 1, &phrase).unwrap_or_else(|| choice(ctx, id + 1, &phrase));
    let card = Round::NewPhrase { id, phrase, own: true, example_es: None, example_en: None, audio_base64 };
    vec![(card, "new_phrase"), question]
}

/// What a text of theirs is asked in when it is due.
pub(super) fn review(ctx: &GenCtx, id: i64, own: &Own) -> Option<(Round, &'static str)> {
    let phrase = card_of(own)?;
    let stuck = ctx.mine.texts.iter().any(|(text, card)| text.id == own.id && meaning_stuck(card));
    if let Some(round) = stuck.then(|| write(ctx, id, &phrase).or_else(|| build(id, &phrase))).flatten() {
        return Some(round);
    }
    Some((
        Round::ReviewCard {
            id,
            word_id: 0,
            audio_base64: ctx.audio(&phrase.es),
            es: phrase.es.clone(),
            en: phrase.en.clone(),
            article: None,
            gender: None,
            example_es: None,
            example_en: None,
            phrase: Some(phrase),
            adult_note: None,
        },
        "review_card",
    ))
}

/// Their texts to say aloud, in any order: those that they know the meaning
/// of and that fit in one breath.
pub(super) fn to_say(ctx: &GenCtx) -> Vec<Own> {
    if !ctx.tts.available() {
        return Vec::new();
    }
    let stuck = ctx.mine.texts.iter().filter(|(own, card)| meaning_stuck(card) && own.es.chars().count() <= SPEAK_MAX_CHARS);
    shuffle(stuck.map(|(own, _)| own.clone()).collect())
}

pub(super) fn say(ctx: &GenCtx, id: i64, own: &Own) -> (Round, &'static str) {
    let audio_base64 = ctx.audio(&own.es);
    (Round::Speak { id, word_id: 0, sentence_es: own.es.clone(), sentence_en: own.en.clone(), audio_base64 }, "speak")
}

fn card_of(own: &Own) -> Option<PhraseCard> {
    Some(PhraseCard { es: own.es.clone(), en: own.en.clone()? })
}

fn words(phrase: &PhraseCard) -> usize {
    graded_as(&phrase.es).split(' ').count()
}

/// Its words to put in order: three at least, or it is no puzzle, and no more
/// than a phone can show.
fn build(id: i64, phrase: &PhraseCard) -> Option<(Round, &'static str)> {
    if !(3..=12).contains(&words(phrase)) {
        return None;
    }
    let round = Round::Build {
        id,
        word_id: 0,
        sentence_es: phrase.es.clone(),
        sentence_en: phrase.en.clone(),
        tiles: build_tiles(&phrase.es)?,
        answer: phrase.es.clone(),
        phrase: Some(phrase.clone()),
    };
    Some((round, "build"))
}

/// The text to write, if it is a word or two.
fn write(ctx: &GenCtx, id: i64, phrase: &PhraseCard) -> Option<(Round, &'static str)> {
    if words(phrase) > 2 {
        return None;
    }
    let round = Round::Write {
        id,
        word_id: 0,
        meaning: phrase.en.clone(),
        sentence_es: None,
        sentence_en: None,
        // as it is graded: not "¡__ g___"
        hint: hint(&graded_as(&phrase.es)),
        audio_base64: ctx.audio(&phrase.es),
        answer: phrase.es.clone(),
        phrase: Some(phrase.clone()),
    };
    Some((round, "write"))
}

/// It and four meanings. The wrong ones are of other texts of theirs, and
/// then of the dictionary's: of its words for a word, or else of its phrases.
fn choice(ctx: &GenCtx, id: i64, phrase: &PhraseCard) -> (Round, &'static str) {
    let as_word = |es: &str, en: &str| WordCard {
        word_id: 0,
        lemma: es.into(),
        pos: None,
        rank: 1000,
        gloss_en: Some(en.into()),
        gloss_es: None,
        level: String::new(),
        article: None,
        gender: None,
        ipa: None,
    };
    let word = as_word(&phrase.es, &phrase.en);
    let theirs = ctx.mine.texts.iter().map(|(own, _)| own).chain(&ctx.mine.waiting).filter(|own| own.word_id.is_none());
    let theirs = theirs.filter_map(card_of).filter(|other| other.es != phrase.es).map(|other| as_word(&other.es, &other.en));
    let mut candidates = shuffle(theirs.collect());
    if phrase.es.contains(' ') {
        let theirs = ctx.index.phrases().iter().filter(|p| ctx.adults || !p.adult);
        candidates.extend(shuffle(theirs.map(|p| as_word(&p.phrase.es, &p.phrase.gloss_en)).collect()));
    } else {
        candidates.extend(ctx.content.distractor_candidates(&word, 40));
    }
    let (options, answer_index) = options_from(&word, candidates, Shown::Meaning, "en");
    let round = Round::Choice {
        id,
        word_id: 0,
        prompt: phrase.es.clone(),
        prompt_lang: "es".into(),
        options,
        answer_index,
        audio_base64: ctx.audio(&phrase.es),
        grammar: None,
        phrase: Some(phrase.clone()),
    };
    (round, "phrase")
}
