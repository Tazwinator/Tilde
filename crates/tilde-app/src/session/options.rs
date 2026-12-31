//! What a round offers to pick from, and the language its meanings are in.

use super::shuffle;
use crate::adults;
use crate::content::{gloss_parts, ContentDb};
use std::collections::HashSet;
use tilde_core::types::WordCard;

/// The language a round about `w` shows meanings in. Spanish only if the
/// word has a Spanish definition; otherwise the whole round is in English.
/// A round never mixes the two: the one English gloss among Spanish
/// definitions is the answer, or is plainly not.
pub(super) fn meaning_lang(w: &WordCard, definition_lang: &str) -> &'static str {
    if definition_lang == "es" && w.gloss_es.is_some() {
        "es"
    } else {
        "en"
    }
}

/// The word's meaning in the round's language (see `meaning_lang`).
pub(super) fn gloss_in(w: &WordCard, lang: &str) -> String {
    let gloss = if lang == "es" { &w.gloss_es } else { &w.gloss_en };
    gloss.clone().unwrap_or_else(|| w.lemma.clone())
}

/// The word's meaning where it is shown on its own: in Spanish if the player
/// asked for that and there is a definition, else in English.
pub(super) fn gloss_of(w: &WordCard, definition_lang: &str) -> String {
    gloss_in(w, meaning_lang(w, definition_lang))
}

/// What the option buttons of a multiple-choice round show, and how the
/// player gets the word they are asked about.
#[derive(Clone, Copy, PartialEq)]
pub(super) enum Shown {
    /// Meanings, for a word the player reads.
    Meaning,
    /// Words, for a meaning the player reads.
    Word,
    /// Words, for a word the player only hears.
    Heard,
    /// Meanings, for a word the player only hears (sidecar).
    HeardMeaning,
}

/// How a word sounds, near enough: accents, a silent "h", "b"/"v" and
/// "ll"/"y" make no difference to the ear, so "sí" and "si", "hola" and
/// "ola", "valla" and "vaya" can't be told apart in a round that is only
/// heard. "ñ" is a sound of its own.
pub(super) fn sound_key(word: &str) -> String {
    let mut key = String::new();
    let mut before = None;
    for c in tilde_core::srt::strip_accents(&word.to_lowercase()).chars() {
        match c {
            'h' if before != Some('c') => {}
            'v' => key.push('b'),
            c => key.push(c),
        }
        before = Some(c);
    }
    key.replace("ll", "y")
}

/// The options of a multiple-choice round about `w`, shuffled, and where the
/// right one is. Every round with options gets them here, so that all keep
/// the same promises: four options (wrong answers come from other word
/// classes when the word's own runs out), no two that read the same, and
/// none that is right as well:
/// - no wrong answer shares a meaning with the word (`distractor_candidates`);
/// - no two wrong answers share a meaning either: "a, an" next to "a, an;
///   one" tells the player that neither is the answer;
/// - meanings are all in one language, and where a Spanish definition is
///   shown, no word is offered that it defines too;
/// - for a word that is only heard, nothing that sounds like it, or like
///   another option;
/// - next to a word for adults, others of its kind, as far as there are any
///   (`adults_like`): among harmless ones it would be no question.
pub(super) fn options_for(content: &ContentDb, w: &WordCard, shown: Shown, definition_lang: &str) -> (Vec<String>, i32) {
    let mut candidates = adults_like(content, w);
    candidates.extend(content.distractor_candidates(w, 40));
    options_from(w, candidates, shown, definition_lang)
}

/// For a word that is only for adults, the others to offer as wrong answers,
/// those of its own part of speech first. None that could stand for it, and
/// no slur: nobody should be told that one is the wrong word here, as if there
/// were a right place for it. Nothing for any other word.
pub(super) fn adults_like(content: &ContentDb, w: &WordCard) -> Vec<WordCard> {
    if !content.is_adult(w.word_id) {
        return Vec::new();
    }
    let meanings = gloss_parts(w.gloss_en.as_deref());
    let mut others = shuffle(content.adult_words());
    others.retain(|other| {
        other.word_id != w.word_id
            && !adults::is_slur(&other.lemma)
            && !adults::alike(&other.lemma, &w.lemma)
            && gloss_parts(other.gloss_en.as_deref()).is_disjoint(&meanings)
    });
    others.sort_by_key(|other| other.pos != w.pos);
    others
}

/// `options_for`, given the words to pick the wrong answers from, best first.
pub(super) fn options_from(w: &WordCard, candidates: Vec<WordCard>, shown: Shown, definition_lang: &str) -> (Vec<String>, i32) {
    let lang = meaning_lang(w, definition_lang);
    let meanings = matches!(shown, Shown::Meaning | Shown::HeardMeaning);
    let heard = matches!(shown, Shown::Heard | Shown::HeardMeaning);
    // the Spanish definition, when the round shows it: on the buttons, or as
    // the prompt the words are picked for
    let definition = (lang == "es" && shown != Shown::Heard).then(|| gloss_parts(w.gloss_es.as_deref()));
    let text = |word: &WordCard| if meanings { gloss_in(word, lang) } else { word.lemma.clone() };
    let reads = |text: &str| text.trim().to_lowercase();

    let answer = text(w);
    let mut options = vec![answer.clone()];
    let mut read: HashSet<String> = HashSet::from([reads(&answer)]);
    // the meanings on the buttons so far, piece by piece
    let pieces = |option: &str| if meanings { gloss_parts(Some(option)) } else { HashSet::new() };
    let mut said = pieces(&answer);
    let mut sounds: HashSet<String> = HashSet::from([sound_key(&w.lemma)]);
    for d in candidates {
        if options.len() == 4 {
            break;
        }
        if let Some(definition) = &definition {
            if meanings && d.gloss_es.is_none() {
                continue;
            }
            if !gloss_parts(d.gloss_es.as_deref()).is_disjoint(definition) {
                continue;
            }
        }
        let option = text(&d);
        let says = pieces(&option);
        if read.contains(&reads(&option)) || (heard && sounds.contains(&sound_key(&d.lemma))) || !says.is_disjoint(&said) {
            continue;
        }
        said.extend(says);
        read.insert(reads(&option));
        sounds.insert(sound_key(&d.lemma));
        options.push(option);
    }
    let options = shuffle(options);
    // exact, since no two options read the same
    let answer_index = options.iter().position(|o| *o == answer).unwrap_or(0) as i32;
    (options, answer_index)
}
