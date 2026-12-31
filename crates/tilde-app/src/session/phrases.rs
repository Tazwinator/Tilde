//! The rounds about set phrases: a card that shows the phrase, then what it
//! means, and once that is known, the phrase missing from a sentence.
//!
//! A phrase has review dates of its own, apart from those of its words.

use super::ladder::{KNOWN_ALREADY, SLIPPED};
use super::options::{options_from, Shown};
use super::rounds::spaced_words;
use super::{by_length, longest_sentence, shuffle, GenCtx};
use crate::content::{gloss_parts, ContentDb};
use crate::day;
use crate::deck::{self, Card, Subject};
use crate::phrases::alike;
use crate::reading::{words_in, SetPhrase};
use rusqlite::Connection;
use std::collections::HashSet;
use tilde_core::types::{PhraseCard, Round, WordCard};

/// The kind of these cards in `items`. The key is the phrase itself.
pub const KIND: &str = "phrase";

pub fn subject(phrase: &str) -> Subject {
    Subject::Item { kind: KIND, key: phrase.into() }
}

/// The set phrases of a session.
#[derive(Default)]
pub(super) struct ToAsk<'a> {
    /// To meet, commonest first.
    pub new: Vec<&'a SetPhrase>,
    /// To ask about, the one to ask first first.
    pub known: Vec<&'a SetPhrase>,
}

/// Up to `n` phrases: those that are due, then at most `most_new` new ones,
/// and if `ahead`, the ones that will be due soonest. A phrase is new to a
/// player who has met all its words, and those of a sentence that has it.
/// One that the player typed in and has still to be shown is in neither: it
/// has a place of its own in the session. Those that are only for adults are
/// the ones for the sessions for adults, and are in no others.
pub(super) fn to_ask<'a>(ctx: &GenCtx<'a>, n: usize, most_new: usize, ahead: bool) -> ToAsk<'a> {
    let cards = deck::items(ctx.user, KIND);
    let theirs = ctx.index.phrases().iter().filter(|p| p.adult == ctx.adults);
    let mut asked: Vec<(&SetPhrase, &Card)> = theirs.filter_map(|p| Some((p, cards.get(&p.phrase.es)?))).collect();
    asked.retain(|(p, _)| !ctx.mine.waits_text(&p.phrase.es));
    asked.sort_by(|a, b| a.1.due_ts.total_cmp(&b.1.due_ts));
    let (due, later): (Vec<_>, Vec<_>) = asked.into_iter().partition(|(_, card)| card.is_due());
    let mut known: Vec<_> = due.into_iter().map(|(phrase, _)| phrase).take(n).collect();
    let open = ctx.reader.phrases().filter(|p| p.adult == ctx.adults && !cards.contains_key(&p.phrase.es) && !ctx.mine.waits_text(&p.phrase.es));
    let new: Vec<_> = open.take(most_new.min(n - known.len())).collect();
    if ahead {
        known.extend(later.into_iter().map(|(phrase, _)| phrase).take(n - known.len() - new.len()));
    }
    ToAsk { new, known }
}

fn card_of(phrase: &SetPhrase) -> PhraseCard {
    PhraseCard { es: phrase.phrase.es.clone(), en: phrase.phrase.gloss_en.clone() }
}

/// The word that a round about a phrase is filed under: the rarest in it that
/// the player has met.
fn word_of(ctx: &GenCtx, phrase: &SetPhrase) -> i64 {
    phrase.words.iter().rfind(|word| ctx.reader.has_met(**word)).copied().unwrap_or_default()
}

