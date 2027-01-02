//! What a word is used to mean, by how people translate the sentences it is
//! in. A dictionary lists "sapo" as a telltale before it says toad, and
//! "generador" as generating before generator; the translations know better.

use crate::lexicon::Lemma;
use crate::sentences::{english_tokens, gloss_senses, tokens, English, Pair};
use std::collections::{BTreeSet, HashMap};

/// Sentences read for a word: more would say the same.
const ENOUGH: usize = 400;

pub struct Evidence<'a> {
    english: &'a English,
    translations: Vec<Vec<String>>,
    /// Which sentences have a Spanish word.
    with: HashMap<String, Vec<u32>>,
}

impl<'a> Evidence<'a> {
    pub fn new(pairs: &[Pair], english: &'a English) -> Evidence<'a> {
        let mut with: HashMap<String, Vec<u32>> = HashMap::new();
        for (i, pair) in (0u32..).zip(pairs) {
            for token in tokens(&pair.es).into_iter().collect::<BTreeSet<_>>() {
                with.entry(token).or_default().push(i);
            }
        }
        Evidence {
            english,
            translations: pairs.iter().map(|p| english_tokens(&p.en)).collect(),
            with,
        }
    }

    /// The translations of sentences that have one of these forms.
    pub fn translations(&self, forms: &BTreeSet<&str>) -> Vec<&[String]> {
        let found: BTreeSet<u32> = forms
            .iter()
            .filter_map(|f| self.with.get(*f))
            .flatten()
            .copied()
            .collect();
        // spread over all of them: neighbours are often variants of one
        found
            .iter()
            .step_by(found.len().div_ceil(ENOUGH).max(1))
            .map(|i| self.translations[*i as usize].as_slice())
            .collect()
    }

    /// How many of these translations say `gloss`.
    pub fn says(&self, gloss: &str, translations: &[&[String]]) -> usize {
        let senses = gloss_senses(gloss);
        translations
            .iter()
            .filter(|t| self.english.supports(&senses, t))
            .count()
    }

    /// Whether the translations of a word's sentences bear out one of these
    /// senses: they have it more than once, and far more often than any
    /// sentence does, or "to be" would be what every word means.
    pub fn bears_out(&self, senses: &[Vec<String>], word: &Lemma) -> bool {
        const TIMES: usize = 2;
        const MORE_OFTEN: usize = 5;
        let forms: BTreeSet<&str> = std::iter::once(word.lemma.as_str())
            .chain(word.forms.iter().map(|(form, _)| form.as_str()))
            .collect();
        let count = |said: &mut dyn Iterator<Item = &[String]>| {
            said.fold((0, 0), |(has, all), t| {
                (has + usize::from(self.english.supports(senses, t)), all + 1)
            })
        };
        let (has, all) = count(&mut self.translations(&forms).into_iter());
        if has < TIMES {
            return false;
        }
        // one in ten of all of them tells as much as all
        let any = self.translations.iter().step_by(10).map(Vec::as_slice);
        let (by_chance, of) = count(&mut any.into_iter());
        has * of >= MORE_OFTEN * by_chance * all
    }
}
