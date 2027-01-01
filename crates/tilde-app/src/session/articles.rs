//! The rounds that ask for the article of a noun: "el" or "la".
//!
//! They are about its gender, which has review dates of its own: whoever says
//! "el mano" still knows what "mano" means.

use super::ladder::KNOWN_ALREADY;
use super::options::gloss_of;
use super::{random, GenCtx};
use crate::content::ContentDb;
use crate::deck::{self, Subject};
use rusqlite::Connection;
use std::collections::HashSet;
use tilde_core::types::{Round, WordCard};

/// The kind of these cards in `items`. The key is the word's id.
pub const KIND: &str = "gender";

/// Beyond this rank the nouns are mostly loanwords and names, and nobody has
/// looked at whether the dictionary has their articles right.
const RAREST: i64 = 6500;

/// Nouns that are not asked about.
const NOT_ASKED: &[&str] = &[
    // more than one gender, by meaning, by who it is or by taste. Those that
    // the dictionary has with "el/la" are left out without being named here
    "bebé", "capital", "coma", "cura", "disco", "editorial", "final", "frente", "génesis", "lente", "maratón", "modelo",
    "orden", "pendiente", "policía", "radio", "titular",
    // nobody needs to learn these
    "actriz", "barón", "compadre", "conde", "dios", "duque", "hombre", "madame", "madre", "mami", "mamá", "marqués", "mujer",
    "padre", "papi", "papá", "príncipe", "rey", "varón",
];

/// What the end of a noun says about its gender: nearly always this one. The
/// longest first: "-ción" before "-ión". The last says whether the player is
/// expected to know it, or only told after a miss.
const ENDINGS: &[(&str, &str, bool)] = &[
    ("ción", "f", true),
    ("sión", "f", true),
    ("umbre", "f", true),
    ("dad", "f", true),
    ("tad", "f", true),
    ("tud", "f", true),
    ("ión", "f", false),
    ("aje", "m", false),
    ("or", "m", false),
    ("o", "m", true),
    ("a", "f", true),
];

/// Whether, and how much, a noun's gender is worth asking about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(super) enum Hint {
    /// "la casa": the ending gives it away.
    Usual,
    /// "la noche": nothing to go by.
    Silent,
    /// "la mano", "el agua": what there is to go by is wrong.
    Misleading,
}

impl Hint {
    /// How often it comes up as something new, next to the others. Of the
    /// nouns that the player meets, three in four are `Usual`.
    fn weight(self) -> u64 {
        match self {
            Hint::Usual => 1,
            Hint::Silent => 6,
            Hint::Misleading => 12,
        }
    }
}

/// The ending of a noun that says something, the gender it says, and whether
/// the player is expected to know that.
fn ending_of(noun: &str) -> Option<(&'static str, &'static str, bool)> {
    ENDINGS.iter().find(|(ending, ..)| noun.ends_with(ending)).copied()
}

pub(super) fn hint_of(noun: &WordCard) -> Hint {
    let gender = noun.gender.as_deref();
    match ending_of(&noun.lemma) {
        _ if noun.article.as_deref() == Some("el") && gender == Some("f") => Hint::Misleading,
        Some((_, says, _)) if gender != Some(says) => Hint::Misleading,
        Some((.., true)) => Hint::Usual,
        _ => Hint::Silent,
    }
}

/// Whether a word is a noun with one right article.
pub(super) fn is_asked(word: &WordCard) -> bool {
    has_one_article(word) && !NOT_ASKED.contains(&word.lemma.as_str())
}

/// Whether the dictionary says so.
fn has_one_article(word: &WordCard) -> bool {
    word.pos.as_deref() == Some("noun")
        && matches!(word.article.as_deref(), Some("el" | "la"))
        && matches!(word.gender.as_deref(), Some("m" | "f"))
        && word.gloss_en.is_some()
        && word.rank <= RAREST
}

/// The words whose meaning the player has got right twice, or says that they
/// know: their gender is next.
fn meaning_known(user: &Connection) -> Vec<i64> {
    user.prepare(
        "SELECT word_id FROM cards WHERE stability >= ?1 OR word_id IN (
             SELECT word_id FROM reviews WHERE grade > 1 GROUP BY word_id HAVING COUNT(*) >= 2)",
    )
    .and_then(|mut stmt| stmt.query_map([KNOWN_ALREADY], |r| r.get(0))?.collect())
    .unwrap_or_default()
}

