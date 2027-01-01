//! Keeps mended faults from coming back. The sources change under us (people
//! edit Wiktionary every day), so a word that reads well today can read badly
//! after the next refresh, and nobody reads 13,000 words again.
//!
//! What was wrong once and must not be again is a row of
//! `curation/promises.tsv`, and a build that breaks one stops. What only looks
//! wrong is listed at the end of a build, for a person to judge before the
//! database is published.

use crate::definiciones::{Definition, Sure};
use crate::ids::Listed;
use crate::lexicon::Lemma;
use std::collections::{HashMap, HashSet};

/// What a row of promises.tsv says of a word.
#[derive(Debug, PartialEq)]
enum Promise<'a> {
    /// Its meaning starts with this.
    Means(&'a str),
    Article(&'a str),
    /// It is among so many commonest words.
    Within(i64),
    /// It is not among them.
    Beyond(i64),
    /// It is no word of its own.
    Gone,
}

fn promises(text: &'static str) -> Result<Vec<(&'static str, Promise<'static>)>, String> {
    crate::curation::rows(text)
        .map(|row| {
            let wrong = || format!("promises.tsv: what does this say? {row:?}");
            let fields: Vec<&str> = row.split('\t').collect();
            let [word, what, value] = fields[..] else {
                return Err(wrong());
            };
            let promise = match (what, value) {
                ("means", meaning) if !meaning.is_empty() => Promise::Means(meaning),
                ("article", "el" | "la" | "el/la" | "los" | "las") => Promise::Article(value),
                ("within", rank) => Promise::Within(rank.parse().map_err(|_| wrong())?),
                ("beyond", rank) => Promise::Beyond(rank.parse().map_err(|_| wrong())?),
                ("gone", "-") => Promise::Gone,
                _ => return Err(wrong()),
            };
            Ok((word, promise))
        })
        .collect()
}

/// Stops a build in which something is wrong again that was mended before.
pub fn keeps_promises(text: &'static str, words: &[Listed]) -> Result<(), String> {
    let by_lemma: HashMap<&str, &Listed> = words.iter().map(|w| (w.lemma.as_str(), w)).collect();
    let mut broken: Vec<String> = Vec::new();
    for (lemma, promise) in promises(text)? {
        let word = by_lemma.get(lemma);
        let kept = match (&promise, word) {
            (Promise::Gone, word) => word.is_none(),
            (_, None) => false,
            (Promise::Means(meaning), Some(w)) => w.gloss.starts_with(meaning),
            (Promise::Article(article), Some(w)) => w.article.as_deref() == Some(article),
            (Promise::Within(rank), Some(w)) => w.rank <= *rank,
            (Promise::Beyond(rank), Some(w)) => w.rank > *rank,
        };
        if !kept {
            broken.push(match word {
                Some(w) => format!(
                    "{lemma}: {promise:?}, but it is {}{} (number {})",
                    w.article
                        .as_ref()
                        .map_or(String::new(), |a| format!("{a} … ")),
                    w.gloss,
                    w.rank
                ),
                None => format!("{lemma}: {promise:?}, but it is not in the list"),
            });
        }
    }
    match broken.is_empty() {
        true => Ok(()),
        false => Err(format!(
            "what was mended once is wrong again. Nothing was written. Mend it in curation/, or \
             change curation/promises.tsv if it is right now:\n  {}",
            broken.join("\n  ")
        )),
    }
}

/// Stops a build that lost much of what the published database has: a source
/// whose layout changed reads as an empty one.
pub fn not_shrunk(what: &str, before: usize, after: usize) -> Result<(), String> {
    match after * 10 < before * 9 {
        true => Err(format!(
            "only {after} {what}, and {before} in the published database. Nothing was written. \
             Has one of the sources changed its layout?"
        )),
        false => Ok(()),
    }
}

/// Stops a build from a source that has hardly anything to read in it. The
/// other check can't tell: a word stays once it is in the list, however rare.
pub fn at_least(floor: usize, what: &str, found: usize) -> Result<(), String> {
    match found < floor {
        true => Err(format!(
            "only {found} {what}, where there should be {floor} or more. Nothing was written. \
             Has the source changed its layout?"
        )),
        false => Ok(()),
    }
}

/// How far down the list a person has read every definition.
const READ: usize = 3_000;
/// How far down it pays to look at what a program chose.
const COMMON: usize = 8_000;
/// So many examples and none that shows the meaning: is it the right one?
const ENOUGH: u32 = 5;

/// What is odd about a meaning, if anything.
fn odd_gloss(w: &Lemma) -> Option<&'static str> {
    const POINTS_ELSEWHERE: [&str; 8] = [
        "form of",
        "plural of",
        "feminine of",
        "misspelling",
        "spelling of",
        "synonym of",
        "diminutive of",
        "abbreviation of",
    ];
    if w.gloss.ends_with('…') {
        Some("cut short")
    } else if w.gloss.starts_with("see ") || POINTS_ELSEWHERE.iter().any(|p| w.gloss.contains(p)) {
        Some("points to another word")
    } else if w.pos == "verb" && !w.gloss.contains("to ") {
        Some("a verb without its to")
    } else {
        None
    }
}

