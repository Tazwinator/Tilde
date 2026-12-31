//! What an example may say: `curation/unfit.tsv` lists the words, Spanish and
//! English, that keep a pair of sentences out of the database, and those that
//! make it one for the 18+ sessions.
//!
//! The sources are written by anybody, and nobody screens them for a course.
//! So a pair is judged by its words before anything is picked from it, for a
//! word or for a set phrase. What the words don't tell is listed whole, here
//! or in `curation/bad_sentences.txt`.

use crate::sentences::{english_tokens, sentence_key, tokens};
use std::collections::{HashMap, HashSet};
use std::sync::OnceLock;
use tilde_core::srt::strip_accents;

/// A word, or several in a row; one that ends in `*` stands for every word
/// that begins so.
#[derive(Debug, PartialEq)]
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

/// The terms of one kind.
#[derive(Default)]
struct Terms {
    list: Vec<Term>,
    /// How their first words begin. Nearly every text has none of these, and
    /// every meaning in the dictionary is asked about.
    starts: HashSet<String>,
}

fn start(word: &str) -> String {
    word.chars().take(3).collect()
}

impl Terms {
    fn push(&mut self, term: Term) {
        self.starts.insert(start(&term.words[0]));
        self.list.push(term);
    }

    fn find(&self, said: &[String]) -> Option<&Term> {
        let may = said.iter().any(|word| self.starts.contains(&start(word)));
        may.then(|| self.list.iter().find(|t| t.is_in(said)))?
    }
}

/// What a pair, or a set phrase and its gloss, is fit for.
#[derive(Debug, PartialEq)]
pub enum Verdict<'a> {
    /// Any session.
    Plain,
    /// The 18+ sessions.
    Adult,
    /// None, because of this term.
    Out(&'a str),
}

#[derive(Default)]
pub struct Unfit {
    spanish_out: Terms,
    english_out: Terms,
    spanish_adult: Terms,
    english_adult: Terms,
    /// Swearing. In the English it is a fair translation of Spanish that is
    /// rude, and wrong for any other: "Cállate la boca" isn't "Shut the fuck
    /// up".
    english_swearing: Terms,
    /// English that is rude, but not enough for the 18+ sessions ("ass"), and
    /// the Spanish that it is a fair translation of ("culo").
    english_mild: Terms,
    spanish_mild: Terms,
    /// Spanish sentences and phrases that were read, whole, and whether they
    /// are for the 18+ sessions: whatever words they have.
    read: HashMap<String, bool>,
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
                "es out" => &mut unfit.spanish_out,
                "en out" => &mut unfit.english_out,
                "es 18+" => &mut unfit.spanish_adult,
                "en 18+" => &mut unfit.english_adult,
                "en swearing" => &mut unfit.english_swearing,
                "en mild" => &mut unfit.english_mild,
                "es mild" => &mut unfit.spanish_mild,
                "keep" | "keep 18+" => {
                    let adult = kind == "keep 18+";
                    if unfit.read.insert(sentence_key(term), adult).is_some() {
                        return Err(at("listed twice"));
                    }
                    continue;
                }
                _ => return Err(at("unknown kind")),
            };
            list.push(Term::parse(term).map_err(|e| at(&e))?);
        }
        Ok(unfit)
    }

    /// What this pair is fit for. `rude`: the Spanish has a word that is only
    /// taught in the 18+ sessions (see `Lemma::register`).
    pub fn judge(&self, es: &str, en: &str, rude: bool) -> Verdict<'_> {
        match self.read.get(&sentence_key(es)) {
            Some(false) if !rude => return Verdict::Plain,
            Some(_) => return Verdict::Adult,
            None => {}
        }
        let es: Vec<String> = tokens(es).iter().map(|t| strip_accents(t)).collect();
        let en = english_tokens(en);
        if let Some(term) = self
            .spanish_out
            .find(&es)
            .or_else(|| self.english_out.find(&en))
        {
            return Verdict::Out(&term.text);
        }
        let rude = rude || self.spanish_adult.find(&es).is_some();
        let swears = self.english_swearing.find(&en);
        if let Some(term) = swears.or_else(|| self.english_mild.find(&en)) {
            if !rude && self.spanish_mild.find(&es).is_none() {
                return Verdict::Out(&term.text);
            }
        }
        match rude || swears.is_some() || self.english_adult.find(&en).is_some() {
            true => Verdict::Adult,
            false => Verdict::Plain,
        }
    }

    /// Whether this phrase was read, and is plain whatever its meaning says.
    pub fn is_plain(&self, phrase: &str) -> bool {
        self.read.get(&sentence_key(phrase)) == Some(&false)
    }

    /// The sentences and phrases to keep that are not among `present`: stale
    /// curation.
    pub fn not_found<'a>(&self, present: impl Iterator<Item = &'a str>) -> Vec<&str> {
        let present: HashSet<String> = present.map(sentence_key).collect();
        let mut missing: Vec<&str> = self
            .read
            .keys()
            .filter(|k| !present.contains(*k))
            .map(String::as_str)
            .collect();
        missing.sort_unstable();
        missing
    }
}

/// `curation/unfit.tsv`, the one a build uses.
pub fn listed() -> &'static Unfit {
    static LISTED: OnceLock<Unfit> = OnceLock::new();
    LISTED.get_or_init(|| {
        Unfit::parse(include_str!("../curation/unfit.tsv"))
            .unwrap_or_else(|e| panic!("curation/unfit.tsv: {e}"))
    })
}

