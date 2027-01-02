//! The sessions for adults: the only ones that teach the words that the
//! dictionary marks as vulgar or as a slur, and that have the sentences with
//! such words in them (see `crate::adults`). Nothing sends the player here.
//!
//! A slur is taught to be understood: it has its card and a question on what
//! it means, once more whenever it is due, and that is all. It is never to be
//! written, said, matched or found, and never shown in a sentence.

use super::ladder::Rung;
use super::options::Shown;
use super::phrases::{self, telling_words};
use super::rounds::{choice_round, speak_round};
use super::{by_length, longest_sentence, match_rounds, own, pick, shuffle, shuffle_in_place, GenCtx, Mix, Rounds};
use crate::adults::{is_slur, note_on};
use crate::content::{ContentDb, Example};
use crate::deck;
use crate::own::Mine;
use crate::reading::Candidate;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use tilde_core::types::{Round, WordCard};

/// How many new words there are in a session, the player's own among them.
pub(super) const NEW: usize = 3;
const REVIEWS: usize = 4;
const GAMES: usize = 3;
/// How many sentences to make sense of.
const SENTENCES: usize = 3;

/// The most rounds there can be: a card and a question for each new word and
/// for a new set phrase, a set phrase that is due, a match round and a
/// sentence to say, besides the rest.
pub(super) const MOST: usize = 2 * NEW + 2 + 1 + REVIEWS + GAMES + 1 + SENTENCES + 1;

/// The next words to teach, at most `n`: the commonest first, then the slurs,
/// one a session.
fn new_words(content: &ContentDb, met: &HashSet<i64>, n: usize) -> Vec<WordCard> {
    let unmet = content.adult_words().into_iter().filter(|word| !met.contains(&word.word_id));
    let (slurs, words): (Vec<_>, Vec<_>) = unmet.partition(|word| is_slur(&word.lemma));
    words.into_iter().chain(slurs.into_iter().take(1)).take(n).collect()
}

/// How many new words a session started now would have.
pub fn new_words_left(user: &Connection, content: &ContentDb) -> usize {
    let waiting = Mine::read(user, content, true).waiting.len().min(NEW);
    waiting + new_words(content, &deck::card_ids(user), NEW - waiting).len()
}

/// How much there is to go over again: words, set phrases, and the player's
/// own texts.
pub fn due(user: &Connection, content: &ContentDb) -> usize {
    let mine = Mine::read(user, content, true);
    let words = deck::due_card_ids(user, content.adult_ids(), usize::MAX);
    words.into_iter().filter(|word| !mine.waits_word(*word)).count() + mine.due().len() + phrases::due(user, content, true)
}

/// How much of that one session goes over: the reviews, and a set phrase.
pub fn planned_reviews(due: usize) -> usize {
    due.min(REVIEWS + 1)
}

/// How far a sentence is from what the card of a word says: whether it has the
/// word in another form, and which of the meanings its English has. "Joder" is
/// "damn!" on its card, so "me han jodido" is a poor example.
fn off_the_card(word: &WordCard, example: &Example) -> (bool, usize) {
    let english = example.en.as_deref().unwrap_or_default();
    let mut meanings = word.gloss_en.as_deref().unwrap_or_default().split([';', ',']);
    let meant = meanings.position(|meaning| crate::phrases::shows(meaning, false, english));
    (example.form != word.lemma.to_lowercase(), meant.unwrap_or(usize::MAX))
}