/// What is odd about a definition, if anything. It is the prompt of questions
/// whose answer is its word, so it may have no form of that in it.
fn odd_definition(w: &Lemma, text: &str) -> Option<&'static str> {
    let forms: HashSet<&str> = w.forms.iter().map(|(form, _)| form.as_str()).collect();
    let gives_away = crate::sentences::tokens(text)
        .iter()
        .any(|t| t.chars().count() > 3 && (*t == w.lemma || forms.contains(t.as_str())));
    if gives_away {
        Some("has the word in it")
    } else if text.ends_with('…') {
        Some("cut short")
    } else {
        None
    }
}

/// What a person should look at before the database is published: headings,
/// each with its words, the commonest first. `shown` is how many examples each
/// of `words` has, and in how many the English shows its meaning.
pub fn to_look_at(
    words: &[Lemma],
    definitions: &HashMap<String, Definition>,
    shown: &[(u32, u32)],
) -> Vec<(String, Vec<String>)> {
    let common = || words.iter().enumerate().take(COMMON);
    let meanings = (words.iter())
        .filter_map(|w| Some(format!("{}: {} ({})", w.lemma, w.gloss, odd_gloss(w)?)));
    let second = words.iter().filter_map(|w| {
        let first = w.passed_over.as_deref()?;
        Some(format!("{}: {} (first: {first})", w.lemma, w.gloss))
    });
    let unread = (words.iter().take(READ))
        .filter(|w| {
            definitions
                .get(&w.lemma)
                .is_some_and(|d| d.sure != Sure::Reviewed)
        })
        .map(|w| w.lemma.clone());
    let odd = common().filter_map(|(_, w)| {
        let text = w.gloss_es.as_deref()?;
        Some(format!(
            "{}: {text} ({})",
            w.lemma,
            odd_definition(w, text)?
        ))
    });
    let doubtful = common()
        .filter(|(_, w)| {
            definitions
                .get(&w.lemma)
                .is_some_and(|d| d.sure == Sure::Doubtful)
        })
        .map(|(_, w)| {
            let definition = w.gloss_es.as_deref().unwrap_or_default();
            format!("{} = {}: {definition}", w.lemma, w.gloss)
        });
    let contradicted = common()
        .filter(|(i, _)| shown[*i].0 >= ENOUGH && shown[*i].1 == 0)
        .map(|(_, w)| format!("{} = {}", w.lemma, w.gloss));
    let without_article = (words.iter())
        .filter(|w| w.pos == "noun" && w.article.is_none())
        .filter(|w| !crate::lexicon::without_article(&w.lemma))
        .map(|w| w.lemma.clone());
    vec![
        ("meanings that read oddly".into(), meanings.collect()),
        (
            "meanings that stand in for a first one too long to show".into(),
            second.collect(),
        ),
        ("nouns without an article".into(), without_article.collect()),
        (
            format!("meanings that no example shows, of the {COMMON} commonest words"),
            contradicted.collect(),
        ),
        (
            format!("Spanish definitions that nobody has read, of the {READ} commonest words"),
            unread.collect(),
        ),
        (
            format!("Spanish definitions that read oddly, of the {COMMON} commonest words"),
            odd.collect(),
        ),
        (
            format!("Spanish definitions that may be of another meaning, of the {COMMON} commonest words"),
            doubtful.collect(),
        ),
    ]
}