/// Whether the English of a meaning is not for the normal sessions, whichever
/// way it is put: "penis" as one of "pepino", which Wiktionary labels only as
/// colloquial. "To complain, to whine, to bitch" has plain ways, and so has
/// "rooster, cock".
pub fn is_rude(gloss: &str) -> bool {
    let unfit = listed();
    let mut ways = (gloss.split([',', ';']).map(english_tokens)).filter(|way| !way.is_empty());
    let rude = |way: Vec<String>| {
        [
            &unfit.english_out,
            &unfit.english_adult,
            &unfit.english_swearing,
        ]
        .into_iter()
        .any(|terms| terms.find(&way).is_some())
    };
    ways.next().is_some_and(&rude) && ways.all(rude)
}

#[cfg(test)]
mod tests {
    use super::*;
    use Verdict::{Adult, Out, Plain};

    const LIST: &str = "# comment\n\nen out\tkilled himself\nes out\tviol*\nen 18+\tsex\n\
        es 18+\tpezon*\nen swearing\tfuck*\nen mild\tass\nes mild\tcul*\n\
        keep\tEl sexo débil.\nkeep\tdel mismo sexo\nkeep 18+\tSe mató de risa.\n";

    #[test]
    fn a_word_in_either_language_decides_what_a_pair_is_fit_for() {
        let unfit = Unfit::parse(LIST).unwrap();
        let judge = |es, en| unfit.judge(es, en, false);
        assert_eq!(judge("Son seis.", "There are six."), Plain);
        assert_eq!(judge("Le vi los pezones.", "I saw."), Adult);
        assert_eq!(judge("Un pezón.", "One."), Adult);
        assert_eq!(judge("Es SEXO.", "It's Sex!"), Adult);
        assert_eq!(judge("Eso.", "The sex's fine."), Adult);
        // what is for no session stays that beside a word for the 18+ ones
        assert_eq!(judge("La violó.", "It wasn't sex."), Out("viol*"));
        // the words of a term come in a row, and whole unless it ends in *
        let himself = "He killed himself.";
        assert_eq!(judge("Se mató.", himself), Out("killed himself"));
        assert_eq!(judge("Lo mató.", "He killed it himself."), Plain);
        assert_eq!(judge("Vive en Sussex.", "He lives in Sussex."), Plain);
        assert_eq!(judge("Son seis.", "They are sextuplets."), Plain);
    }

    #[test]
    fn english_swears_only_where_the_spanish_does() {
        let unfit = Unfit::parse(LIST).unwrap();
        let swears = "Shut the fuck up!";
        assert_eq!(unfit.judge("¡Cállate!", swears, false), Out("fuck*"));
        assert_eq!(unfit.judge("¡Cállate, joder!", swears, true), Adult);
        // a rude word makes the pair one for the 18+ sessions by itself
        assert_eq!(unfit.judge("¡Cállate, joder!", "Shut up!", true), Adult);
        // Spanish that is only cheeky excuses both kinds of English, and one
        // of them leaves the pair a plain one
        let ass = "What an ass!";
        assert_eq!(unfit.judge("¡Qué burro!", ass, false), Out("ass"));
        assert_eq!(unfit.judge("¡Qué culo!", ass, false), Plain);
        assert_eq!(unfit.judge("¡Qué culo!", swears, false), Adult);
        // but nothing excuses what is for no session
        let himself = "He fucking killed himself.";
        assert_eq!(
            unfit.judge("Se mató, joder.", himself, true),
            Out("killed himself")
        );
    }

    #[test]
    fn what_was_read_is_what_its_reader_said() {
        let unfit = Unfit::parse(LIST).unwrap();
        let judge = |es, en| unfit.judge(es, en, false);
        assert_eq!(judge(" el sexo débil. ", "The weaker sex."), Plain);
        assert_eq!(judge("del mismo sexo", "same-sex"), Plain);
        assert_eq!(judge("Se mató de risa.", "He killed himself."), Adult);
        // a normal session has no example of a rude word, whoever read it
        assert_eq!(unfit.judge("El sexo débil.", "", true), Adult);
        // the whole of it, not anything that has it
        assert_eq!(
            judge("Son del mismo sexo.", "They are of the same sex."),
            Adult
        );
        assert!(unfit.is_plain("del mismo sexo"));
        assert!(!unfit.is_plain("Se mató de risa.") && !unfit.is_plain("del sexo"));
        assert_eq!(
            unfit.not_found(["El sexo débil.", "Se mató de risa.", "Otra."].into_iter()),
            ["del mismo sexo"]
        );
    }

    #[test]
    fn a_meaning_is_rude_when_it_has_no_plain_way_to_say_it() {
        for rude in ["penis", "whore, slut", "shit; to fuck", "to have sex"] {
            assert!(is_rude(rude), "{rude}");
        }
        for plain in [
            "",
            "rooster, cock",
            "to complain, to whine, to bitch",
            "dog",
        ] {
            assert!(!is_rude(plain), "{plain}");
        }
    }

    #[test]
    fn a_list_with_a_mistake_in_it_is_refused() {
        for bad in [
            "sex",
            "en sex",
            "en\tsex",
            "en 18\tsex",
            "en out\t",
            "en out\tSex",
            "en out\tsex ",
            "en out\t*",
            "en out\tse*",
            "en out\tse*x",
            "en out\tsex\tnote",
            "es out\tpezón",
            "en out\tsex\nen out\tsex",
            // read twice, and not the same way
            "keep\tUno.\nkeep 18+\tuno.",
        ] {
            assert!(Unfit::parse(bad).is_err(), "accepted {bad:?}");
        }
    }
}
