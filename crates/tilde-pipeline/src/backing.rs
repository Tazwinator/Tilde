//! What stands behind a meaning that was written by hand. Whoever writes one
//! can be wrong and sure of it, so each has to be in one of the sources too:
//! in a sense of the word in the English Wiktionary, among the translations of
//! the Spanish one, or in what people made of the word in Tatoeba's sentences.
//! One that is in none of them needs a row in `curation/backing.tsv` that says
//! who else says so. Without one the build stops.
//!
//! This is no judge of meanings: "to have" is in any sense of "tomar" that
//! says "to have a drink". It is there so that nothing is made up.

use crate::curation;
use crate::evidence::Evidence;
use crate::lexicon::Lemma;
use crate::sentences::{english_tokens, gloss_senses, English};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::Path;

/// What `backing.tsv` says of a meaning that nothing but our own judgement
/// stands behind.
const JUDGEMENT: &str = "judgement";

/// What the two dictionaries say about a word.
pub struct Dictionaries<'a> {
    /// The senses in the English Wiktionary, its base's for a form.
    pub english: &'a HashMap<String, Vec<String>>,
    /// The translations in the Spanish one.
    pub spanish: &'a HashMap<String, Vec<String>>,
}

/// A meaning that none of the sources has, and whose row is missing.
#[derive(Debug, PartialEq)]
pub struct Unbacked {
    pub word: String,
    pub meaning: String,
}

/// How many of the meanings each source has: one is counted for the first that
/// has it.
pub type Tally = BTreeMap<String, usize>;

/// The meanings of a gloss, notes and all: "coast (of a country); shore".
pub fn meanings(gloss: &str) -> Vec<String> {
    let mut all = vec![String::new()];
    let mut depth = 0u32;
    for c in gloss.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ => {}
        }
        match all.last_mut() {
            Some(_) if depth == 0 && matches!(c, ';' | ',') => all.push(String::new()),
            Some(last) => last.push(c),
            None => {}
        }
    }
    all.iter()
        .map(|m| m.trim().to_string())
        .filter(|m| !m.is_empty())
        .collect()
}

/// Holds every meaning of the words in `by_hand` against the sources. `noted`
/// is the text of `backing.tsv`: word, meaning, what backs it. An error for a
/// row of it that is for no meaning that there is.
pub fn check(
    words: &[Lemma],
    by_hand: &HashSet<&str>,
    dictionaries: &Dictionaries,
    evidence: &Evidence,
    english: &English,
    noted: &'static str,
) -> Result<(Tally, Vec<Unbacked>), String> {
    let mut notes: HashMap<(&str, &str), &str> = HashMap::new();
    for row in curation::rows(noted) {
        let fields: Vec<&str> = row.split('\t').map(str::trim).collect();
        let [word, meaning, source] = fields[..] else {
            return Err(format!(
                "backing.tsv: expected a word, a meaning and its source: {row:?}"
            ));
        };
        if source.is_empty() || notes.insert((word, meaning), source).is_some() {
            return Err(format!("backing.tsv: no source, or a second row: {row:?}"));
        }
    }
    let mut tally = Tally::new();
    let mut unbacked = Vec::new();
    let mut used: BTreeSet<(String, String)> = BTreeSet::new();
    let in_one = |of: &HashMap<String, Vec<String>>, word: &str, senses: &[Vec<String>]| {
        of.get(word).is_some_and(|glosses| {
            (glosses.iter()).any(|gloss| english.supports(senses, &english_tokens(gloss)))
        })
    };
    for w in words.iter().filter(|w| by_hand.contains(w.lemma.as_str())) {
        for meaning in meanings(&w.gloss) {
            let mut senses = gloss_senses(&meaning);
            if senses.is_empty() {
                // "(quedarse roque)", "to be": all note, or all small words
                senses = vec![english_tokens(&meaning)];
            }
            let by = if in_one(dictionaries.english, &w.lemma, &senses) {
                "the English Wiktionary"
            } else if in_one(dictionaries.spanish, &w.lemma, &senses) {
                "the Spanish Wiktionary"
            } else if evidence.bears_out(&senses, w) {
                "the translations on Tatoeba"
            } else if let Some(source) = notes.get(&(w.lemma.as_str(), meaning.as_str())).copied() {
                used.insert((w.lemma.clone(), meaning));
                match source == JUDGEMENT {
                    true => "our own judgement alone",
                    false => "a source noted in backing.tsv",
                }
            } else {
                unbacked.push(Unbacked {
                    word: w.lemma.clone(),
                    meaning,
                });
                continue;
            };
            *tally.entry(by.to_string()).or_default() += 1;
        }
    }
    let mut idle: Vec<String> = (notes.keys())
        .filter(|(word, meaning)| !used.contains(&(word.to_string(), meaning.to_string())))
        .map(|(word, meaning)| format!("{word}: {meaning}"))
        .collect();
    idle.sort();
    match idle.is_empty() {
        true => Ok((tally, unbacked)),
        false => Err(format!(
            "backing.tsv has rows that nothing needs, for a meaning that changed or that a \
             dictionary has:\n  {}",
            idle.join("\n  ")
        )),
    }
}