/// The card that shows a phrase the first time, and the question that follows
/// it. `own`: the player typed it in themselves.
pub(super) fn meet(ctx: &mut GenCtx, id: i64, phrase: &SetPhrase, own: bool) -> [(Round, &'static str); 2] {
    let (example_es, example_en) = sentence_of(ctx, phrase, false).map(|(es, en, _)| (es, en)).unzip();
    let audio_base64 = ctx.audio(&phrase.phrase.es);
    let card = Round::NewPhrase { id, phrase: card_of(phrase), own, example_es, example_en, audio_base64 };
    [(card, "new_phrase"), choice(ctx, id + 1, phrase, Shown::Meaning)]
}

/// The question a phrase is ready for.
pub(super) fn ask(ctx: &mut GenCtx, id: i64, phrase: &SetPhrase) -> (Round, &'static str) {
    let card = deck::load(ctx.user, &subject(&phrase.phrase.es)).unwrap_or_default();
    if !card.is_some_and(|card| meaning_stuck(&card)) {
        return choice(ctx, id, phrase, Shown::Meaning);
    }
    gap(ctx, id, phrase).unwrap_or_else(|| choice(ctx, id, phrase, Shown::Word))
}

/// Whether the player knew what a phrase means on an earlier day, and hasn't
/// missed it since: the ladder of words, with one rung less.
pub(super) fn meaning_stuck(card: &Card) -> bool {
    card.stability >= KNOWN_ALREADY || (card.stability >= SLIPPED && card.last_review_ts.is_some_and(|ts| day::since(ts) > 0))
}

/// A sentence with the phrase that the player can read, in both languages,
/// and where the phrase is in it, for a gap. Another one than this session
/// has used, except for a card: that has a used one sooner than none.
fn sentence_of(ctx: &mut GenCtx, phrase: &SetPhrase, for_gap: bool) -> Option<(String, String, Option<std::ops::Range<usize>>)> {
    let uses: Vec<_> = ctx.reader.uses(phrase).filter(|(_, at)| at.is_some() || !for_gap).collect();
    let unused = uses.iter().map(|(s, _)| *s).filter(|s| !ctx.used_sentences.contains(&s.sentence_id)).collect();
    let mut ordered = by_length(unused, longest_sentence(ctx.reader.met()));
    if ordered.is_empty() && !for_gap {
        ordered = uses.iter().map(|(s, _)| *s).collect();
    }
    let id = ordered.first()?.sentence_id;
    let at = uses.into_iter().find(|(s, _)| s.sentence_id == id).and_then(|(_, at)| at);
    let (es, en) = ctx.index.brought(id).cloned().or_else(|| ctx.content.sentence(id))?;
    ctx.used_sentences.insert(id);
    Some((es, en, at))
}

/// The phrase as if it were a word: what `options_from` has its rules for.
/// `text` is what the round shows of it.
fn as_word(phrase: &SetPhrase, text: &str) -> WordCard {
    WordCard {
        word_id: 0,
        lemma: text.to_string(),
        pos: None,
        rank: phrase.phrase.id,
        gloss_en: Some(phrase.phrase.gloss_en.clone()),
        gloss_es: None,
        level: String::new(),
        article: None,
        gender: None,
        ipa: None,
    }
}

/// The phrases to take wrong answers from, best first: none that means nearly
/// the same as this one, those that are built like it before the others, and
/// among them those that the player can read. One for adults only is with
/// others of its kind, and never with the rest.
fn others<'a>(ctx: &GenCtx<'a>, phrase: &SetPhrase) -> Vec<&'a SetPhrase> {
    let means = gloss_parts(Some(&phrase.phrase.gloss_en));
    let telling = telling_words(&phrase.phrase.gloss_en);
    let mut others: Vec<&SetPhrase> = ctx.index.phrases().iter().collect();
    others.retain(|other| {
        other.phrase.es != phrase.phrase.es
            && (phrase.adult || !other.adult)
            && !alike(&other.phrase.es, &phrase.phrase.es)
            && gloss_parts(Some(&other.phrase.gloss_en)).is_disjoint(&means)
            && telling_words(&other.phrase.gloss_en).is_disjoint(&telling)
    });
    let mut others = shuffle(others);
    others.sort_by_cached_key(|other| (other.adult != phrase.adult, other.shape != phrase.shape, !ctx.reader.reads_phrase(other)));
    others
}

