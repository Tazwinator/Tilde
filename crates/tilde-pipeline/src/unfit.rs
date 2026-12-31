//! What an example may not say: `curation/unfit.tsv` lists the words, Spanish
//! and English, that keep a pair of sentences out of the database.
//!
//! The sources are written by anybody, and nobody screens them for a course.
//! So a pair is judged by its words before anything is picked from it, for a
//! word or for a set phrase, and what the list can't tell by a word goes in
//! `curation/bad_sentences.txt`.

use crate::sentences::{english_tokens, sentence_key, tokens};
use std::collections::HashSet;
use tilde_core::srt::strip_accents;

/// A word, or several in a row; one that ends in `*` stands for every word
/// that begins so.
struct Term {
    text: String,
    words: Vec<String>,
}

impl Term {
    /// An error for one that could never be found, or would be everywhere.
    fn parse(text: &str) -> Result<Term, String> {
        let words: Vec<String> = text.split(' ').map(str::to_string).collect();
        for word in &words {
            let letters = word.strip_suffix('*').unwrap_or(word);
            let shortest = if letters == word { 1 } else { 3 };
            let plain = |c: char| c.is_alphabetic() && c.is_lowercase() || c == '\'';
            if letters.chars().count() < shortest || !letters.chars().all(plain) {
                return Err("not a lowercase word".into());
            }
            if strip_accents(letters) != letters {
                return Err("write it without accents".into());
            }
        }
        Ok(Term {
            text: text.to_string(),
            words,
        })
    }

    fn is_in(&self, said: &[String]) -> bool {
        said.windows(self.words.len()).any(|run| {
            self.words.iter().zip(run).all(|(word, said)| {
                match word.strip_suffix('*') {
                    Some(start) => said.starts_with(start),
                    // "the bitch's": the word before the apostrophe
                    None => said == word || said.strip_suffix("'s") == Some(word),
                }
            })
        })
    }
}

#[derive(Default)]
pub struct Unfit {
    spanish: Vec<Term>,
    english: Vec<Term>,
    /// Swearing. In the English it is a fair translation of Spanish that
    /// swears, and wrong for any other: "Cállate la boca" isn't "Shut the
    /// fuck up".
    spanish_swearing: Vec<Term>,
    english_swearing: Vec<Term>,
    /// Spanish sentences and phrases that were read and found fit to stay,
    /// whatever words they have.
    kept: HashSet<String>,
}