/// The sentence for the card of a word: of those whose English shows its
/// meaning, if there are any, the ones that are closest to what the card says.
/// Of those, one that the player can read, or else the one that they are
/// nearest to reading: its English stands next to it, and most of these words
/// are said by people who know more Spanish than the player does yet.
pub(super) fn example_for_card(ctx: &mut GenCtx, word_id: i64) -> (Option<String>, Option<String>) {
    let [shown, others] = ctx.reader.rude_examples(word_id);
    let mut found = if shown.is_empty() { others } else { shown };
    if found.iter().any(|(s, _)| !ctx.used_sentences.contains(&s.sentence_id)) {
        found.retain(|(s, _)| !ctx.used_sentences.contains(&s.sentence_id));
    }
    let Some(word) = ctx.content.word(word_id) else { return (None, None) };
    let off = |s: Candidate| ctx.content.example(word_id, s.sentence_id).map(|example| off_the_card(&word, &example));
    let found: Vec<_> = found.into_iter().filter_map(|(s, strange)| Some(((off(s)?, strange), s))).collect();
    let Some(best) = found.iter().map(|(how, _)| *how).min() else { return (None, None) };
    let easiest = found.into_iter().filter(|(how, _)| *how == best).map(|(_, s)| s).collect();
    let best = by_length(easiest, longest_sentence(ctx.reader.met())).into_iter().next();
    let Some(example) = best.and_then(|s| ctx.content.example(word_id, s.sentence_id)) else { return (None, None) };
    ctx.used_sentences.insert(example.id);
    (Some(example.es), example.en)
}

pub(super) fn rounds(ctx: &mut GenCtx, can_speak: bool) -> Rounds {
    let practised = |w: &WordCard| !is_slur(&w.lemma);
    let deck: Vec<WordCard> = ctx.deck_words(ctx.live().len()).into_iter().filter_map(|id| ctx.content.word(id)).filter(practised).collect();

    // the new ones, each with its card and a question
    let mut head = Rounds::new();
    let mut words: Vec<WordCard> = Vec::new();
    for own in ctx.mine.waiting.iter().take(NEW).cloned().collect::<Vec<_>>() {
        let id = head.len() as i64;
        head.extend(own::meet(ctx, id, &own));
        words.extend(own.word_id.and_then(|word| ctx.content.word(word)));
    }
    for word in new_words(ctx.content, ctx.reader.all_met(), NEW.saturating_sub(head.len() / 2)) {
        ctx.reader.meet(word.word_id);
        let (example_es, example_en) = example_for_card(ctx, word.word_id);
        let audio_base64 = ctx.audio(&word.lemma);
        let id = head.len() as i64;
        let adult_note = note_on(ctx.content, &word);
        head.push((Round::NewWord { id, word: word.clone(), own: false, topic: None, adult_note, example_es, example_en, audio_base64 }, "new_word"));
        head.push(choice_round(ctx, id + 1, &word, Shown::Meaning));
        words.push(word);
    }
    let set = phrases::to_ask(ctx, 2, 1, true);
    for phrase in set.new {
        head.extend(phrases::meet(ctx, head.len() as i64, phrase, false));
    }

    // what is due, and games with the rest
    let first_id = head.len() as i64;
    let due = ctx.due_words(REVIEWS);
    let mut tail = ctx.reviews(first_id, &due, REVIEWS);
    tail.truncate(REVIEWS);
    for phrase in set.known.into_iter().take(1) {
        tail.push(phrases::ask(ctx, first_id + tail.len() as i64, phrase));
    }
    words.retain(practised);
    words.extend(deck.iter().filter(|w| !due.contains(&w.word_id)).cloned());
    let mut mix = Mix { dealt: HashMap::new(), dictations_left: 1, to_say_left: 0 };
    for word in pick(&words, GAMES) {
        tail.extend(mix.deal(ctx, first_id + tail.len() as i64, &word));
    }
    words.retain(|w| ctx.ladder.of(w.word_id) < Rung::Make);
    tail.extend(match_rounds(ctx, first_id + tail.len() as i64, &words, 1));

    // and the sentences: one to say, and some to make sense of
    if can_speak {
        let id = first_id + tail.len() as i64;
        let deck = shuffle(deck);
        let said = [true, false].into_iter().find_map(|recognised| deck.iter().find_map(|w| speak_round(ctx, id, w, recognised)));
        tail.extend(said);
    }
    let mut sentences = sentences(ctx, first_id + tail.len() as i64);
    // one of them to end with
    let last = sentences.pop();
    tail.extend(sentences);
    head.extend(shuffle(tail));
    head.extend(last);
    head
}

