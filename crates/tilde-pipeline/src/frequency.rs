//! How often each written form is used, from two corpora of spoken Spanish,
//! and how the two are weighed against each other.
//!
//! Film subtitles alone teach the Spanish of crime films: "sheriff" and
//! "coartada" came long before "gestión" and "formato". What people say in
//! their own videos corrects that, and has faults of its own ("suscribirse").
//! A word is common when both say so.

use crate::sources::write_gz;
use std::collections::HashMap;
use std::io::BufRead;
use std::path::Path;

pub type Counts = Vec<(String, u64)>;

fn is_letters(word: &str) -> bool {
    !word.is_empty() && word.chars().all(char::is_alphabetic)
}

/// Lowercases, adds up what that makes equal, and drops what no one could look
/// up: numbers, punctuation, and forms seen once or twice.
fn tidy(counts: impl Iterator<Item = (String, u64)>) -> Counts {
    let mut sum: HashMap<String, u64> = HashMap::new();
    for (word, count) in counts {
        // "sr." has a meaning the pipeline knows
        if is_letters(word.trim_end_matches('.')) {
            *sum.entry(word.to_lowercase()).or_default() += count;
        }
    }
    let mut out: Counts = sum.into_iter().filter(|(_, n)| *n >= 3).collect();
    out.sort_by(|a, b| b.1.cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
    out
}

/// FrequencyWords: "word count" lines.
pub fn frequency_words(text: impl BufRead) -> Result<Counts, String> {
    let mut rows = Vec::new();
    for line in text.lines() {
        let line = line.map_err(|e| format!("read FrequencyWords: {e}"))?;
        if let Some((word, count)) = line.split_once(' ') {
            if let Ok(count) = count.trim().parse() {
                rows.push((word.to_string(), count));
            }
        }
    }
    Ok(tidy(rows.into_iter()))
}

/// TUBELEX: a table whose first two columns are word and count, and whose last
/// row is a total.
pub fn tubelex(text: impl BufRead) -> Result<Counts, String> {
    let mut rows = Vec::new();
    for line in text.lines().skip(1) {
        let line = line.map_err(|e| format!("read TUBELEX: {e}"))?;
        let mut fields = line.split('\t');
        if let (Some(word), Some(Ok(count))) = (fields.next(), fields.next().map(str::parse)) {
            rows.push((word.to_string(), count));
        }
    }
    Ok(tidy(rows.into_iter()))
}

pub fn snapshot(counts: Counts, to: &Path) -> Result<(), String> {
    println!("    {} written forms", counts.len());
    write_gz(to, |out| {
        for (word, count) in &counts {
            writeln!(out, "{word}\t{count}")?;
        }
        Ok(())
    })
}

/// Reads back what `snapshot` wrote.
pub fn read(text: impl BufRead) -> Counts {
    text.lines()
        .map(|l| l.expect("read a frequency list"))
        .filter_map(|l| {
            let (word, count) = l.split_once('\t')?;
            Some((word.to_string(), count.parse().ok()?))
        })
        .collect()
}

/// What a word counts as in a corpus that doesn't have it, per million: enough
/// that a word one corpus lacks isn't thrown out, little enough that it comes
/// after those both have.
const UNSEEN: f64 = 0.2;

/// Ranks lemmas by two corpora at once: the geometric mean of how often each
/// uses the word, per million words. A mean of the plain counts would let
/// either corpus push up a word that only its own kind of video uses.
pub fn blend(a: Vec<(String, f64)>, b: Vec<(String, f64)>) -> Vec<(String, f64)> {
    let per_million = |ranked: Vec<(String, f64)>| -> HashMap<String, f64> {
        let total: f64 = ranked.iter().map(|(_, n)| n).sum();
        ranked
            .into_iter()
            .map(|(word, n)| (word, n * 1e6 / total.max(1.0)))
            .collect()
    };
    let (a, b) = (per_million(a), per_million(b));
    let mut out: Vec<(String, f64)> = a
        .keys()
        .chain(b.keys().filter(|w| !a.contains_key(*w)))
        .map(|word| {
            let in_corpus = |c: &HashMap<String, f64>| c.get(word).copied().unwrap_or(0.0) + UNSEEN;
            (word.clone(), (in_corpus(&a) * in_corpus(&b)).sqrt())
        })
        .collect();
    out.sort_by(|x, y| y.1.total_cmp(&x.1).then_with(|| x.0.cmp(&y.0)));
    out
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn counts_are_read_from_either_layout_and_tidied() {
        let films = "de 10\nDe 5\n¿ 99\nsr. 4\nraro 2\n";
        assert_eq!(
            frequency_words(films.as_bytes()).unwrap(),
            [("de".into(), 15), ("sr.".into(), 4)]
        );
        let youtube = "word\tcount\tvideos\nque\t7\t3\n2024\t9\t9\n[TOTAL]\t16\t9\n";
        assert_eq!(
            tubelex(youtube.as_bytes()).unwrap(),
            [("que".to_string(), 7)]
        );
    }

    #[test]
    fn a_word_both_corpora_use_beats_one_that_only_one_does() {
        let list = |rows: &[(&str, f64)]| -> Vec<(String, f64)> {
            rows.iter().map(|(w, n)| (w.to_string(), *n)).collect()
        };
        let films = list(&[("casa", 900.0), ("sheriff", 60.0), ("gestión", 40.0)]);
        let youtube = list(&[("casa", 880.0), ("suscribir", 70.0), ("gestión", 50.0)]);
        let order: Vec<String> = blend(films, youtube).into_iter().map(|(w, _)| w).collect();
        assert_eq!(order[..2], ["casa", "gestión"]);
        assert_eq!(order.len(), 4);
    }
}