/// The rows of the curation `files` (each with the words it is about) for
/// words that are not in the list: either the word is misspelt there, or it
/// is missing here, or the row can go.
pub fn idle_rows<'a>(
    words: &[Lemma],
    files: Vec<(&'a str, Vec<&'a str>)>,
) -> Vec<(&'a str, Vec<&'a str>)> {
    let listed: HashSet<&str> = words.iter().map(|w| w.lemma.as_str()).collect();
    files
        .into_iter()
        .filter_map(|(file, mut rows)| {
            rows.retain(|w| !listed.contains(w));
            rows.sort_unstable();
            (!rows.is_empty()).then_some((file, rows))
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    const PROMISES: &str = include_str!("../curation/promises.tsv");

    fn listed(lemma: &str, rank: i64, gloss: &str, article: Option<&str>) -> Listed {
        Listed {
            lemma: lemma.into(),
            id: rank,
            rank,
            gloss: gloss.into(),
            article: article.map(String::from),
            ..Default::default()
        }
    }

    #[test]
    fn a_build_that_breaks_a_promise_stops_and_says_which() {
        const TEXT: &str = "sed\tmeans\tthirst\nsed\tarticle\tla\nsed\twithin\t2000\n\
                            era\tbeyond\t5000\nnuestras\tgone\t-\n";
        let sed = |gloss, article| listed("sed", 1500, gloss, Some(article));
        let era = |rank| listed("era", rank, "era, age", Some("la"));
        let fine = [sed("thirst", "la"), era(12_100)];
        assert_eq!(keeps_promises(TEXT, &fine), Ok(()));
        for (bad, said) in [
            (vec![sed("sets of silk", "la"), era(12_100)], "sets of silk"),
            (vec![sed("thirst", "el"), era(12_100)], "el … thirst"),
            (
                vec![era(12_100)],
                "sed: Within(2000), but it is not in the list",
            ),
            (vec![sed("thirst", "la"), era(40)], "number 40"),
            (
                vec![
                    sed("thirst", "la"),
                    era(12_100),
                    listed("nuestras", 90, "our", None),
                ],
                "nuestras: Gone",
            ),
        ] {
            let error = keeps_promises(TEXT, &bad).unwrap_err();
            assert!(error.contains(said), "{error}");
        }
    }

    #[test]
    fn a_promise_nobody_can_read_stops_the_build() {
        for bad in [
            "sed\tthirst",
            "sed\tarticle\tder",
            "sed\twithin\tfew",
            "sed\tgone\tyes",
        ] {
            assert!(promises(bad).is_err(), "{bad}");
        }
        let kept = promises(PROMISES).unwrap();
        assert!(kept.len() > 50, "only {}", kept.len());
    }

    #[test]
    fn a_build_from_half_a_source_stops() {
        assert!(not_shrunk("sentences", 1000, 899).is_err());
        assert!(not_shrunk("sentences", 1000, 901).is_ok());
    }

    fn lemma(word: &str, pos: &str, gloss: &str, definition: &str) -> Lemma {
        Lemma {
            lemma: word.into(),
            pos: pos.into(),
            gloss: gloss.into(),
            passed_over: None,
            gloss_es: Some(definition.into()).filter(|d: &String| !d.is_empty()),
            gender: None,
            article: (pos == "noun").then_some("el"),
            ipa: None,
            synonyms: Vec::new(),
            region: None,
            register: None,
            forms: Vec::new(),
            conjugations: Vec::new(),
            voseo: Vec::new(),
        }
    }

    #[test]
    fn what_looks_wrong_is_listed() {
        let mut bill = lemma("facturar", "verb", "to check in", "Hacer la factura");
        bill.forms = vec![("factura".into(), "presente|él/ella/usted".into())];
        let mut hake = lemma("merluza", "noun", "drunkenness", "");
        hake.passed_over = Some("any of the fish in the genus…".into());
        let words = [
            lemma("casa", "noun", "house", "Edificio donde se vive"),
            lemma("vídeo", "noun", "see video", ""),
            lemma("andar", "verb", "walk", ""),
            bill,
            lemma("raya", "noun", "line", "Pez plano con una cola larga"),
            lemma("banco", "noun", "pew", ""),
            hake,
        ];
        let sure = |word: &str, sure: Sure| {
            let text = String::new();
            (word.to_string(), Definition { text, sure })
        };
        let definitions = HashMap::from([
            sure("casa", Sure::Reviewed),
            sure("facturar", Sure::Reviewed),
            sure("raya", Sure::Doubtful),
        ]);
        let shown = [(9, 5), (0, 0), (4, 0), (5, 1), (5, 1), (5, 0), (1, 1)];
        let rows: Vec<String> = to_look_at(&words, &definitions, &shown)
            .into_iter()
            .flat_map(|(_, rows)| rows)
            .collect();
        assert_eq!(
            rows,
            [
                "vídeo: see video (points to another word)",
                "andar: walk (a verb without its to)",
                "merluza: drunkenness (first: any of the fish in the genus…)",
                "banco = pew",
                "raya",
                "facturar: Hacer la factura (has the word in it)",
                "raya = line: Pez plano con una cola larga",
            ]
        );
    }

    #[test]
    fn a_row_for_a_word_that_is_not_there_is_named() {
        let words = [lemma("casa", "noun", "house", "")];
        let files = vec![
            ("glosses.tsv", vec!["casa"]),
            ("definiciones.tsv", vec!["lindar", "casa", "grapadora"]),
        ];
        assert_eq!(
            idle_rows(&words, files),
            [("definiciones.tsv", vec!["grapadora", "lindar"])]
        );
    }
}