/// The nouns to ask about, the one to ask first first: those that are due,
/// then new ones, and if `ahead`, the ones that will be due soonest. All of
/// them words that the player has met, and hasn't started over with since.
pub(super) fn to_ask(ctx: &GenCtx, n: usize, ahead: bool) -> Vec<WordCard> {
    let cards = deck::items(ctx.user, KIND);
    let noun = |id: &i64| ctx.content.word(*id).filter(|word| is_asked(word) && ctx.reader.has_met(*id));
    let mut asked: Vec<(i64, f64)> = cards.iter().filter_map(|(key, card)| Some((key.parse().ok()?, card.due_ts))).collect();
    asked.sort_by(|a, b| a.1.total_cmp(&b.1).then(a.0.cmp(&b.0)));
    let (due, later): (Vec<_>, Vec<_>) = asked.iter().partition(|(_, due)| *due <= deck::now());

    let mut nouns: Vec<WordCard> = due.iter().filter_map(|(id, _)| noun(id)).take(n).collect();
    if nouns.len() < n {
        let known: HashSet<i64> = asked.iter().map(|(id, _)| *id).collect();
        let new = meaning_known(ctx.user).into_iter().filter(|id| !known.contains(id)).filter_map(|id| noun(&id)).collect();
        nouns.extend(some_of(new, n - nouns.len()));
    }
    if ahead {
        nouns.extend(later.iter().filter_map(|(id, _)| noun(id)).take(n - nouns.len()));
    }
    nouns
}

/// `n` of these nouns by chance: about as many feminine as masculine, or "el"
/// would be the answer to most of the hard ones, and more often those whose
/// ending is no help.
fn some_of(nouns: Vec<WordCard>, n: usize) -> Vec<WordCard> {
    let (mut la, mut el): (Vec<_>, Vec<_>) = nouns.into_iter().partition(|noun| noun.article.as_deref() == Some("la"));
    let mut picked = Vec::new();
    while picked.len() < n && la.len() + el.len() > 0 {
        let from = if el.is_empty() || (!la.is_empty() && random().is_multiple_of(2)) { &mut la } else { &mut el };
        let mut left = random() % from.iter().map(|noun| hint_of(noun).weight()).sum::<u64>();
        let at = from.iter().position(|noun| {
            let weight = hint_of(noun).weight();
            let here = left < weight;
            left = left.saturating_sub(weight);
            here
        });
        picked.extend(at.map(|at| from.swap_remove(at)));
    }
    picked
}

pub(super) fn round(ctx: &GenCtx, id: i64, noun: &WordCard) -> (Round, &'static str) {
    let (article, gender) = (noun.article.clone().unwrap_or_default(), noun.gender.clone().unwrap_or_default());
    let ending = ending_of(&noun.lemma);
    let audio_base64 = ctx.audio(&format!("{article} {}", noun.lemma));
    (
        Round::Article {
            id,
            word_id: noun.word_id,
            noun: noun.lemma.clone(),
            gloss: gloss_of(noun, &ctx.definition_lang),
            exception: ending.is_some_and(|(_, says, _)| says != gender),
            ending: ending.map(|(ending, ..)| ending.to_string()),
            article,
            gender,
            audio_base64,
        },
        "article",
    )
}

/// What a right answer is worth. Where the ending gives the gender away there
/// is little to remember, and it needn't come back soon.
pub fn right_answer(exception: bool, ending: Option<&str>, article: &str, gender: &str) -> i32 {
    let expected = ENDINGS.iter().any(|(known, _, expected)| Some(*known) == ending && *expected);
    if expected && !exception && !(article == "el" && gender == "f") {
        4
    } else {
        3
    }
}

pub fn subject(word_id: i64) -> Subject {
    Subject::Item { kind: KIND, key: word_id.to_string() }
}

