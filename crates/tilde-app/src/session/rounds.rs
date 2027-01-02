//! One function for each kind of round that has rules of its own.

use super::conjugation::hint;
use super::ladder::Game;
use super::options::{adults_like, gloss_of, options_for, Shown};
use super::{shuffle, GenCtx};
use crate::adults;
use crate::content::{gloss_parts, Example};
use crate::reading::words_in;
use std::collections::HashSet;
use tilde_core::types::{Round, WordCard};

/// How many of a word's sentences to try when some can't make the round.
const TRIES: usize = 8;

/// A round of this kind about `w`. `None` when it can't be made: there is no
/// voice, or no sentence for it that the player can read and that this
/// session hasn't used yet. `Read` and `Recall` always can.
pub(super) fn game_round(ctx: &mut GenCtx, game: Game, id: i64, w: &WordCard) -> Option<(Round, &'static str)> {
    match game {
        Game::Read => Some(choice_round(ctx, id, w, Shown::Meaning)),
        Game::Recall => Some(choice_round(ctx, id, w, Shown::Word)),
        Game::Listen => listen_round(ctx, id, w),
        Game::Write => write_round(ctx, id, w),
        Game::Dictation => dictation_round(ctx, id, w),
        Game::Speak => speak_round(ctx, id, w, true),
        Game::Cloze => {
            let examples = ctx.unused_examples(w.word_id, usize::MAX);
            let (sentence, round) = examples.take(TRIES).find_map(|s| Some((s.id, cloze_round(ctx, id, w, &s)?)))?;
            ctx.used_sentences.insert(sentence);
            Some(round)
        }
        Game::Build => {
            let examples = ctx.unused_examples(w.word_id, usize::MAX);
            let (s, tiles) = examples.take(TRIES).find_map(|s| build_tiles(&s.es).map(|tiles| (s, tiles)))?;
            ctx.used_sentences.insert(s.id);
            Some((
                Round::Build {
                    id,
                    word_id: w.word_id,
                    sentence_en: s.en.unwrap_or_default(),
                    tiles,
                    answer: s.es.clone(),
                    sentence_es: s.es,
                    phrase: None,
                },
                "build",
            ))
        }
    }
}

/// The word and four meanings, or the meaning and four words.
pub(super) fn choice_round(ctx: &GenCtx, id: i64, w: &WordCard, shown: Shown) -> (Round, &'static str) {
    let (prompt, prompt_lang) = if shown == Shown::Word {
        (gloss_of(w, &ctx.definition_lang), "en")
    } else {
        (w.lemma.clone(), "es")
    };
    let (options, answer_index) = options_for(ctx.content, w, shown, &ctx.definition_lang);
    (
        Round::Choice {
            id,
            word_id: w.word_id,
            prompt,
            prompt_lang: prompt_lang.into(),
            options,
            answer_index,
            audio_base64: ctx.audio(&w.lemma),
            grammar: None,
            phrase: None,
        },
        "choice",
    )
}

/// The meaning, and nothing to pick the word from. With a sentence it is
/// missing from, if there is one that has it as the dictionary does: the round
/// asks for the word, and a form of it is another question. One that has it
/// twice would give it away. `None` for a word that nobody could tell from
/// another by its meaning and the hint.
pub(super) fn write_round(ctx: &mut GenCtx, id: i64, w: &WordCard) -> Option<(Round, &'static str)> {
    if ctx.content.has_a_double(w) {
        return None;
    }
    let lemma = w.lemma.to_lowercase();
    let gap = ctx.unused_examples(w.word_id, usize::MAX).take(3 * TRIES).find_map(|s| {
        let en = s.en.filter(|en| !en.trim().is_empty())?;
        let tokens = words_in(&s.es);
        let mut places = tokens.iter().filter(|(_, token)| token.to_lowercase() == lemma);
        let (start, token) = places.next().filter(|_| s.form == lemma)?;
        if places.next().is_some() {
            return None;
        }
        Some((s.id, format!("{}___{}", &s.es[..*start], &s.es[start + token.len()..]), en))
    });
    ctx.used_sentences.extend(gap.as_ref().map(|(sentence, ..)| *sentence));
    let (sentence_es, sentence_en) = gap.map(|(_, es, en)| (es, en)).unzip();
    Some((
        Round::Write {
            id,
            word_id: w.word_id,
            meaning: gloss_of(w, &ctx.definition_lang),
            sentence_es,
            sentence_en,
            // "a" would be the whole answer
            hint: if lemma.chars().count() == 1 { "_".into() } else { hint(&w.lemma) },
            audio_base64: ctx.audio(&w.lemma),
            answer: w.lemma.clone(),
            phrase: None,
        },
        "write",
    ))
}