/// An error that names the meanings without a source.
pub fn all_backed(unbacked: &[Unbacked]) -> Result<(), String> {
    if unbacked.is_empty() {
        return Ok(());
    }
    let rows: Vec<String> = (unbacked.iter())
        .map(|u| format!("{}: {}", u.word, u.meaning))
        .collect();
    Err(format!(
        "no dictionary and no translation has these meanings, which were written by hand. Mend \
         them in curation/glosses.tsv, or look them up and say in curation/backing.tsv who has \
         them:\n  {}",
        rows.join("\n  ")
    ))
}

/// Writes them into `dir`, each with room for who has it.
pub fn to_look_up(dir: &Path, unbacked: &[Unbacked]) -> Result<(), String> {
    let path = dir.join("backing.tsv");
    let rows: String = (unbacked.iter())
        .map(|u| format!("{}\t{}\t\n", u.word, u.meaning))
        .collect();
    std::fs::create_dir_all(dir)
        .and_then(|()| std::fs::write(&path, rows))
        .map_err(|e| format!("write {}: {e}", path.display()))?;
    println!("    nobody: {} (in {})", unbacked.len(), path.display());
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sentences::Pair;

    /// "tomar", with a gloss written by hand, held against what two small
    /// dictionaries and some sentences say of it.
    fn hold(gloss: &str, noted: &'static str) -> Result<(Tally, Vec<String>), String> {
        let word = Lemma {
            lemma: "tomar".into(),
            gloss: gloss.into(),
            forms: vec![("tomo".into(), "presente|yo".into())],
            ..Default::default()
        };
        let other = Lemma {
            lemma: "nadie".into(),
            gloss: "made up".into(),
            ..Default::default()
        };
        let said = |senses: &[&str]| -> HashMap<String, Vec<String>> {
            HashMap::from([(
                "tomar".into(),
                senses.iter().map(|s| s.to_string()).collect(),
            )])
        };
        let pair = |es: &str, en: &str| Pair {
            es: es.into(),
            en: en.into(),
            credit: Default::default(),
            adult: false,
        };
        let cats = |n| pair(&format!("Veo {n} gatos."), "I see the cats.");
        let mut pairs: Vec<Pair> = (0..60).map(cats).collect();
        pairs.extend([
            pair("Tomo el sol.", "I sunbathe."),
            pair("Tomo el bus.", "I get on the bus and ride."),
            pair("Tomo un taxi.", "I ride in taxis and see them."),
        ]);
        let english = English::parse("have\thas,had").unwrap();
        let evidence = Evidence::new(&pairs, &english);
        let (tally, unbacked) = check(
            &[word, other],
            &HashSet::from(["tomar"]),
            &Dictionaries {
                english: &said(&["To take, seize (an object)", "to drink"]),
                spanish: &said(&["to catch"]),
            },
            &evidence,
            &english,
            noted,
        )?;
        Ok((tally, unbacked.into_iter().map(|u| u.meaning).collect()))
    }

    #[test]
    fn a_gloss_is_read_meaning_by_meaning_with_its_notes() {
        assert_eq!(
            meanings("coast (of a country, or an island); shore, seaside; "),
            ["coast (of a country, or an island)", "shore", "seaside"]
        );
        assert!(meanings("").is_empty());
    }

    #[test]
    fn a_meaning_written_by_hand_needs_somebody_else_who_has_it() {
        let (tally, unbacked) = hold("to take, to drink (beer); to catch; to ride", "").unwrap();
        assert!(unbacked.is_empty(), "{unbacked:?}");
        let tally: Vec<(&str, usize)> = tally.iter().map(|(who, n)| (who.as_str(), *n)).collect();
        assert_eq!(
            tally,
            [
                ("the English Wiktionary", 2),
                ("the Spanish Wiktionary", 1),
                ("the translations on Tatoeba", 1),
            ]
        );
        assert!(all_backed(&[]).is_ok());

        // one translation is not enough, nor a word that is in all of them;
        // what a word that isn't written by hand means is no matter of ours
        let (_, unbacked) = hold("to take; to swim, to sunbathe; to see", "").unwrap();
        assert_eq!(unbacked, ["to swim", "to sunbathe", "to see"]);
        let error = all_backed(&[Unbacked {
            word: "tomar".into(),
            meaning: "to swim".into(),
        }]);
        assert!(error.unwrap_err().contains("tomar: to swim"));
    }

    #[test]
    fn who_has_it_can_be_noted_but_not_for_nothing() {
        let noted = "# word, meaning, source\ntomar\tto swim\tCollins\ntomar\tto fly\tjudgement";
        let (tally, unbacked) = hold("to take; to swim; to fly", noted).unwrap();
        assert!(unbacked.is_empty());
        assert_eq!(tally["a source noted in backing.tsv"], 1);
        assert_eq!(tally["our own judgement alone"], 1);

        // the gloss changed and the row stayed, or a dictionary has it anyway
        for gloss in ["to take; to fly", "to take; to swim; to fly away"] {
            assert!(hold(gloss, noted).unwrap_err().contains("nothing needs"));
        }
        let error = hold("to take", "tomar\tto take\tCollins").unwrap_err();
        assert!(error.contains("tomar: to take"));
        for bad in [
            "tomar\tto swim",
            "tomar\tto swim\t",
            "tomar\ta\tb\ntomar\ta\tc",
        ] {
            assert!(hold("to take", bad).is_err(), "{bad}");
        }
    }
}