impl Unfit {
    /// Reads `kind<TAB>term` lines (see curation/unfit.tsv); `#` comments and
    /// blank lines are skipped. Anything else is an error naming the line: a
    /// term that is silently dropped lets through what it was to stop.
    pub fn parse(text: &str) -> Result<Unfit, String> {
        let mut unfit = Unfit::default();
        let mut listed = HashSet::new();
        for (n, line) in text.lines().enumerate() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let at = |what: &str| format!("line {}: {what}: {line:?}", n + 1);
            let (kind, term) = line.split_once('\t').ok_or_else(|| at("no tab"))?;
            if !listed.insert(line) {
                return Err(at("listed twice"));
            }
            let list = match kind {
                "es" => &mut unfit.spanish,
                "en" => &mut unfit.english,
                "es swearing" => &mut unfit.spanish_swearing,
                "en swearing" => &mut unfit.english_swearing,
                "keep" => {
                    unfit.kept.insert(sentence_key(term));
                    continue;
                }
                _ => return Err(at("unknown kind")),
            };
            list.push(Term::parse(term).map_err(|e| at(&e))?);
        }
        Ok(unfit)
    }

    /// The term that rules this pair out, if one does.
    pub fn term(&self, es: &str, en: &str) -> Option<&str> {
        if self.kept.contains(&sentence_key(es)) {
            return None;
        }
        let es: Vec<String> = tokens(es).iter().map(|t| strip_accents(t)).collect();
        let en = english_tokens(en);
        let find = |terms: &'_ [Term], said: &[String]| terms.iter().position(|t| t.is_in(said));
        find(&self.spanish, &es)
            .map(|i| &self.spanish[i])
            .or_else(|| find(&self.english, &en).map(|i| &self.english[i]))
            .or_else(|| {
                let i = find(&self.english_swearing, &en)?;
                match find(&self.spanish_swearing, &es) {
                    Some(_) => None,
                    None => Some(&self.english_swearing[i]),
                }
            })
            .map(|term| term.text.as_str())
    }

    /// The sentences and phrases to keep that are not among `present`: stale
    /// curation.
    pub fn not_found<'a>(&self, present: impl Iterator<Item = &'a str>) -> Vec<&str> {
        let present: HashSet<String> = present.map(sentence_key).collect();
        let mut missing: Vec<&str> = self
            .kept
            .iter()
            .filter(|k| !present.contains(*k))
            .map(String::as_str)
            .collect();
        missing.sort_unstable();
        missing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const LIST: &str = "# comment\n\nen\tkilled himself\nen\tsex\nes\tpezon*\n\
        en swearing\tfuck*\nes swearing\tjod*\nkeep\tEl sexo débil.\nkeep\tdel mismo sexo\n";

    #[test]
    fn a_word_in_either_language_rules_a_pair_out() {
        let unfit = Unfit::parse(LIST).unwrap();
        assert_eq!(unfit.term("Le vi los pezones.", "I saw."), Some("pezon*"));
        assert_eq!(unfit.term("Un pezón.", "One."), Some("pezon*"));
        assert_eq!(unfit.term("Es SEXO.", "It's Sex!"), Some("sex"));
        assert_eq!(unfit.term("Eso.", "The sex's fine."), Some("sex"));
        // the words of a term come in a row, and whole unless it ends in *
        let himself = "He killed himself.";
        assert_eq!(unfit.term("Se mató.", himself), Some("killed himself"));
        assert_eq!(unfit.term("Lo mató.", "He killed it himself."), None);
        assert_eq!(unfit.term("Vive en Sussex.", "He lives in Sussex."), None);
        assert_eq!(unfit.term("Son seis.", "They are sextuplets."), None);
    }

    #[test]
    fn english_swears_only_where_the_spanish_does() {
        let unfit = Unfit::parse(LIST).unwrap();
        let swears = "Shut the fuck up!";
        assert_eq!(unfit.term("¡Cállate la boca!", swears), Some("fuck*"));
        assert_eq!(unfit.term("¡Cállate, joder!", swears), None);
        assert_eq!(unfit.term("¡Cállate, joder!", "Shut up!"), None);
        // which excuses nothing else
        assert_eq!(unfit.term("Jodido sexo.", "Fucking sex."), Some("sex"));
    }

    #[test]
    fn what_was_read_and_found_fit_stays() {
        let unfit = Unfit::parse(LIST).unwrap();
        assert_eq!(unfit.term(" el sexo débil. ", "The weaker sex."), None);
        assert_eq!(unfit.term("del mismo sexo", "same-sex"), None);
        // the whole of it, not anything that has it
        assert!(unfit
            .term("Son del mismo sexo.", "They are of the same sex.")
            .is_some());
        assert_eq!(
            unfit.not_found(["El sexo débil.", "Otra."].into_iter()),
            ["del mismo sexo"]
        );
    }

    #[test]
    fn a_list_with_a_mistake_in_it_is_refused() {
        for bad in [
            "sex",
            "en sex",
            "eng\tsex",
            "en\t",
            "en\tSex",
            "en\tsex ",
            "en\t*",
            "en\tse*",
            "en\tse*x",
            "en\tsex\tnote",
            "es\tpezón",
            "en\tsex\nen\tsex",
        ] {
            assert!(Unfit::parse(bad).is_err(), "accepted {bad:?}");
        }
    }
}