/// Hear the word, pick it out. `None` without a speech engine: there would be
/// nothing to hear.
pub(super) fn listen_round(ctx: &GenCtx, id: i64, w: &WordCard) -> Option<(Round, &'static str)> {
    if !ctx.tts.available() {
        return None;
    }
    let (options, answer_index) = options_for(ctx.content, w, Shown::Heard, &ctx.definition_lang);
    Some((
        Round::Listen {
            id,
            word_id: w.word_id,
            es: w.lemma.clone(),
            en: w.gloss_en.clone(),
            audio_base64: ctx.audio(&w.lemma),
            options,
            answer_index,
        },
        "listen",
    ))
}

/// The longest sentence given as a dictation, in characters. It has to be
/// held in the ear and typed out exactly.
pub(super) const DICTATION_MAX_CHARS: usize = 40;

/// Hear a sentence with the word in it, write it down. `None` when there is
/// no speech engine (nothing could be heard) or no short sentence that the
/// player can read and this session hasn't used yet.
pub(super) fn dictation_round(ctx: &mut GenCtx, id: i64, w: &WordCard) -> Option<(Round, &'static str)> {
    if !ctx.tts.available() {
        return None;
    }
    let Example { id: sid, es, en, form, .. } = ctx.unused_examples(w.word_id, DICTATION_MAX_CHARS).next()?;
    ctx.used_sentences.insert(sid);
    Some((
        Round::ListenType {
            id,
            word_id: w.word_id,
            form,
            audio_base64: ctx.audio(&es),
            answer: es.clone(),
            sentence_es: es,
            sentence_en: en.filter(|en| !en.trim().is_empty()),
        },
        "listen_type",
    ))
}

/// The longest sentence to say in one breath, in characters.
pub(super) const SPEAK_MAX_CHARS: usize = 80;

/// Say a sentence with the word in it, then hear Tilde say it. `None` when
/// there is no speech engine (nothing to compare with) or no sentence for it
/// that this session hasn't used. `recognised`: only one whose words the player
/// has all recognised on an earlier day; otherwise one they can read will do.
pub(super) fn speak_round(ctx: &mut GenCtx, id: i64, w: &WordCard, recognised: bool) -> Option<(Round, &'static str)> {
    if !ctx.tts.available() {
        return None;
    }
    let reader = if recognised { ctx.recognised() } else { &ctx.reader };
    let Example { id: sid, es, en, .. } = ctx.unused_examples_for(reader, w.word_id, SPEAK_MAX_CHARS).next()?;
    ctx.used_sentences.insert(sid);
    Some((
        Round::Speak {
            id,
            word_id: w.word_id,
            audio_base64: ctx.audio(&es),
            sentence_es: es,
            sentence_en: en.filter(|en| !en.trim().is_empty()),
        },
        "speak",
    ))
}

/// Blanks the word as it appears in the sentence ("comió", not "comer") and
/// offers similar words in the same form as distractors. `None` when the
/// sentence can't make a fair question of it.
pub(super) fn cloze_round(ctx: &GenCtx, id: i64, w: &WordCard, example: &Example) -> Option<(Round, &'static str)> {
    let es = example.es.as_str();
    // The translation is shown with the gap: often more than one of the
    // options makes a good Spanish sentence, and only it says which is meant.
    let en = example.en.as_deref().map(str::trim).filter(|en| !en.is_empty())?;
    // The gap is the token the sentence was linked to the word by. The first
    // token that is spelled like a form of the word may be another word: in
    // "El policía pitó al coche para que parara", an example of "parar",
    // that is "para".
    let target = example.form.as_str();
    let (start, token) = words_in(es).into_iter().find(|(_, token)| token.to_lowercase() == target)?;
    let forms = ctx.content.forms_of(w.word_id);
    // The form to put the distractors in. A spelling that is listed with the
    // word without a place in its tables ("dame", "creerlo") has none: the
    // others would stand next to it as bare infinitives, and the only option
    // that looks like the gap would be the answer.
    let tag = if target == w.lemma.to_lowercase() {
        ""
    } else {
        forms.iter().find(|(form, tag)| form == target && !tag.is_empty()).map(|(_, tag)| tag.as_str())?
    };
    let said = spaced_words(en);
    let mut options = vec![target.to_string()];
    let mut similar = adults_like(ctx.content, w);
    similar.retain(|other| other.pos == w.pos);
    similar.extend(ctx.content.similar_words(w, 12));
    for d in similar {
        if options.len() == 4 {
            break;
        }
        // A word the translation names fits the gap as well as the answer
        // does: "completamente" where it says "completely" for "totalmente".
        let named = gloss_parts(d.gloss_en.as_deref()).iter().any(|meaning| {
            let phrase = spaced_words(meaning);
            !phrase.trim().is_empty() && said.contains(&phrase)
        });
        if named {
            continue;
        }
        if let Some(f) = ctx.content.form_with_tag(d.word_id, tag) {
            if !options.contains(&f) {
                options.push(f);
            }
        }
    }
    if options.len() < 3 {
        return None;
    }
    let blanked = format!("{}___{}", &es[..start], &es[start + token.len()..]);
    let opts = shuffle(options);
    let answer_index = opts.iter().position(|o| *o == target).unwrap_or(0) as i32;
    Some((
        Round::Cloze {
            id,
            word_id: w.word_id,
            sentence_es: blanked,
            sentence_en: en.to_string(),
            options: opts,
            answer_index,
            grammar: None,
            phrase: None,
        },
        "cloze",
    ))
}