/// The longest sentence to ask about, in characters: there are four of them
/// on the buttons.
const MOST_CHARS: usize = 70;

/// From how many sentences to draw at least, or the same few would come up
/// again and again.
const FEW: usize = 20;

/// A sentence for adults, and what it says.
struct Said {
    id: i64,
    es: String,
    en: String,
    /// The words of its English that tell it from another.
    telling: HashSet<String>,
}

/// Up to `SENTENCES` questions on what a sentence says, each with what three
/// others say to choose from. They are drawn from those that the player can
/// read but for a word at most, or if there are few, from the ones that they
/// are nearest to reading. They are for fun, so nothing is graded.
fn sentences(ctx: &mut GenCtx, first_id: i64) -> Rounds {
    let mut said: Vec<Said> = Vec::new();
    let mut near = 0;
    for (sentence, strange) in ctx.reader.rude_sentences() {
        let Some((es, en)) = ctx.content.sentence(sentence.sentence_id).filter(|_| sentence.chars <= MOST_CHARS) else { continue };
        let telling = tells(&en);
        // one that says nothing but "Fuck off!" is like too many others
        if en.chars().count() <= MOST_CHARS && !telling.is_empty() {
            near += usize::from(strange <= 1 || near < FEW);
            said.push(Said { id: sentence.sentence_id, es, en, telling });
        }
    }
    shuffle_in_place(&mut said[..near]);
    let mut rounds = Rounds::new();
    for asked in said.iter().filter(|s| !ctx.used_sentences.contains(&s.id)) {
        if rounds.len() == SENTENCES {
            break;
        }
        let Some((options, answer_index)) = meanings(asked, &said) else { continue };
        let round = Round::Choice {
            id: first_id + rounds.len() as i64,
            word_id: 0,
            prompt: asked.es.clone(),
            prompt_lang: "es".into(),
            options,
            answer_index,
            audio_base64: ctx.audio(&asked.es),
            grammar: None,
            phrase: None,
        };
        rounds.push((round, "choice"));
    }
    ctx.used_sentences.extend(rounds.iter().filter_map(|(round, _)| match round {
        Round::Choice { prompt, .. } => said.iter().find(|s| s.es == *prompt).map(|s| s.id),
        _ => None,
    }));
    rounds
}

/// What it says, among what three others say that are about as long and have
/// no telling word of it. `None` if there aren't three.
fn meanings(asked: &Said, others: &[Said]) -> Option<(Vec<String>, i32)> {
    let length = |s: &Said| s.en.chars().count();
    let mut others: Vec<&Said> = others.iter().filter(|s| s.telling.is_disjoint(&asked.telling)).collect();
    others = shuffle(others);
    others.sort_by_key(|s| length(s).abs_diff(length(asked)) / 10);
    let mut options = vec![asked.en.clone()];
    for other in others {
        if options.len() < 4 && !options.contains(&other.en) {
            options.push(other.en.clone());
        }
    }
    let options = shuffle(options);
    let answer = options.iter().position(|option| *option == asked.en)?;
    (options.len() == 4).then_some((options, answer as i32))
}

/// The words of a translation that say what it is about. Not the swear words:
/// they are in most of these, and one Spanish word has many in English.
fn tells(en: &str) -> HashSet<String> {
    const SWEARS: [&str; 14] =
        ["fuck", "shit", "damn", "hell", "bitch", "whore", "bastard", "asshole", "arsehole", "dick", "cock", "cunt", "crap", "idiot"];
    let mut words = telling_words(en);
    words.retain(|word| !SWEARS.iter().any(|swear| word.contains(swear)));
    words
}