/// How many genders are due again.
pub(super) fn due(user: &Connection, content: &ContentDb) -> usize {
    let met = deck::card_ids(user);
    let due = deck::items(user, KIND).into_iter().filter(|(_, card)| card.is_due());
    let words = due.filter_map(|(key, _)| key.parse().ok()).filter(|id| met.contains(id));
    words.filter_map(|id| content.word(id)).filter(is_asked).count()
}

#[cfg(test)]
mod tests {
    use super::*;

    fn content() -> ContentDb {
        ContentDb::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db"))).unwrap()
    }

    fn nouns(content: &ContentDb) -> Vec<WordCard> {
        content.teachable_below(RAREST + 1).into_iter().filter_map(|id| content.word(id)).filter(is_asked).collect()
    }

    #[test]
    fn the_nouns_left_out_would_be_asked_otherwise() {
        let content = content();
        for name in NOT_ASKED {
            let words: Vec<_> = content.word_ids_by_lemma(name).into_iter().filter_map(|id| content.word(id)).collect();
            assert!(words.iter().any(has_one_article), "\"{name}\" needn't be left out");
        }
        // what is the one for a man and the other for a woman has both
        for name in ["líder", "cliente", "presidente", "artista"] {
            let word = content.word_ids_by_lemma(name).into_iter().find_map(|id| content.word(id)).unwrap();
            assert!(word.article.as_deref() == Some("el/la") && !is_asked(&word), "{name}");
        }
    }

    #[test]
    fn an_ending_is_a_help_or_none_or_a_trap() {
        let content = content();
        let nouns = nouns(&content);
        let hint = |lemma: &str| nouns.iter().find(|w| w.lemma == lemma).map(hint_of);
        for noun in ["casa", "libro", "canción", "ciudad", "libertad", "actitud", "costumbre", "decisión"] {
            assert_eq!(hint(noun), Some(Hint::Usual), "{noun}");
        }
        for noun in ["noche", "coche", "viaje", "color", "reunión", "árbol", "sal", "sofá"] {
            assert_eq!(hint(noun), Some(Hint::Silent), "{noun}");
        }
        for noun in ["mano", "problema", "día", "foto", "flor", "avión", "agua", "hambre", "mapa"] {
            assert_eq!(hint(noun), Some(Hint::Misleading), "{noun}");
        }
        for noun in ["frente", "capital", "artista", "gafas", "hombre", "comer"] {
            assert_eq!(hint(noun), None, "{noun}");
        }
        // what the plan promised: of the 2,000 commonest words, some 230
        // nouns whose ending is no help, and three times as many where it is
        let common: Vec<Hint> = nouns.iter().filter(|w| w.rank <= 2000).map(hint_of).collect();
        let hard = common.iter().filter(|hint| **hint != Hint::Usual).count();
        assert!((160..260).contains(&hard) && common.len() > 3 * hard, "{hard} of {}", common.len());
    }

    #[test]
    fn what_is_picked_is_mostly_hard_and_half_feminine() {
        let content = content();
        let all: Vec<WordCard> = nouns(&content).into_iter().filter(|w| w.rank <= 1000).collect();
        let picked: Vec<WordCard> = (0..60).flat_map(|_| some_of(all.clone(), 10)).collect();
        assert_eq!(picked.len(), 600);
        let feminine = picked.iter().filter(|w| w.article.as_deref() == Some("la")).count();
        assert!((230..370).contains(&feminine), "{feminine} of 600");
        let hard = picked.iter().filter(|w| hint_of(w) != Hint::Usual).count();
        assert!(hard > 300, "{hard} of 600");
        // and never the same one twice
        let once: HashSet<i64> = some_of(all.clone(), usize::MAX).iter().map(|w| w.word_id).collect();
        assert_eq!(once.len(), all.len());
    }

    #[test]
    fn only_what_the_ending_gives_away_counts_as_easy() {
        assert_eq!(right_answer(false, Some("ción"), "la", "f"), 4);
        assert_eq!(right_answer(false, Some("aje"), "el", "m"), 3);
        assert_eq!(right_answer(false, None, "la", "f"), 3);
        assert_eq!(right_answer(true, Some("a"), "el", "m"), 3);
        assert_eq!(right_answer(false, Some("a"), "el", "f"), 3);
    }
}