/// `s` in lowercase with one space around every word and nothing else
/// between them, so that looking for " word " or " two words " in it finds
/// whole words only.
pub(super) fn spaced_words(s: &str) -> String {
    let words: String = s
        .to_lowercase()
        .chars()
        .map(|c| match c {
            '’' => '\'',
            c if c.is_alphabetic() || c == '\'' => c,
            _ => ' ',
        })
        .collect();
    format!(" {} ", words.split_whitespace().collect::<Vec<_>>().join(" "))
}

/// What a build round is graded on: the Rust twin of `norm` in
/// `src/lib/grading.ts` (lowercase, punctuation to spaces, spaces
/// collapsed). The two must stay in step.
pub(super) fn graded_as(s: &str) -> String {
    // what takes no room on the page, as a zero-width space
    let unseen = |c: &char| matches!(c, '\u{ad}' | '\u{200b}'..='\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2060}'..='\u{2064}' | '\u{feff}');
    let spaced: String = s
        .to_lowercase()
        .chars()
        .filter(|c| !unseen(c))
        .map(|c| if c.is_alphanumeric() { c } else { ' ' })
        .collect();
    spaced.split_whitespace().collect::<Vec<_>>().join(" ")
}

/// The tiles of a build round: the sentence's words out of order. Never in
/// an order that is graded as right before a tile is touched, which is not
/// only the original order: tiles that are the same word may swap, and one
/// that is only punctuation may be anywhere. `None` for a sentence with no
/// wrong order ("Sí, sí.").
pub(super) fn build_tiles(es: &str) -> Option<Vec<String>> {
    let mut tiles = shuffle(es.split_whitespace().map(String::from).collect::<Vec<_>>());
    let solved = |tiles: &[String]| graded_as(&tiles.join(" ")) == graded_as(es);
    if !solved(&tiles) {
        return Some(tiles);
    }
    // Not shuffled again until it differs, which may be never. Swapping two
    // neighbouring words changes what is graded, unless they are the same
    // word.
    let worded: Vec<usize> = (0..tiles.len()).filter(|i| !graded_as(&tiles[*i]).is_empty()).collect();
    for pair in worded.windows(2) {
        tiles.swap(pair[0], pair[1]);
        if !solved(&tiles) {
            return Some(tiles);
        }
        tiles.swap(pair[0], pair[1]);
    }
    None
}

/// Groups of four words for match rounds: at most `chunks` of them, drawn at
/// random from `pool`, each word in one group at most. Two words share a
/// group only if no tile of one could be paired with a tile of the other and
/// be right: they have no meaning in common ("ahí" and "allí" are both
/// "there"), and in Spanish, not the same definition either, and are no two
/// swear words that say much the same (`adults::alike`). A word without
/// a meaning in the round's language is left out, since its tile in the
/// other language would give its pair away.
pub(super) fn match_chunks(pool: &[WordCard], lang: &str, chunks: usize) -> Vec<Vec<WordCard>> {
    struct Entry {
        word: WordCard,
        lemma: String,
        shown: String,
        en: HashSet<String>,
        es: HashSet<String>,
    }
    let spanish = lang == "es";
    let mut used = HashSet::new();
    let mut open: Vec<Vec<Entry>> = Vec::new();
    let mut full = 0;
    for word in shuffle(pool.to_vec()) {
        if full >= chunks {
            break;
        }
        let meaning = if spanish { &word.gloss_es } else { &word.gloss_en };
        let Some(shown) = meaning.as_ref().map(|m| m.trim().to_lowercase()) else {
            continue;
        };
        if !used.insert(word.word_id) {
            continue;
        }
        let entry = Entry {
            lemma: word.lemma.to_lowercase(),
            shown,
            en: gloss_parts(word.gloss_en.as_deref()),
            es: gloss_parts(word.gloss_es.as_deref()),
            word,
        };
        let apart = |other: &Entry| {
            other.lemma != entry.lemma
                && other.shown != entry.shown
                && other.en.is_disjoint(&entry.en)
                && !adults::alike(&other.lemma, &entry.lemma)
                && (!spanish || other.es.is_disjoint(&entry.es))
        };
        match open.iter_mut().find(|chunk| chunk.len() < 4 && chunk.iter().all(apart)) {
            Some(chunk) => {
                chunk.push(entry);
                full += usize::from(chunk.len() == 4);
            }
            None => open.push(vec![entry]),
        }
    }
    open.into_iter()
        .filter(|chunk| chunk.len() == 4)
        .take(chunks)
        .map(|chunk| chunk.into_iter().map(|entry| entry.word).collect())
        .collect()
}