/// The words of a meaning that could make it sound like another that has them
/// too: "at first" and "first of all".
pub(super) fn telling_words(gloss: &str) -> HashSet<String> {
    const COMMON: [&str; 10] = ["have", "take", "make", "give", "with", "from", "that", "one's", "someone", "something"];
    let words = spaced_words(gloss);
    words.split_whitespace().filter(|w| w.len() > 3 && !COMMON.contains(w)).map(String::from).collect()
}

/// The phrase and four meanings, or the meaning and four phrases. In English,
/// whatever the language of the definitions: phrases have no others.
fn choice(ctx: &GenCtx, id: i64, phrase: &SetPhrase, shown: Shown) -> (Round, &'static str) {
    let candidates = others(ctx, phrase).into_iter().map(|other| as_word(other, &other.phrase.es)).collect();
    let (options, answer_index) = options_from(&as_word(phrase, &phrase.phrase.es), candidates, shown, "en");
    let (prompt, prompt_lang) =
        if shown == Shown::Word { (&phrase.phrase.gloss_en, "en") } else { (&phrase.phrase.es, "es") };
    (
        Round::Choice {
            id,
            word_id: word_of(ctx, phrase),
            prompt: prompt.clone(),
            prompt_lang: prompt_lang.into(),
            options,
            answer_index,
            audio_base64: ctx.audio(&phrase.phrase.es),
            grammar: None,
            phrase: Some(card_of(phrase)),
        },
        "phrase",
    )
}

/// What comes after the first word: "de menos", of "echar de menos".
fn after_first(phrase: &str) -> &str {
    phrase.split_once(' ').map_or("", |(_, rest)| rest)
}

/// A sentence without the phrase, and four phrases. Of one that starts with a
/// verb, the verb stays, in its form ("Te echo ___"), and what goes with it
/// is asked for: with the verb gone too, its ending would be on one of the
/// buttons only. `None` when no sentence can make the round.
fn gap(ctx: &mut GenCtx, id: i64, phrase: &SetPhrase) -> Option<(Round, &'static str)> {
    let (es, en, at) = sentence_of(ctx, phrase, true)?;
    let mut at = at?;
    let mut others = others(ctx, phrase);
    let text = |of: &SetPhrase| if phrase.verb.is_some() { after_first(&of.phrase.es).to_string() } else { of.phrase.es.clone() };
    if phrase.verb.is_some() {
        at.start += words_in(&es[at.clone()]).get(1)?.0;
        others.retain(|other| other.verb.is_some());
        // "Tengo ___": what else goes with "tener" makes the best question
        others.sort_by_key(|other| other.verb != phrase.verb);
    }
    // what the translation names fits the gap as well as the answer does
    let said = spaced_words(&en);
    others.retain(|other| {
        !gloss_parts(Some(&other.phrase.gloss_en)).iter().any(|meaning| said.contains(&spaced_words(meaning)))
    });
    let answer = as_word(phrase, &text(phrase));
    let candidates = others.into_iter().map(|other| as_word(other, &text(other))).collect();
    let (options, answer_index) = options_from(&answer, candidates, Shown::Word, "en");
    Some((
        Round::Cloze {
            id,
            word_id: word_of(ctx, phrase),
            sentence_es: format!("{}___{}", &es[..at.start], &es[at.end..]),
            sentence_en: en,
            options,
            answer_index,
            grammar: None,
            phrase: Some(card_of(phrase)),
        },
        "phrase",
    ))
}

/// How many phrases are due again: of those only for adults, or of the others.
pub(super) fn due(user: &Connection, content: &ContentDb, adults: bool) -> usize {
    let theirs = content.every_phrase().into_iter().filter(|p| crate::phrases::is_asked(&p.es) && content.is_adult_phrase(p.id) == adults);
    let asked: HashSet<String> = theirs.map(|p| p.es).collect();
    deck::items(user, KIND).into_iter().filter(|(key, card)| card.is_due() && asked.contains(key)).count()
}
