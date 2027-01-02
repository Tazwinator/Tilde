//! Spanish lexicon from Wiktionary (kaikki.org JSONL): which written forms
//! belong to which lemma, how common each lemma is, and what to store for it.
//!
//! Two passes over the dump: `Index::build` keeps a compact summary of every
//! written word (enough to lemmatize and rank the frequency list), then
//! `details` re-reads it for just the selected lemmas to collect glosses,
//! inflections and conjugation tables.

use crate::evidence::Evidence;
use serde::Deserialize;
use std::collections::{BTreeSet, HashMap, HashSet};
use std::io::BufRead;
use std::sync::OnceLock;

pub const PERSONS: [&str; 6] = [
    "yo",
    "tú",
    "él/ella/usted",
    "nosotros",
    "vosotros",
    "ellos/ellas/ustedes",
];

/// Very common irregular verbs. A written form that can belong to one of these
/// ("era", "haya", "fue") is credited to the verb, not to a rarer homograph.
const CORE_VERBS: [&str; 12] = [
    "ser", "estar", "haber", "ir", "tener", "hacer", "poder", "decir", "ver", "dar", "saber",
    "querer",
];

/// Subtitle noise that Wiktionary happens to list as Spanish interjections.
const FILLERS: [&str; 21] = [
    "oh", "eh", "ah", "uh", "ay", "hey", "ok", "okay", "wow", "bah", "uf", "mmm", "mm", "hmm",
    "ja", "jaja", "jajaja", "huh", "ey", "yeah", "yes",
];

/// A hand-kept word list from `curation/`: its words, and lines of `#` comment.
/// Read once, because pass 1 asks about every entry of the dump.
struct List {
    text: &'static str,
    words: OnceLock<HashSet<&'static str>>,
}

impl List {
    const fn new(text: &'static str) -> List {
        List {
            text,
            words: OnceLock::new(),
        }
    }

    fn words(&self) -> &HashSet<&'static str> {
        self.words.get_or_init(|| {
            self.text
                .lines()
                .filter(|l| !l.starts_with('#'))
                .flat_map(str::split_whitespace)
                .collect()
        })
    }
}

static LEMMAS: List = List::new(include_str!("../curation/lemmas.txt"));
static INFLECTIONS: List = List::new(include_str!("../curation/inflections.txt"));
static EXCLUDE: List = List::new(include_str!("../curation/exclude.txt"));
static UNCOUNTED: List = List::new(include_str!("../curation/uncounted.txt"));
static NOT_REGIONAL: List = List::new(include_str!("../curation/not_regional.txt"));
static REGIONAL: List = List::new(include_str!("../curation/regional.txt"));
static WANTED: List = List::new(include_str!("../curation/wanted.txt"));

/// `curation/spellings.tsv`: a spelling Wiktionary files its entry under →
/// the spelling people use, which is the one to teach.
fn spellings() -> &'static HashMap<&'static str, &'static str> {
    static SPELLINGS: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    SPELLINGS.get_or_init(|| {
        include_str!("../curation/spellings.tsv")
            .lines()
            .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
            .map(|l| {
                let (common, entry) = l
                    .split_once('\t')
                    .unwrap_or_else(|| panic!("spellings.tsv: expected two words: {l:?}"));
                (entry.trim(), common.trim())
            })
            .collect()
    })
}

/// `curation/merged.tsv`: a word that was in the list and is part of another
/// one now → that other one.
fn merged() -> &'static HashMap<&'static str, &'static str> {
    static MERGED: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    MERGED.get_or_init(|| {
        let mut merged = HashMap::new();
        for (old, new) in
            crate::curation::pairs(include_str!("../curation/merged.tsv"), "merged.tsv")
        {
            assert!(
                merged.insert(old, new).is_none(),
                "merged.tsv lists {old} twice"
            );
        }
        merged
    })
}

/// The word that `word` became a part of, if it did.
pub fn merged_into(word: &str) -> Option<&'static str> {
    merged().get(word).copied()
}

/// `curation/homographs.tsv`: nouns that are written like a form of a commoner
/// verb ("vela", "llama") → how many in a hundred of the times that the form
/// is written it is the noun. The rest counts for the verb.
fn homographs() -> &'static HashMap<&'static str, f64> {
    static HOMOGRAPHS: OnceLock<HashMap<&'static str, f64>> = OnceLock::new();
    HOMOGRAPHS.get_or_init(|| {
        crate::curation::pairs(include_str!("../curation/homographs.tsv"), "homographs.tsv")
            .map(|(word, percent)| {
                let percent: f64 = percent
                    .parse()
                    .ok()
                    .filter(|n| (1.0..=100.0).contains(n))
                    .unwrap_or_else(|| panic!("homographs.tsv: 1 to 100 expected for {word}"));
                (word, percent / 100.0)
            })
            .collect()
    })
}

/// Whether a word is written like a form of a commoner one, and is mostly
/// that: "era" is ser a hundred times for every time it is an age, and every
/// "naranjas" counts as oranges, never as the "no way!" it can be too.
pub fn mostly_another(word: &str) -> bool {
    homographs().get(word).is_some_and(|share| *share < 0.5)
        || (uncounted(word) && prefer_inflection(word))
}

/// The headword an entry is taught under: "vídeo" for "video".
fn headword(word: &str) -> &str {
    spellings().get(word).copied().unwrap_or(word)
}

/// Words with a hand-written gloss: words of their own, whatever Wiktionary
/// makes of them ("sus" is only "plural of su" there).
fn has_curated_gloss(word: &str) -> bool {
    curated_glosses().contains(word)
}

fn curated_glosses() -> &'static HashSet<&'static str> {
    static GLOSSED: OnceLock<HashSet<&'static str>> = OnceLock::new();
    GLOSSED.get_or_init(|| {
        crate::curation::rows(include_str!("../curation/glosses.tsv"))
            .filter_map(|l| Some(l.split_once('\t')?.0.trim()))
            .collect()
    })
}

/// Words kept as their own entry although Wiktionary defines them as a form.
fn keep_as_word(word: &str) -> bool {
    LEMMAS.words().contains(word)
}

/// Forms credited to what they inflect rather than to their own rare sense.
fn prefer_inflection(form: &str) -> bool {
    INFLECTIONS.words().contains(form)
}

/// Written forms that aren't Spanish words (names, English, misspellings,
/// letters): they count for nothing, are never a lemma and are no form of one.
pub fn excluded(form: &str) -> bool {
    EXCLUDE.words().contains(form)
}

/// Words nearly every count of which is really another word's ("mas" is a
/// hasty "más"): neither they nor their forms count for them, so they come
/// after all the others.
fn uncounted(form: &str) -> bool {
    UNCOUNTED.words().contains(form)
}

/// `curation/registers.tsv`: how rude a word is, where Wiktionary doesn't
/// tell. A word in it that is `None` is a plain one.
pub fn curated_registers() -> &'static HashMap<&'static str, Option<&'static str>> {
    static REGISTERS: OnceLock<HashMap<&'static str, Option<&'static str>>> = OnceLock::new();
    REGISTERS.get_or_init(|| {
        let mut registers = HashMap::new();
        for line in include_str!("../curation/registers.tsv").lines() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let row = line
                .split_once('\t')
                .and_then(|(word, register)| match register {
                    "vulgar" | "slur" => Some((word, Some(register))),
                    "plain" => Some((word, None)),
                    _ => None,
                });
            let (word, register) = row.unwrap_or_else(|| {
                panic!("registers.tsv: expected a word and vulgar, slur or plain: {line:?}")
            });
            assert!(
                registers.insert(word, register).is_none(),
                "registers.tsv lists {word} twice"
            );
        }
        registers
    })
}

/// Words standard in Spain whose senses Wiktionary labels Latin-American.
fn not_regional(word: &str) -> bool {
    NOT_REGIONAL.words().contains(word)
}

/// Words that nobody in Spain says, though Wiktionary doesn't say so.
pub fn regional(word: &str) -> bool {
    REGIONAL.words().contains(word)
}

/// Everyday words that are in the list however seldom the films have them.
pub fn wanted(word: &str) -> bool {
    WANTED.words().contains(word)
}

/// The words of `wanted` that got no place, for want of a meaning or because
/// neither frequency list has them: such a build stops.
pub fn none_missing(words: &[Lemma]) -> Result<(), String> {
    let listed: HashSet<&str> = words.iter().map(|w| w.lemma.as_str()).collect();
    let mut missing: Vec<&str> = (WANTED.words().iter().copied())
        .filter(|w| !listed.contains(w))
        .collect();
    missing.sort_unstable();
    match missing.is_empty() {
        true => Ok(()),
        false => Err(format!(
            "words of curation/wanted.txt that got no place (a row in glosses.tsv gives one a \
             meaning): {}",
            missing.join(" ")
        )),
    }
}

/// The words that each file of `curation/` says something about, to report
/// the rows that no word in the list heeds.
pub fn curated_words() -> Vec<(&'static str, Vec<&'static str>)> {
    vec![
        ("glosses.tsv", curated_glosses().iter().copied().collect()),
        ("genders.tsv", curated_genders().keys().copied().collect()),
        (
            "registers.tsv",
            curated_registers().keys().copied().collect(),
        ),
        ("homographs.tsv", homographs().keys().copied().collect()),
        ("lemmas.txt", LEMMAS.words().iter().copied().collect()),
        ("uncounted.txt", UNCOUNTED.words().iter().copied().collect()),
        ("regional.txt", REGIONAL.words().iter().copied().collect()),
        (
            "not_regional.txt",
            NOT_REGIONAL.words().iter().copied().collect(),
        ),
    ]
}

const ABBREVIATIONS: [(&str, &str); 9] = [
    ("sr.", "señor"),
    ("sra.", "señora"),
    ("srta.", "señorita"),
    ("dr.", "doctor"),
    ("dra.", "doctora"),
    ("ud.", "usted"),
    ("uds.", "ustedes"),
    ("vd.", "usted"),
    ("vds.", "ustedes"),
];

/// Wiktionary region labels outside Spain. A sense that also names Spain is
/// Peninsular, whatever else it names (see `sense`).
const REGION_TAGS: [&str; 33] = [
    "Latin-America",
    "Mexico",
    "Argentina",
    "Rioplatense",
    "Colombia",
    "Chile",
    "Peru",
    "Venezuela",
    "Cuba",
    "Caribbean",
    "Central-America",
    "Puerto-Rico",
    "Bolivia",
    "Paraguay",
    "Uruguay",
    "Ecuador",
    "Costa-Rica",
    "Dominican-Republic",
    "Guatemala",
    "Honduras",
    "Nicaragua",
    "Panama",
    "El-Salvador",
    "Andes",
    "US",
    "Philippines",
    "South-America",
    "Equatorial-Guinea",
    "New-Mexico",
    "Louisiana",
    "Canary-Islands",
    "Andalusia",
    "Latin-American",
];

const MARGINAL_TAGS: [&str; 7] = [
    "obsolete",
    "archaic",
    "dated",
    "rare",
    "historical",
    "nonstandard",
    "uncommon",
];

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Class {
    /// Inflecting content words: nouns, verbs, adjectives, adverbs.
    Lex,
    /// Function words, kept as themselves (never folded into another lemma).
    Closed,
    Intj,
}

fn class_of(pos: &str) -> Option<Class> {
    match pos {
        "noun" | "verb" | "adj" | "adv" => Some(Class::Lex),
        "pron" | "det" | "article" | "prep" | "conj" | "contraction" | "num" | "particle" => {
            Some(Class::Closed)
        }
        "intj" => Some(Class::Intj),
        _ => None,
    }
}

// --- raw kaikki JSON ---------------------------------------------------------

#[derive(Deserialize)]
struct LiteEntry {
    #[serde(default)]
    word: String,
    #[serde(default)]
    pos: String,
    #[serde(default)]
    lang_code: String,
    #[serde(default)]
    senses: Vec<RawSense>,
    #[serde(default)]
    head_templates: Vec<RawTemplate>,
}

#[derive(Deserialize)]
struct FullEntry {
    #[serde(default)]
    word: String,
    #[serde(default)]
    pos: String,
    #[serde(default)]
    lang_code: String,
    #[serde(default)]
    senses: Vec<RawSense>,
    #[serde(default)]
    forms: Vec<RawForm>,
    #[serde(default)]
    head_templates: Vec<RawTemplate>,
    #[serde(default)]
    sounds: Vec<RawSound>,
}

#[derive(Deserialize)]
struct RawTemplate {
    #[serde(default)]
    name: String,
    #[serde(default)]
    args: HashMap<String, serde_json::Value>,
}

#[derive(Deserialize)]
struct RawSound {
    #[serde(default)]
    ipa: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    note: String,
}

#[derive(Deserialize)]
struct RawExample {
    #[serde(default)]
    text: String,
    #[serde(default)]
    english: String,
    #[serde(default)]
    translation: String,
    #[serde(default, rename = "type")]
    kind: String,
}

#[derive(Deserialize)]
struct RawSense {
    #[serde(default)]
    glosses: Vec<String>,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    form_of: Vec<RawLink>,
    #[serde(default)]
    alt_of: Vec<RawLink>,
    #[serde(default)]
    synonyms: Vec<RawSynonym>,
    #[serde(default)]
    examples: Vec<RawExample>,
}

#[derive(Deserialize)]
struct RawSynonym {
    #[serde(default)]
    word: String,
    #[serde(default)]
    tags: Vec<String>,
}

#[derive(Deserialize)]
struct RawLink {
    #[serde(default)]
    word: String,
}

#[derive(Deserialize)]
struct RawForm {
    #[serde(default)]
    form: String,
    #[serde(default)]
    tags: Vec<String>,
    #[serde(default)]
    source: Option<String>,
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
enum Kind {
    Lemma,
    /// Inflection of another word ("plural of casa").
    Form,
    /// Spelling or abbreviation variant ("apocopic form of tuyo").
    Alt,
}

struct Sense<'a> {
    kind: Kind,
    gloss: &'a str,
    regional: bool,
    spain: bool,
    /// What the verb means with "se" only: "enamorarse" is to fall in love,
    /// and "enamorar" is to make somebody do so.
    pronominal: bool,
    marginal: bool,
    /// Marginal for being out of use, not for where or how it is said.
    dated: bool,
    vulgar: bool,
    /// Slang or an insult: only the gloss when there's nothing plainer, so
    /// "perro" is "dog", not "dog; asshole". (Colloquial senses stay: in
    /// Spain "tío" is "guy" as much as "uncle".)
    informal: bool,
    letter: bool,
    /// "comparative degree of malo: worse": a word of its own for learners.
    comparative: bool,
    /// "apocopic form of bueno": folded into the full form.
    apocopic: bool,
    /// "alternative form of quizá", "superseded spelling of solo": the same
    /// word written another way, so its count and its sentences are that
    /// word's. Not an abbreviation, nor a spelling nobody uses any more
    /// ("dino", once "digno").
    spelling: bool,
    /// "clipping of bicicleta: bike": a word of its own, defined as a form.
    clipping: bool,
}

/// What the head of an entry says of a gender that isn't the usual one, as in
/// "m,f<l:nonstandard,uncommon>". The extraction puts those labels on every
/// sense of the word, as if "fin" itself were uncommon.
fn usual_gender_only(heads: &[RawTemplate]) -> HashSet<String> {
    let codes = heads
        .iter()
        .flat_map(|t| ["1", "g"].map(|arg| t.args.get(arg)))
        .flatten()
        .filter_map(|code| code.as_str());
    let labels = codes.flat_map(|code| code.split('<').skip(1));
    labels
        .filter_map(|label| label.split('>').next()?.split_once(':'))
        .flat_map(|(_, labels)| labels.split([',', ' ']))
        .map(|label| label.trim().to_lowercase())
        .collect()
}

fn sense<'a>(s: &'a RawSense, word: &str, of_a_gender: &HashSet<String>) -> Option<Sense<'a>> {
    let has = |t: &str| s.tags.iter().any(|x| x == t);
    if has("misspelling") {
        return None;
    }
    // subsenses list the whole path ["Figurative senses", "to come"]; the last is the sense itself
    let gloss = s.glosses.last().map(String::as_str).unwrap_or("");
    // half of a phrase ("quemarropa": "only used in a quemarropa") has no
    // meaning of its own
    if gloss.starts_with("only used in ") && s.form_of.is_empty() && !has_curated_gloss(word) {
        return None;
    }
    let clipping = has("clipping") && clean_derived(gloss).is_some();
    let kind = if !s.form_of.is_empty() || has("form-of") {
        Kind::Form
    } else if clipping {
        // "clipping of bicicleta: bike": what people say, and it has a meaning
        Kind::Lemma
    } else if !s.alt_of.is_empty() || has("alt-of") {
        Kind::Alt
    } else if gloss.is_empty() {
        return None;
    } else {
        Kind::Lemma
    };
    // "patata" is tagged Spain and Philippines: used in Spain, so not regional
    let regional = regional(word)
        || !has("Spain")
            && !not_regional(word)
            && s.tags.iter().any(|t| REGION_TAGS.contains(&t.as_str()));
    let vulgar = has("vulgar")
        || has("slur")
        || (has("offensive") && !has("mildly"))
        // most rude senses are only labelled as colloquial, or not at all
        || (!curated_registers().contains_key(word) && crate::unfit::is_rude(gloss));
    let dated = s
        .tags
        .iter()
        .any(|t| MARGINAL_TAGS.contains(&t.as_str()) && !of_a_gender.contains(t));
    let lower = gloss.to_lowercase();
    Some(Sense {
        kind,
        gloss,
        regional,
        spain: has("Spain") && !regional,
        // "to fall" is "intransitive, reflexive": caer as much as caerse
        pronominal: (has("reflexive") || has("pronominal"))
            && ![
                "transitive",
                "intransitive",
                "ambitransitive",
                "also",
                "sometimes",
            ]
            .iter()
            .any(|t| has(t)),
        marginal: regional || vulgar || dated,
        dated,
        vulgar,
        informal: ["slang", "derogatory", "pejorative", "offensive"]
            .iter()
            .any(|t| has(t)),
        letter: lower.contains("name of the")
            || lower.contains("script letter")
            || lower.contains("greek letter")
            || lower.contains("note of the scale")
            || lower.starts_with("name of the letter"),
        comparative: has("comparative") || has("superlative"),
        apocopic: has("apocopic"),
        spelling: kind == Kind::Alt
            && ![
                "abbreviation",
                "obsolete",
                "proscribed",
                "Internet",
                "letter",
            ]
            .iter()
            .any(|t| has(t)),
        clipping,
    })
}

// --- pass 1: index -----------------------------------------------------------

/// What pass 1 remembers about each written word.
#[derive(Default)]
struct WordInfo {
    /// Has a real (non-inflection) sense as a noun/verb/adjective/adverb.
    lex_lemma: bool,
    intj_lemma: bool,
    closed: bool,
    /// Has a teachable sense that isn't regional, archaic, rare or vulgar.
    mainstream: bool,
    lex_senses: u32,
    lex_regional: u32,
    spain: bool,
    teach_senses: u32,
    teach_vulgar: u32,
    /// Also a proper name ("fernando", "chile").
    name: bool,
    /// Lemmas this word is an inflection of.
    targets: Vec<String>,
    /// Words this is another spelling of. They count only when it means
    /// nothing by itself: "quizás" is "quizá", but "kiki" is a word.
    spelling_of: Vec<String>,
}

impl WordInfo {
    /// Has a sense of its own, rather than being a form or a spelling.
    fn means_something(&self) -> bool {
        self.lex_lemma || self.intj_lemma || self.closed
    }
}

pub struct Index {
    words: HashMap<String, WordInfo>,
}

impl Index {
    pub fn build(reader: impl BufRead) -> Index {
        let mut index = Index {
            words: HashMap::new(),
        };
        for line in reader.lines() {
            let line = line.expect("read wiktionary dump");
            if let Ok(e) = serde_json::from_str::<LiteEntry>(&line) {
                index.add(&e);
            }
        }
        index
    }

    fn add(&mut self, e: &LiteEntry) {
        if e.lang_code != "es" || e.word.is_empty() {
            return;
        }
        if e.pos == "name" {
            self.words.entry(e.word.to_lowercase()).or_default().name = true;
            return;
        }
        let Some(class) = class_of(&e.pos) else {
            return;
        };
        let word = headword(&e.word);
        if let Some(whole) = merged_into(word) {
            // no word of its own any more, whatever the dictionary makes of it
            let part = self.words.entry(word.to_string()).or_default();
            if part.targets.is_empty() {
                part.targets.push(whole.to_string());
            }
            return;
        }
        if word != e.word {
            // "video" is how some write "vídeo", and nothing else
            let other = self.words.entry(e.word.clone()).or_default();
            if other.targets.is_empty() {
                other.targets.push(word.to_string());
            }
        }
        let usual = usual_gender_only(&e.head_templates);
        let info = self.words.entry(word.to_string()).or_default();
        let keep = keep_as_word(word);
        // "todos" and "vuestra" are only forms, unlike "me" ("accusative of
        // yo: me") and "sus", which has a gloss of its own in the curation
        let only_forms = class == Class::Closed
            && !keep
            && !has_curated_gloss(word)
            && !e.senses.iter().any(|raw| {
                sense(raw, word, &usual)
                    .is_some_and(|s| s.kind == Kind::Lemma || clean_derived(s.gloss).is_some())
            });
        if class == Class::Closed && !only_forms {
            info.closed = true;
        }
        for raw in &e.senses {
            let Some(s) = sense(raw, word, &usual) else {
                continue;
            };
            if class == Class::Lex {
                info.lex_senses += 1;
                info.lex_regional += u32::from(s.regional);
            }
            info.spain |= s.spain;
            let kind = match s.kind {
                Kind::Form if s.comparative => Kind::Lemma,
                Kind::Form | Kind::Alt if keep => Kind::Lemma,
                k => k,
            };
            let links = match kind {
                Kind::Form => &raw.form_of,
                Kind::Alt if s.apocopic => &raw.alt_of,
                _ => &Vec::new(),
            };
            match kind {
                Kind::Lemma if !s.letter => {
                    info.teach_senses += 1;
                    info.teach_vulgar += u32::from(s.vulgar);
                    info.mainstream |= !s.marginal;
                    match class {
                        Class::Lex => info.lex_lemma = true,
                        Class::Intj => info.intj_lemma = true,
                        Class::Closed => {}
                    }
                }
                Kind::Form | Kind::Alt if class == Class::Lex || only_forms => {
                    for t in links {
                        // "decir combined with indirect object me and …"
                        let t = t.word.split(" combined with").next().unwrap_or("");
                        if !t.is_empty() && !info.targets.iter().any(|x| x == t) {
                            info.targets.push(t.to_string());
                        }
                    }
                    // the first link is the word, any other a remark:
                    // "guion", "deprecated in 2010 by the Royal Spanish Academy"
                    if let (true, Some(t)) = (s.spelling, raw.alt_of.first()) {
                        if is_word(&t.word) && t.word != word {
                            info.spelling_of.push(t.word.clone());
                        }
                    }
                }
                _ => {}
            }
        }
    }

    fn info(&self, w: &str) -> Option<&WordInfo> {
        self.words.get(w)
    }

    /// Has senses worth teaching, and isn't mostly a proper name that also
    /// happens to have an obscure common-noun sense ("fernando").
    fn teachable(&self, w: &str) -> bool {
        self.info(w).is_some_and(|i| {
            i.means_something() && (has_curated_gloss(w) || !i.name || i.mainstream || i.closed)
        })
    }

    fn mainstream(&self, w: &str) -> bool {
        self.info(w).is_some_and(|i| i.closed || i.mainstream)
    }

    /// Lemmas `w` inflects, following chains like tenidas → tenido → tener.
    fn targets(&self, w: &str) -> Vec<String> {
        let mut out = Vec::new();
        self.collect_targets(w, 0, &mut out);
        out.sort();
        out.dedup();
        out
    }

    fn collect_targets(&self, w: &str, depth: u8, out: &mut Vec<String>) {
        let Some(info) = self.info(w) else { return };
        let spelling = |i: &WordInfo| i.targets.is_empty() && !i.means_something();
        let targets = match spelling(info) {
            true => &info.spelling_of,
            false => &info.targets,
        };
        // "veces" is a form of vez, and of vezar, which is another way to
        // write the rare avezar. What has a word of its own needs no such way
        let straight = |t: &String| self.info(t).is_some_and(|i| !spelling(i));
        let any_straight = targets.iter().any(straight);
        for t in targets.iter().filter(|t| !any_straight || straight(t)) {
            // "otras" and "tus" are forms of a function word
            let lemma = self.info(t).is_some_and(|i| i.lex_lemma || i.closed);
            // A form listed in inflections.txt is no word of its own, so what
            // points at it belongs to what it inflects: "robada" → "robado"
            // → "robar". Otherwise "robado" would live on as a word through
            // its feminine and plurals.
            let through = !lemma || prefer_inflection(t);
            let found = out.len();
            if through && depth < 2 {
                self.collect_targets(t, depth + 1, out);
            }
            // a listed form that inflects nothing we know stays the word
            if lemma && (!through || out.len() == found) {
                out.push(t.clone());
            }
        }
    }

    /// Which lemma(s) a written form from the frequency list counts towards.
    fn candidates(&self, form: &str) -> Vec<String> {
        if let Some((_, lemma)) = ABBREVIATIONS.iter().find(|(a, _)| *a == form) {
            return vec![lemma.to_string()];
        }
        if !is_word(form) || FILLERS.contains(&form) || excluded(form) {
            return Vec::new();
        }
        if let Some(whole) = merged_into(form) {
            return vec![whole.to_string()];
        }
        // not to an excluded lemma either: "duele" is doler, never "dolar".
        // Nor do "patricia" and "vegas" count for the rare patricio and vega.
        let targets: Vec<String> = self
            .targets(form)
            .into_iter()
            .filter(|t| !excluded(t) && !uncounted(t))
            .collect();
        // "vacaciones" is no form of the Latin American "vacacionar" while it
        // can be one of a word everybody uses
        let targets = match targets.iter().any(|t| self.mainstream(t)) {
            true => targets.into_iter().filter(|t| self.mainstream(t)).collect(),
            false => targets,
        };
        let core: Vec<String> = targets
            .iter()
            .filter(|t| CORE_VERBS.contains(&t.as_str()))
            .cloned()
            .collect();
        if !core.is_empty() {
            core
        } else if regional(form) {
            // "heladera" is a fridge in Argentina, not a woman selling ices
            vec![form.to_string()]
        } else if self.teachable(form) && self.mainstream(form) && !prefer_inflection(form) {
            vec![form.to_string()]
        } else if !targets.is_empty() {
            targets
        } else if self.teachable(form) && !uncounted(form) {
            vec![form.to_string()]
        } else {
            Vec::new()
        }
    }

    /// Lemmas ranked by how often their forms occur. A form that could belong
    /// to several lemmas is split in proportion to each one's unambiguous count.
    pub fn rank(&self, freq: &[(String, u64)]) -> Vec<(String, f64)> {
        let resolved: Vec<(Vec<String>, f64)> = freq
            .iter()
            // one that is a form of a commoner word, listed in inflections.txt
            // too, still counts for that word
            .filter(|(form, _)| !uncounted(form) || prefer_inflection(form))
            .flat_map(|(form, count)| {
                let count = *count as f64;
                let Some(share) = homographs().get(form.as_str()) else {
                    return vec![(self.candidates(form), count)];
                };
                let others = self.targets(form).into_iter().filter(|t| t != form);
                let core: Vec<String> = (others.clone())
                    .filter(|t| CORE_VERBS.contains(&t.as_str()))
                    .collect();
                let others = match core.is_empty() {
                    true => others.collect(),
                    false => core,
                };
                vec![
                    (vec![form.clone()], count * share),
                    (others, count * (1.0 - share)),
                ]
            })
            .filter(|(c, _)| !c.is_empty())
            .collect();
        let mut sure: HashMap<&str, f64> = HashMap::new();
        for (cands, count) in &resolved {
            if let [only] = cands.as_slice() {
                *sure.entry(only).or_default() += count;
            }
        }
        let mut credit: HashMap<String, f64> =
            sure.iter().map(|(k, v)| (k.to_string(), *v)).collect();
        for (cands, count) in resolved.iter().filter(|(c, _)| c.len() > 1) {
            let weight = |w: &String| sure.get(w.as_str()).copied().unwrap_or(0.0) + 1.0;
            let total: f64 = cands.iter().map(weight).sum();
            for w in cands {
                *credit.entry(w.clone()).or_default() += count * weight(w) / total;
            }
        }
        let kept = UNCOUNTED.words().iter().chain(WANTED.words());
        for w in kept.filter(|w| self.info(w).is_some()) {
            credit.entry(w.to_string()).or_default();
        }
        let mut ranked: Vec<(String, f64)> = credit.into_iter().collect();
        ranked.sort_by(|a, b| b.1.total_cmp(&a.1).then_with(|| a.0.cmp(&b.0)));
        ranked
    }

    fn region(&self, w: &str) -> Option<&'static str> {
        if regional(w) {
            return Some("latam");
        }
        let i = self.info(w)?;
        (!i.closed && i.lex_senses > 0 && i.lex_regional == i.lex_senses && !i.spain)
            .then_some("latam")
    }

    fn register(&self, w: &str) -> Option<&'static str> {
        let i = self.info(w)?;
        (i.teach_senses > 0 && i.teach_vulgar == i.teach_senses).then_some("vulgar")
    }

    /// Every written form pass 1 saw as an inflection of one of `lemmas`.
    fn inflections_of(&self, lemmas: &HashSet<String>) -> HashMap<String, Vec<String>> {
        let mut out: HashMap<String, Vec<String>> = HashMap::new();
        for form in self.words.keys() {
            if !is_word(form) {
                continue;
            }
            for t in self.targets(form) {
                if lemmas.contains(&t) {
                    out.entry(t).or_default().push(form.clone());
                }
            }
        }
        out
    }
}

fn is_word(s: &str) -> bool {
    !s.is_empty()
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || "áéíóúüñ".contains(c))
}

// --- pass 2: details ---------------------------------------------------------

pub struct Conjugation {
    pub tense: &'static str,
    pub person: &'static str,
    pub form: String,
}

#[derive(Default)]
pub struct Lemma {
    pub lemma: String,
    pub pos: String,
    pub gloss: String,
    /// The start of Wiktionary's first meaning, when it is too long for a card
    /// and `gloss` has the ones after it instead: "merluza" was "drunkenness",
    /// after "any of the fish in the genus Merluccius…".
    pub passed_over: Option<String>,
    /// A Spanish definition, from the Spanish Wiktionary (see definiciones.rs).
    pub gloss_es: Option<String>,
    /// A noun's gender: "m", "f", or "mf" for one that takes either ("el
    /// estudiante", "la estudiante").
    pub gender: Option<&'static str>,
    /// The article a noun is learned with: its gender's, but "el" for "agua",
    /// and a plural one for "gafas".
    pub article: Option<&'static str>,
    /// How it is said in Spain, in the phonetic alphabet: "zapato" is
    /// "/θaˈpato/".
    pub ipa: Option<String>,
    /// Other words for the meaning in `gloss`, as Wiktionary lists them.
    pub synonyms: Vec<String>,
    /// "latam" when every sense is labelled as used outside Spain.
    pub region: Option<&'static str>,
    /// "vulgar" when what we'd teach is, and "slur" when it insults people for
    /// what they are: words for the 18+ sessions (see curation/registers.tsv).
    pub register: Option<&'static str>,
    /// (form, tag): tag is "" for the lemma or an untagged inflection,
    /// "plural"/"feminine plural"/…, "participio", or "tense|person" for verbs.
    /// Without the forms listed in curation/exclude.txt, and without the
    /// gendered forms of a noun, pronoun or article whose counterpart is a
    /// word of its own (see `drop_counterparts`).
    pub forms: Vec<(String, String)>,
    pub conjugations: Vec<Conjugation>,
    /// The forms that are only this verb's *vos* forms ("tenés", "tené"): in
    /// no other cell of its table. They are in `forms` too, so a search finds
    /// the verb, but a sentence written with one isn't Castilian (see
    /// `sentences::Linker::voseo`). A name spelled like one ("Tomás") is no
    /// form at all once it is listed in curation/exclude.txt.
    pub voseo: Vec<String>,
}

/// A hand-written gloss, and part of speech when Wiktionary's first entry
/// isn't the one the gloss describes.
#[derive(Debug, PartialEq)]
pub struct Override {
    pub gloss: String,
    pub pos: Option<String>,
}

/// Reads `curation/glosses.tsv`: `lemma<TAB>gloss` or `lemma<TAB>gloss<TAB>pos`
/// lines; `#` comments and blank lines are skipped. Anything else is an error
/// naming the line: a row read wrongly would teach the wrong meaning.
pub fn parse_overrides(text: &str) -> Result<HashMap<String, Override>, String> {
    let mut out = HashMap::new();
    for (n, line) in text.lines().enumerate() {
        if line.starts_with('#') || line.trim().is_empty() {
            continue;
        }
        let at = |what: &str| format!("line {}: {what}: {line:?}", n + 1);
        let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
        let (lemma, gloss, pos) = match fields[..] {
            [lemma, gloss] => (lemma, gloss, None),
            [lemma, gloss, pos] => (lemma, gloss, Some(pos)),
            _ => return Err(at("expected lemma<TAB>gloss or lemma<TAB>gloss<TAB>pos")),
        };
        if lemma.is_empty() || gloss.is_empty() {
            return Err(at("empty lemma or gloss"));
        }
        if pos.is_some_and(|p| class_of(p).is_none()) {
            return Err(at("unknown part of speech"));
        }
        if excluded(lemma) {
            return Err(at("lemma is in exclude.txt"));
        }
        let entry = Override {
            gloss: gloss.to_string(),
            pos: pos.map(str::to_string),
        };
        if out.insert(lemma.to_string(), entry).is_some() {
            return Err(at("lemma listed twice"));
        }
    }
    Ok(out)
}

/// A set phrase that is more than its words: "echar de menos", "de repente".
#[derive(Debug, Clone, PartialEq)]
pub struct Phrase {
    pub text: String,
    pub pos: String,
    pub gloss: String,
    /// Only for the 18+ sessions: rude in every sense it has.
    pub adult: bool,
    /// Its meaning is that of curation/phrases.tsv, so it has to be taught.
    pub by_hand: bool,
}

/// What the second pass finds.
pub struct Details {
    pub lemmas: HashMap<String, Lemma>,
    pub phrases: Vec<Phrase>,
    /// (word, Spanish, English): the sentences Wiktionary's editors wrote to
    /// show a word in use. Not the quotations, which are other people's text.
    pub examples: Vec<(String, String, String)>,
    /// Every sense that the dictionary has of the words in `overrides`, and of
    /// what they are forms of: what a meaning written by hand is held against.
    pub senses: HashMap<String, Vec<String>>,
}

/// Re-reads the dump and builds a `Lemma` for each of `wanted` that has a
/// gloss, and collects the phrases and example sentences.
pub fn details(
    reader: impl BufRead,
    wanted: &HashSet<String>,
    index: &Index,
    overrides: &HashMap<String, Override>,
    evidence: &Evidence,
) -> Details {
    let mut entries: HashMap<String, Vec<FullEntry>> = HashMap::new();
    let mut phrases: Vec<Phrase> = Vec::new();
    let mut examples: Vec<(String, String, String)> = Vec::new();
    let mut said = Said::default();
    for line in reader.lines() {
        let line = line.expect("read wiktionary dump");
        let Ok(e) = serde_json::from_str::<FullEntry>(&line) else {
            continue;
        };
        if e.lang_code != "es" {
            continue;
        }
        said.read(&e, overrides);
        if e.pos == "name" {
            continue;
        }
        collect_examples(&e, &mut examples);
        if e.word.contains(' ') {
            if let Some(found) = phrase(&e) {
                // a later entry of the same phrase is a rarer meaning
                if !phrases.iter().rev().take(4).any(|p| p.text == found.text) {
                    phrases.push(found);
                }
            }
            continue;
        }
        let head = headword(&e.word);
        if class_of(&e.pos).is_some() && wanted.contains(head) {
            entries.entry(head.to_string()).or_default().push(e);
        }
    }
    let mut inflections = index.inflections_of(wanted);
    let lemmas = entries
        .into_iter()
        .filter_map(|(word, mut es)| {
            // the entry spelled as we teach it comes first: its plural is
            // "hackers", not "jáqueres"
            es.sort_by_key(|e| e.word != word);
            let extra = inflections.remove(&word).unwrap_or_default();
            build_lemma(&word, &es, index, overrides, evidence, extra)
        })
        .map(|l| (l.lemma.clone(), l))
        .collect();
    Details {
        lemmas,
        phrases,
        examples,
        senses: said.of_all(overrides),
    }
}

/// What the dictionary says each word means, whatever it says it about: old
/// senses, slang and names too.
#[derive(Default)]
struct Said {
    senses: HashMap<String, Vec<String>>,
    /// A word written by hand → what it is a form of.
    bases: HashMap<String, Vec<String>>,
}

impl Said {
    fn read(&mut self, e: &FullEntry, by_hand: &HashMap<String, Override>) {
        let word = headword(&e.word);
        for raw in &e.senses {
            let links = raw.form_of.iter().chain(&raw.alt_of);
            let bases: Vec<&str> = links.map(|link| headword(&link.word)).collect();
            if by_hand.contains_key(word) {
                let known = self.bases.entry(word.to_string()).or_default();
                known.extend(bases.iter().map(|base| base.to_string()));
            }
            if bases.is_empty() || by_hand.contains_key(word) {
                let senses = self.senses.entry(word.to_string()).or_default();
                senses.push(raw.glosses.join(" "));
            }
        }
    }

    fn of_all(&self, by_hand: &HashMap<String, Override>) -> HashMap<String, Vec<String>> {
        let of = |word: &str| self.senses.get(word).into_iter().flatten().cloned();
        by_hand
            .keys()
            .map(|word| {
                // "cagarla" is cagar, and "suicidar" is taught as "suicidarse"
                let bare = word.strip_suffix("la").or(word.strip_suffix("se"));
                let other = format!("{word}se");
                let mut all: Vec<String> = of(word).chain(of(&other)).collect();
                all.extend(bare.into_iter().filter(|b| b.ends_with('r')).flat_map(of));
                for base in self.bases.get(word).into_iter().flatten() {
                    all.extend(of(base));
                }
                (word.clone(), all)
            })
            .collect()
    }
}

/// The usage examples of the senses a learner in Spain would meet.
fn collect_examples(e: &FullEntry, out: &mut Vec<(String, String, String)>) {
    let usual = usual_gender_only(&e.head_templates);
    for raw in &e.senses {
        if !sense(raw, &e.word, &usual).is_some_and(|s| !s.marginal && !s.informal) {
            continue;
        }
        for x in raw.examples.iter().filter(|x| x.kind == "example") {
            let en = if x.english.is_empty() {
                &x.translation
            } else {
                &x.english
            };
            let (es, en) = (x.text.trim(), en.trim());
            // most are bits of a sentence ("agua destilada"); a whole one
            // starts like one and ends like one
            let starts = |s: &str| {
                s.trim_start_matches(['¿', '¡'])
                    .starts_with(char::is_uppercase)
            };
            let ends = |s: &str| s.ends_with(['.', '!', '?', '…']);
            let plain = |s: &str| !s.contains(['\n', '/', '[', '(', '=', '→']);
            if [es, en].iter().all(|s| starts(s) && ends(s) && plain(s)) {
                out.push((e.word.clone(), es.to_string(), en.to_string()));
            }
        }
    }
}

/// A phrase worth showing with its words: current in Spain, clean, and with a
/// meaning that fits on a line.
fn phrase(e: &FullEntry) -> Option<Phrase> {
    const KINDS: [&str; 9] = [
        "noun", "verb", "adj", "adv", "phrase", "prep", "conj", "intj", "proverb",
    ];
    if !KINDS.contains(&e.pos.as_str()) || !e.word.split(' ').all(is_word) {
        return None;
    }
    let usual = usual_gender_only(&e.head_templates);
    let first_that = |fits: fn(&Sense) -> bool| {
        e.senses.iter().find_map(|raw| {
            sense(raw, &e.word, &usual)
                .filter(|s| s.kind == Kind::Lemma && fits(s) && !descriptive(s.gloss))
        })
    };
    let first = first_that(|s| !s.marginal && !s.informal)
        .or_else(|| first_that(|s| s.vulgar && !s.regional && !s.dated))?;
    let gloss = clean_gloss(first.gloss).filter(|g| !g.ends_with(CUT) && !descriptive(g))?;
    Some(Phrase {
        text: e.word.clone(),
        pos: e.pos.clone(),
        gloss,
        adult: first.vulgar,
        by_hand: false,
    })
}

/// Reads "m", "f-p" (always plural), "mfbysense" or "m,f<q:less common>".
fn gender_code(code: &str) -> Option<(&'static str, bool)> {
    let code = code.split([',', '<']).next().unwrap_or("").trim();
    let (code, plural) = match code.strip_suffix("-p") {
        Some(code) => (code, true),
        None => (code, false),
    };
    match code {
        "m" => Some(("m", plural)),
        "f" => Some(("f", plural)),
        "mf" | "mfbysense" | "mfequiv" => Some(("mf", plural)),
        _ => None,
    }
}

/// `curation/genders.tsv`: the gender to teach where Wiktionary's isn't it.
/// One in a third column is its article, where the rule for it is wrong, or
/// "-" for a noun that goes without one.
fn curated_gender(word: &str) -> Option<CuratedGender> {
    curated_genders().get(word).copied()
}

/// Whether a noun is taught without an article: "enero", "través".
pub fn without_article(word: &str) -> bool {
    curated_gender(word).is_some_and(|c| c.article == Some("-"))
}

fn curated_genders() -> &'static HashMap<&'static str, CuratedGender> {
    static GENDERS: OnceLock<HashMap<&'static str, CuratedGender>> = OnceLock::new();
    GENDERS.get_or_init(|| {
        let mut all = HashMap::new();
        for row in crate::curation::rows(include_str!("../curation/genders.tsv")) {
            let fields: Vec<&str> = row.split('\t').collect();
            let (code, article) = match fields[..] {
                [_, code] => (Some(code), None),
                [_, code, article @ ("el" | "la" | "-")] => (Some(code), Some(article)),
                _ => (None, None),
            };
            let gender = code.and_then(gender_code).unwrap_or_else(|| {
                panic!("genders.tsv: expected a noun, m, f or mf, and maybe el, la or -: {row:?}")
            });
            let twice = all.insert(fields[0], CuratedGender { gender, article });
            assert!(twice.is_none(), "genders.tsv lists {} twice", fields[0]);
        }
        all
    })
}

#[derive(Clone, Copy, Debug, PartialEq)]
struct CuratedGender {
    gender: (&'static str, bool),
    /// "-" when nobody says it with one: "enero".
    article: Option<&'static str>,
}

/// "vacaciones" is taught as the plural it is, though the entry with its
/// meaning is that of "vacación".
fn taught_as_plural(word: &str, entries: &[FullEntry]) -> bool {
    let mut own = entries
        .iter()
        .filter(|e| e.word == word && e.pos == "noun")
        .flat_map(|e| &e.senses)
        .peekable();
    own.peek().is_some()
        && own.all(|s| {
            let has = |t: &str| s.tags.iter().any(|x| x == t);
            has("form-of") && has("plural")
        })
}

/// (gender, article) of a noun, from the head of its entry: "m", "f",
/// "mfbysense" (el or la, by who is meant), "f-p" (always plural). Of several
/// ("f,m") the first is the usual one.
fn gender(e: &FullEntry) -> Option<(&'static str, bool)> {
    let head = e.head_templates.iter().find_map(|t| {
        let arg = match t.name.as_str() {
            "es-noun" => "1",
            "head" => "g",
            _ => return None,
        };
        gender_code(t.args.get(arg)?.as_str()?)
    });
    head.or_else(|| {
        let tags = &e.senses.first()?.tags;
        let has = |t: &str| tags.iter().any(|x| x == t);
        match (has("masculine"), has("feminine")) {
            (true, true) => Some(("mf", false)),
            (true, false) => Some(("m", false)),
            (false, true) => Some(("f", false)),
            _ => None,
        }
    })
}

fn article(gender: &str, plural: bool, ipa: Option<&str>) -> &'static str {
    // "el agua", "el hambre": la, before a stressed a, is said el
    let stressed_a = ipa.is_some_and(|i| i.starts_with("/ˈa"));
    match (gender, plural) {
        ("m", false) => "el",
        ("m", true) => "los",
        ("f", false) if stressed_a => "el",
        ("f", false) => "la",
        ("f", true) => "las",
        (_, false) => "el/la",
        (_, true) => "los/las",
    }
}

/// The pronunciation in Spain: Wiktionary gives it first, before the ones
/// that say "z" like "s", and labels the dialects.
fn ipa(e: &FullEntry) -> Option<String> {
    let plain = |s: &&RawSound| s.tags.is_empty() && s.note.is_empty();
    // "gracias" labels Spain's too, and "de" has one for after a pause
    let labelled = |s: &&RawSound| {
        let ours = |t: &String| ["Spain", "standard", "common"].contains(&t.as_str());
        s.tags.iter().all(ours)
            && ["", "Spain", "General", "after a pause"]
                .iter()
                .any(|n| s.note == *n || (!n.is_empty() && s.note.starts_with(n)))
    };
    let said = || e.sounds.iter().filter(|s| s.ipa.starts_with('/'));
    let sound = said().find(plain).or_else(|| said().find(labelled))?;
    // some go on: "/ˈɡɾaθjas/ [ˈɡɾa.θjas]"
    let end = sound.ipa[1..].find('/')? + 2;
    Some(sound.ipa[..end].to_string())
}

fn build_lemma(
    word: &str,
    entries: &[FullEntry],
    index: &Index,
    overrides: &HashMap<String, Override>,
    evidence: &Evidence,
    inflections: Vec<String>,
) -> Option<Lemma> {
    let curated = overrides.get(word);
    // a curated gloss was written for the dictionary's first entry, unless its
    // row says which
    let primary = primary(word, entries).map(|found| match curated {
        Some(_) => found,
        None => used(word, entries, found, evidence),
    });
    let gloss = match curated {
        Some(o) => o.gloss.clone(),
        None => {
            let (entry, glosses, _) = primary.as_ref()?;
            join_glosses(glosses, entry.pos == "verb")
        }
    };
    let passed_over = (primary.as_ref())
        .filter(|_| curated.is_none() && !gloss.ends_with(CUT))
        .and_then(|(_, glosses, _)| glosses.first())
        .filter(|first| first.ends_with(CUT))
        .cloned();
    let pos = curated
        .and_then(|o| o.pos.as_ref())
        .or(primary.as_ref().map(|(e, ..)| &e.pos))
        .or(entries.first().map(|e| &e.pos))
        .cloned()
        .unwrap_or_default();
    // a curated gloss is the curator's wording, whatever Wiktionary leads with
    let teaches_vulgar =
        curated.is_none() && primary.as_ref().is_some_and(|(_, _, vulgar)| *vulgar);
    let register = curated_registers()
        .get(word)
        .copied()
        .unwrap_or_else(|| (index.register(word).is_some() || teaches_vulgar).then_some("vulgar"));
    // "militar" the adjective has a verb homograph: its table would show under
    // the adjective, and the app only drills words whose pos is verb
    let verb = pos == "verb";
    // the entry the gloss is about: "capital" the city, not the money
    let described = primary
        .as_ref()
        .map(|(e, ..)| *e)
        .filter(|e| e.pos == pos)
        .or(entries.iter().find(|e| e.pos == pos));
    // of the entry it is taught by, unless that one is spelled another way:
    // "vacaciones" isn't said like "vacación", nor "vídeo" like "video"
    let own = || entries.iter().filter(|e| e.word == word);
    let said = (described.filter(|e| e.word == word).and_then(ipa))
        .or_else(|| own().find_map(ipa))
        .or_else(|| described.and_then(ipa))
        .or_else(|| entries.iter().find_map(ipa));
    let ipa = crate::say::pronunciation(word, said.as_deref());
    let curated_gender = curated_gender(word).filter(|_| pos == "noun");
    let noun = (pos == "noun")
        .then(|| (curated_gender.map(|c| c.gender)).or_else(|| described.and_then(gender)))
        .flatten()
        .map(|(gender, plural)| (gender, plural || taught_as_plural(word, entries)));
    let synonyms = described.map_or_else(Vec::new, |e| synonyms(e, word, &gloss));
    let mut forms: Vec<(String, String)> = vec![(word.to_string(), String::new())];
    let mut conjugations: Vec<Conjugation> = Vec::new();
    // one table per lemma: later verb entries are usually rare homographs
    let mut table_done = false;
    // spellings of the vos cells, and of every other cell, of all its tables
    let mut vos: HashSet<&str> = HashSet::new();
    let mut not_vos: HashSet<&str> = HashSet::new();
    // what the letter-name entries list: no forms of this word, even where
    // pass 1 took "míes" (the plural of the Greek mi) for a plural of "mi"
    let mut of_letter: HashSet<&str> = HashSet::new();
    // cells that the dictionary says the verb doesn't have: "yo" of llover
    let mut none: HashSet<(&str, &str)> = HashSet::new();
    // the table of the verb that the card is about comes first: "aterrar" is
    // to terrify, which has "aterro", and to bring down, which has "atierro"
    let about = |e: &&FullEntry| described.is_some_and(|d| std::ptr::eq(d, *e));
    let in_order = (entries.iter().filter(about)).chain(entries.iter().filter(|e| !about(e)));
    for e in in_order {
        // "es" is the plural of the letter e, not a form of "e" (and)
        if names_a_letter(e, word) {
            of_letter.extend(e.forms.iter().map(|f| f.form.as_str()));
            continue;
        }
        let is_verb = e.pos == "verb";
        for f in &e.forms {
            let from_table = f.source.as_deref() == Some("conjugation");
            if f.form == "-" && is_verb && from_table && !table_done {
                none.extend(conj_slot(&f.tags));
            }
            // "me quejo" is the cell of quejarse, and "quejo" its form
            let bare = match is_verb && from_table && word.ends_with("rse") {
                true => without_pronoun(&f.form),
                false => f.form.as_str(),
            };
            if bare.is_empty() || bare == "-" || bare.contains(' ') {
                continue;
            }
            if is_verb && from_table {
                let has = |t: &str| f.tags.iter().any(|x| x == t);
                if has("vos-form") {
                    vos.insert(bare);
                } else if !TABLE_NOTES.iter().any(|t| has(t)) {
                    not_vos.insert(bare);
                }
                if table_done || !verb {
                    continue;
                }
                if let Some((tense, person)) = conj_slot(&f.tags) {
                    let taken =
                        (conjugations.iter()).any(|c| c.tense == tense && c.person == person);
                    if !taken && !none.contains(&(tense, person)) {
                        let form = match curated_cell(word, tense, person) {
                            Cell::Curated(form) => form.to_string(),
                            Cell::None => continue,
                            Cell::Usual => f.form.clone(),
                        };
                        let bare = match form == f.form {
                            true => bare.to_string(),
                            false => form.clone(),
                        };
                        forms.push((bare, format!("{tense}|{person}")));
                        conjugations.push(Conjugation {
                            tense,
                            person,
                            form,
                        });
                    }
                } else if f.tags.iter().any(|t| t == "participle") {
                    forms.push((bare.to_string(), "participio".into()));
                }
            } else if !is_verb && !from_table {
                if let Some(tag) = inflection_tag(&f.tags) {
                    forms.push((f.form.clone(), tag));
                }
            }
        }
        table_done |= !conjugations.is_empty();
    }
    for f in inflections {
        if !of_letter.contains(f.as_str()) && !forms.iter().any(|(x, _)| *x == f) {
            forms.push((f, String::new()));
        }
    }
    // "china" is the country far more often than the feminine of chino: a
    // listed non-word must find no word, in a search or in a sentence. The
    // table above keeps its cell ("charles"), which is still conjugated.
    forms.retain(|(f, _)| !excluded(f));
    forms.sort();
    forms.dedup();
    // "sé" is the vos imperative of ser and its tú imperative: not voseo.
    // Nor is a spelling the word has for another reason.
    let voseo: Vec<String> = forms
        .iter()
        .filter(|(f, tag)| tag.is_empty() && f != word)
        .map(|(f, _)| f.as_str())
        .filter(|f| vos.contains(f) && !not_vos.contains(f))
        .filter(|f| forms.iter().filter(|(x, _)| x == f).count() == 1)
        .map(str::to_string)
        .collect();
    Some(Lemma {
        lemma: word.to_string(),
        pos,
        gloss,
        passed_over,
        gloss_es: None,
        gender: noun.map(|(gender, _)| gender),
        article: (curated_gender.and_then(|c| c.article))
            .or_else(|| noun.map(|(gender, plural)| article(gender, plural, ipa.as_deref())))
            .filter(|article| *article != "-"),
        ipa,
        synonyms,
        region: index.region(word),
        register,
        forms,
        conjugations,
        voseo,
    })
}

/// "me quejo" without its pronoun.
fn without_pronoun(cell: &str) -> &str {
    ["me ", "te ", "se ", "nos ", "os "]
        .iter()
        .find_map(|pronoun| cell.strip_prefix(pronoun))
        .unwrap_or(cell)
}

/// What `curation/conjugations.tsv` says of a cell of a verb's table.
#[derive(Debug, PartialEq)]
enum Cell {
    Usual,
    /// Nobody uses it: haber has no command.
    None,
    Curated(&'static str),
}

/// Reads `verb<TAB>tense<TAB>person<TAB>form`: "-" for a cell to leave out,
/// and "*" for every person of a tense.
fn curated_cell(verb: &str, tense: &str, person: &str) -> Cell {
    type Cells = HashMap<(&'static str, &'static str, &'static str), &'static str>;
    static CELLS: OnceLock<Cells> = OnceLock::new();
    let cells = CELLS.get_or_init(|| {
        let mut cells = HashMap::new();
        for line in crate::curation::rows(include_str!("../curation/conjugations.tsv")) {
            let [verb, tense, person, form] = line.split('\t').collect::<Vec<_>>()[..] else {
                panic!("conjugations.tsv: expected verb, tense, person and form: {line:?}");
            };
            assert!(
                ["*", ""].contains(&person) || PERSONS.contains(&person),
                "conjugations.tsv: no such person: {line:?}"
            );
            assert!(
                cells.insert((verb, tense, person), form).is_none(),
                "conjugations.tsv lists a cell twice: {line:?}"
            );
        }
        cells
    });
    let listed = [person, "*"].into_iter();
    match listed
        .filter_map(|who| cells.get(&(verb, tense, who)))
        .next()
    {
        None => Cell::Usual,
        Some(&"-") => Cell::None,
        Some(form) => Cell::Curated(form),
    }
}

/// Other words for what the card says `word` means: those listed under a sense
/// whose English is in the gloss. A synonym of another sense would mislead
/// ("coche" is "automóvil" as a car, "carruaje" as a carriage).
fn synonyms(e: &FullEntry, word: &str, gloss: &str) -> Vec<String> {
    let taught: Vec<&str> = gloss.split([';', ',']).map(str::trim).collect();
    let mut out: Vec<String> = Vec::new();
    let usual = usual_gender_only(&e.head_templates);
    for raw in &e.senses {
        let Some(s) = sense(raw, word, &usual).filter(|s| s.kind == Kind::Lemma && !s.marginal)
        else {
            continue;
        };
        let said = clean_gloss(s.gloss).unwrap_or_default();
        if !said.split(',').any(|part| taught.contains(&part.trim())) {
            continue;
        }
        for other in &raw.synonyms {
            let marginal = other.tags.iter().any(|t| {
                (REGION_TAGS.contains(&t.as_str()) || MARGINAL_TAGS.contains(&t.as_str()))
                    || ["vulgar", "slang", "derogatory"].contains(&t.as_str())
            });
            if !marginal && other.word != word && !out.contains(&other.word) {
                out.push(other.word.clone());
            }
        }
    }
    out
}

/// The words shown under one meaning of another: more would be a thesaurus.
const MAX_SYNONYMS: usize = 3;

/// A synonym to show with a word, and the part of the word's gloss it is a
/// synonym in: "pasar" is "ocurrir" in "to happen" only.
#[derive(Debug, Clone, PartialEq)]
pub struct Synonym {
    pub id: i64,
    pub meaning: String,
}

/// `curation/bad_synonyms.tsv`: pairs of words not to be shown as synonyms,
/// in either direction.
pub fn not_synonyms(text: &'static str) -> Result<HashSet<(&'static str, &'static str)>, String> {
    let mut pairs = HashSet::new();
    for (a, b) in crate::curation::pairs(text, "bad_synonyms.tsv") {
        if pairs.contains(&(b, a)) || !pairs.insert((a, b)) {
            return Err(format!("bad_synonyms.tsv lists {a} and {b} twice"));
        }
    }
    Ok(pairs)
}

/// The synonyms to show, by word id: those that are in the list themselves,
/// may be taught, and mean first of all on their own card one of the things
/// the word means on its. So "inflar" isn't offered for "pegar" (to hit),
/// though it can mean that: it is first "to inflate".
/// `ids[i]` is the id of `words[i]`; a word's come in the order of its gloss,
/// and the commonest first. `blocked` holds pairs not to show, both ways.
pub fn synonyms_of(
    words: &[Lemma],
    ids: &[i64],
    blocked: &HashSet<(&str, &str)>,
) -> Vec<(i64, Vec<Synonym>)> {
    let place: HashMap<&str, usize> = words
        .iter()
        .enumerate()
        .map(|(i, w)| (w.lemma.as_str(), i))
        .collect();
    // old words and slips of the pen ("car", once "porque") help nobody. A
    // word that is only hard to count ("timar", for its "timo") does
    let hardly_a_word = |w: &Lemma| uncounted(&w.lemma) && !prefer_inflection(&w.lemma);
    let taught = |w: &Lemma| w.region.is_none() && w.register.is_none() && !hardly_a_word(w);
    let is_blocked = |a: &str, b: &str| blocked.contains(&(a, b)) || blocked.contains(&(b, a));
    // (place in the gloss, place in the list) of each synonym
    let mut found: Vec<std::collections::BTreeSet<(usize, usize)>> =
        vec![Default::default(); words.len()];
    let mut offer = |i: usize, j: usize| {
        let main = words[j].gloss.split(';').next().unwrap_or("");
        let theirs = meanings(main);
        if let Some(m) = meanings(&words[i].gloss)
            .iter()
            .position(|m| theirs.contains(m))
        {
            found[i].insert((m, j));
        }
    };
    for (i, w) in words.iter().enumerate().filter(|(_, w)| taught(w)) {
        for &j in w.synonyms.iter().filter_map(|s| place.get(s.as_str())) {
            let other = &words[j];
            if taught(other) && other.pos == w.pos && !is_blocked(&w.lemma, &other.lemma) {
                offer(i, j);
                offer(j, i);
            }
        }
    }
    let mut out = Vec::new();
    for (i, others) in found.into_iter().enumerate() {
        let own = meanings(&words[i].gloss);
        let mut shown: Vec<Synonym> = Vec::new();
        for (m, j) in others {
            if shown.iter().filter(|s| s.meaning == own[m]).count() < MAX_SYNONYMS {
                shown.push(Synonym {
                    id: ids[j],
                    meaning: own[m].clone(),
                });
            }
        }
        if !shown.is_empty() {
            out.push((ids[i], shown));
        }
    }
    out
}

/// The parts of a gloss, without what is in brackets: "to happen", "guy".
fn meanings(gloss: &str) -> Vec<String> {
    gloss
        .split([';', ','])
        .map(|part| part.split('(').next().unwrap_or("").trim().to_string())
        .filter(|part| !part.is_empty())
        .collect()
}

/// Rows of a conjugation table that describe it rather than hold a form.
const TABLE_NOTES: [&str; 3] = ["table-tags", "inflection-template", "class"];

/// An entry all of whose senses name a letter or a note ("e", the letter):
/// its plural is no form of the word that happens to be spelled like it.
fn names_a_letter(e: &FullEntry, word: &str) -> bool {
    let usual = usual_gender_only(&e.head_templates);
    let mut senses = (e.senses.iter())
        .filter_map(|s| sense(s, word, &usual))
        .peekable();
    senses.peek().is_some() && senses.all(|s| s.letter)
}

/// A noun's, pronoun's or article's counterpart of the other gender is a word
/// of its own when it is on the list: "padre" is no form of madre, nor "él" of
/// ella. Such a word loses every form of that gender ("padres" too), so the
/// counterpart's sentences aren't its examples. Adjectives and determiners
/// keep theirs: "nueva" is a form of nuevo even where it is also listed as a
/// noun. Returns the number of form rows removed.
pub fn drop_counterparts(words: &mut [Lemma]) -> usize {
    let headwords: HashSet<String> = words.iter().map(|w| w.lemma.to_lowercase()).collect();
    let mut dropped = 0;
    for w in words.iter_mut() {
        if !matches!(w.pos.as_str(), "noun" | "pron" | "article") {
            continue;
        }
        let own = w.lemma.to_lowercase();
        let genders: Vec<&str> = ["masculine", "feminine"]
            .into_iter()
            .filter(|g| {
                w.forms.iter().any(|(f, tag)| {
                    let f = f.to_lowercase();
                    tag == g && f != own && headwords.contains(&f)
                })
            })
            .collect();
        let before = w.forms.len();
        // rows, not spellings: padre keeps "padres" the plural and loses
        // "padres" the "feminine masculine plural"
        w.forms
            .retain(|(_, tag)| !tag.split(' ').any(|t| genders.contains(&t)));
        dropped += before - w.forms.len();
    }
    dropped
}

/// Maps a Wiktionary conjugation-table cell to the app's (tense, person).
/// Voseo, -se subjunctive, future subjunctive, negative imperative and
/// pronoun-attached forms are left out.
fn conj_slot(tags: &[String]) -> Option<(&'static str, &'static str)> {
    let has = |t: &str| tags.iter().any(|x| x == t);
    const SKIP: [&str; 9] = [
        "vos-form",
        "combined-form",
        "imperfect-se",
        "negative",
        "table-tags",
        "inflection-template",
        "class",
        "infinitive",
        "second-person-semantically",
    ];
    if SKIP.iter().any(|t| has(t)) {
        return None;
    }
    if has("gerund") {
        return Some(("gerundio", ""));
    }
    if has("participle") {
        return (has("masculine") && has("singular")).then_some(("participio", ""));
    }
    let tense = if has("imperative") {
        "imperativo"
    } else if has("subjunctive") {
        if has("present") {
            "subjuntivo presente"
        } else if has("imperfect") {
            "subjuntivo imperfecto"
        } else {
            return None;
        }
    } else if has("conditional") {
        "condicional"
    } else if has("present") {
        "presente"
    } else if has("preterite") {
        "pretérito"
    } else if has("imperfect") {
        "imperfecto"
    } else if has("future") {
        "futuro"
    } else {
        return None;
    };
    let plural = has("plural");
    let person = match (
        has("first-person"),
        has("second-person"),
        has("third-person"),
    ) {
        (true, _, _) => 0,
        (_, true, _) => 1,
        (_, _, true) => 2,
        _ => return None,
    } + if plural { 3 } else { 0 };
    Some((tense, PERSONS[person]))
}

/// "plural", "feminine", "feminine plural", … for noun/adjective forms.
fn inflection_tag(tags: &[String]) -> Option<String> {
    const ALLOWED: [&str; 4] = ["plural", "singular", "masculine", "feminine"];
    if tags.is_empty() || tags.iter().any(|t| !ALLOWED.contains(&t.as_str())) {
        return None;
    }
    let has = |t: &str| tags.iter().any(|x| x == t);
    let label = [
        has("feminine").then_some("feminine"),
        has("masculine").then_some("masculine"),
        has("plural").then_some("plural"),
    ]
    .into_iter()
    .flatten()
    .collect::<Vec<_>>()
    .join(" ");
    (!label.is_empty()).then_some(label)
}

/// The entry that defines the word for a learner (the first, in page order,
/// with a usable gloss), its glosses, and whether any of them comes from a
/// vulgar sense. Skips letter names ("de" is also the letter D) and a sense
/// that only restates the word, unless that is what the word first means
/// ("idea", "hotel") and it isn't a function word ("mi" the note).
fn primary<'a>(word: &str, entries: &'a [FullEntry]) -> Option<(&'a FullEntry, Vec<String>, bool)> {
    let function_word = entries
        .iter()
        .any(|e| class_of(&e.pos) == Some(Class::Closed));
    [false, true].into_iter().find_map(|allow_marginal| {
        entries
            .iter()
            .map(|e| {
                let (glosses, vulgar) = entry_glosses(word, e, allow_marginal, function_word);
                (e, glosses, vulgar)
            })
            .find(|(_, g, _)| !g.is_empty())
    })
}

/// How many translations have to say so before they change what a dictionary
/// puts first, and how many times more often than what it does put first.
const SAID: usize = 3;
const TIMES: usize = 3;
/// Sentences enough for a meaning none of them has to be a rare one.
const MANY: usize = 40;

/// The entry and senses a word is mostly used in, starting from the ones the
/// dictionary puts first (`found`): "generador" is a generator, not
/// "generating", and a "contador" more often an accountant than a meter.
fn used<'a>(
    word: &str,
    entries: &'a [FullEntry],
    found: (&'a FullEntry, Vec<String>, bool),
    evidence: &Evidence,
) -> (&'a FullEntry, Vec<String>, bool) {
    let closed = |e: &FullEntry| class_of(&e.pos) == Some(Class::Closed);
    // what "de" or "que" means shows in no one word of a translation
    if entries.iter().any(closed) {
        return found;
    }
    let mut forms: BTreeSet<&str> = [word].into();
    for f in entries
        .iter()
        .filter(|e| e.pos != "verb")
        .flat_map(|e| &e.forms)
    {
        if inflection_tag(&f.tags).is_some() {
            forms.insert(&f.form);
        }
    }
    let translations = evidence.translations(&forms);
    let says = |e: &FullEntry, glosses: &[String]| {
        evidence.says(&join_glosses(glosses, e.pos == "verb"), &translations)
    };
    let first = says(found.0, &found.1);
    let better = entries
        .iter()
        .filter(|e| !std::ptr::eq(*e, found.0))
        .filter_map(|e| {
            let (glosses, vulgar) = entry_glosses(word, e, false, false);
            let n = says(e, &glosses);
            (!vulgar && n >= SAID && n >= TIMES * first).then_some((n, e, glosses))
        })
        // the first of equals
        .rev()
        .max_by_key(|(n, ..)| *n);
    let (entry, mut glosses, vulgar) = match better {
        Some((_, e, glosses)) => (e, glosses, false),
        None => found,
    };

    if entry.pos == "verb" {
        forms.extend(entry.forms.iter().map(|f| f.form.as_str()));
    }
    let translations = evidence.translations(&forms);
    let counts: Vec<usize> = glosses
        .iter()
        .map(|g| evidence.says(g, &translations))
        .collect();
    let first = counts.first().copied().unwrap_or(0);
    if let Some((n, i)) = (1..glosses.len())
        .map(|i| (counts[i], i))
        .rev()
        .max_by_key(|(n, _)| *n)
    {
        if n >= SAID && n >= TIMES * first {
            glosses[..=i].rotate_right(1);
            plain_first(&mut glosses);
        }
    }
    // a meaning that none of many sentences has is a rarity ("avenida" for a
    // flood) next to one that they are full of. Not for verbs, whose meanings
    // take more words than a translation is likely to use.
    let common = counts.iter().max().copied().unwrap_or(0);
    if translations.len() >= MANY && common * 2 >= translations.len() && entry.pos != "verb" {
        glosses.retain(|g| evidence.says(g, &translations) > 0);
    }
    (entry, glosses, vulgar)
}

fn entry_glosses(
    word: &str,
    e: &FullEntry,
    allow_marginal: bool,
    function_word: bool,
) -> (Vec<String>, bool) {
    let closed = class_of(&e.pos) == Some(Class::Closed);
    let usual = usual_gender_only(&e.head_templates);
    let senses: Vec<Sense> = e
        .senses
        .iter()
        .filter_map(|s| sense(s, word, &usual))
        .filter(|s| !s.letter && (allow_marginal || !s.marginal))
        .collect();
    // a noun or adjective with no sense of its own means what it points to:
    // "moto" is a clipping of motocicleta, "maestra" the female maestro. Not
    // verbs: a participle's quoted meaning ("praised") is no word to teach.
    let pointer = matches!(e.pos.as_str(), "noun" | "adj")
        && !senses
            .iter()
            .any(|s| s.kind == Kind::Lemma && !s.clipping && clean_gloss(s.gloss).is_some());
    let mut out: Vec<String> = Vec::new();
    let mut informal: Vec<String> = Vec::new();
    // "factory that makes shoes; shoe shop": what comes after is the same
    // sense in other words, for when there is room left
    let mut others: Vec<String> = Vec::new();
    let (mut out_vulgar, mut informal_vulgar) = (false, false);
    for s in &senses {
        let g = match s.kind {
            Kind::Lemma if s.clipping => clean_derived(s.gloss),
            Kind::Lemma => clean_gloss(s.gloss),
            // function words and comparatives are defined as forms: "accusative
            // of yo: me", "comparative degree of malo: worse"
            _ if closed || s.comparative || keep_as_word(word) => clean_derived(s.gloss),
            _ if pointer && !s.informal => clean_derived(s.gloss),
            _ => None,
        };
        let Some(mut g) = g else { continue };
        if s.pronominal && e.pos == "verb" && !word.ends_with("rse") {
            g = with_se(&g, word);
        }
        let same = |a: &str, b: &str| {
            a.trim_end_matches('!')
                .eq_ignore_ascii_case(b.trim_end_matches('!'))
        };
        // a cognate is its own translation when it leads the entry. A later
        // one is a borrowed technical sense ("mesa" in geology), and one that
        // differs in case is a name ("Romance").
        let cognate = g.trim_end_matches('!') == word.trim_end_matches('!')
            && out.is_empty()
            && informal.is_empty()
            && !function_word;
        if (same(&g, word) && !cognate)
            || descriptive(&g)
            || out.iter().chain(&informal).any(|o| same(o, &g))
        {
            continue;
        }
        if s.informal {
            informal.push(g);
            informal_vulgar |= s.vulgar;
        } else {
            out.push(g);
            out_vulgar |= s.vulgar;
            if s.kind == Kind::Lemma && !s.clipping {
                let rest = s.gloss.split_once(';').map_or("", |(_, rest)| rest);
                let few = |g: &String| {
                    let words = g.trim_start_matches("to ").trim_start_matches("a ");
                    words.split(' ').count() <= 2 && !descriptive(g)
                };
                others.extend(clean_gloss(rest).filter(few));
            }
        }
    }
    // only a word that has just one: the next sense of another says more
    let room = out.len() == 1;
    for g in others.into_iter().filter(|_| room).take(1) {
        if !out.iter().any(|o| o.eq_ignore_ascii_case(&g)) && !g.eq_ignore_ascii_case(word) {
            out.push(g);
        }
    }
    let (mut out, vulgar) = match out.is_empty() {
        true => (informal, informal_vulgar),
        false => (out, out_vulgar),
    };
    plain_first(&mut out);
    (out, vulgar)
}

/// What the verb means with "se" only, and that it takes one: "to fall in
/// love (enamorarse)". In a word or two, since the verb is there too.
fn with_se(gloss: &str, verb: &str) -> String {
    const SHORT: usize = 24;
    let first = gloss.split(", ").next().unwrap_or(gloss);
    let gloss = match gloss.chars().count() {
        0..=SHORT => gloss,
        _ => first,
    };
    format!("{gloss} ({verb}se)")
}

/// The gloss without the "(enamorarse)" of `with_se`.
fn without_se(gloss: &str) -> &str {
    match gloss.rsplit_once(" (") {
        Some((bare, note)) if note.ends_with("se)") => bare,
        _ => gloss,
    }
}

/// The card is about the verb as it stands there, so a meaning it has without
/// "se" comes first, however much more often the other is meant: "levantar" is
/// to lift, and then "to get up (levantarse)".
fn plain_first(glosses: &mut [String]) {
    let plain = (glosses.iter()).position(|g| without_se(g) == g.as_str());
    if let Some(i) = plain {
        glosses[..=i].rotate_right(1);
    }
}

/// Usage notes rather than translations: "Used to express…", "Senses relating to…".
fn descriptive(g: &str) -> bool {
    const NOTES: [&str; 12] = [
        "used ",
        "senses ",
        "denotes ",
        "indicates ",
        "expresses ",
        "said ",
        "dependent ",
        "substitutes ",
        "points out ",
        "best translated ",
        "synonym of ",
        "only used ",
    ];
    let lower = g.to_lowercase();
    NOTES.iter().any(|n| lower.starts_with(n))
        || lower.contains(" senses")
        // a sentence, not a list of names ("American, U.S. American")
        || (g.chars().next().is_some_and(char::is_uppercase)
            && g.split(',').any(|part| part.split_whitespace().count() >= 3))
}

/// Up to three senses within 48 characters: short enough for an answer button.
/// A sense that had to be cut in the middle (see `shorten`) is left out when
/// the word has one that is whole.
fn join_glosses(glosses: &[String], verb: bool) -> String {
    let mut chosen: Vec<String> = Vec::new();
    let mut seen: HashSet<String> = HashSet::new();
    let mut len = 0;
    let cut = |g: &String| g.ends_with(CUT);
    let whole = glosses.iter().any(|g| !cut(g));
    for g in glosses.iter().filter(|g| !(whole && cut(g))) {
        // later senses often repeat an earlier one's words ("and; plus, and",
        // and for verbs "to start, begin; to begin"): keep only what's new,
        // and skip a sense with nothing new. Only for verbs is "to wait" the
        // same as "wait"; "to you" and "you" are different senses of "te".
        let key = |part: &str| {
            let lower = without_se(part).to_lowercase();
            match lower.strip_prefix("to ") {
                Some(bare) if verb => bare.to_string(),
                _ => lower,
            }
        };
        let mut fresh: Vec<&str> = Vec::new();
        for part in g.split(", ") {
            if !seen.contains(&key(part)) && !fresh.iter().any(|f| key(f) == key(part)) {
                fresh.push(part);
            }
        }
        if fresh.is_empty() {
            continue;
        }
        let sense = fresh.join(", ");
        // "to be glad; to be happy (alegrarse)" needs saying once
        if let Some(last) = chosen.last_mut() {
            let note = |g: &str| g[without_se(g).len()..].to_string();
            if !note(last).is_empty() && note(last) == note(&sense) {
                let joined = format!("{}, {sense}", without_se(last));
                let n = without_se(&sense).chars().count() + 2;
                if len + n <= 48 {
                    *last = joined;
                    len += n;
                }
                seen.extend(fresh.iter().map(|p| key(p)));
                continue;
            }
        }
        // an answer button leaves out what is in brackets
        let n = without_se(&sense).chars().count();
        if !chosen.is_empty() && len + 2 + n > 48 {
            break;
        }
        len += if chosen.is_empty() { n } else { n + 2 };
        seen.extend(fresh.iter().map(|p| key(p)));
        chosen.push(sense);
        if chosen.len() == 3 {
            break;
        }
    }
    chosen.join("; ")
}

/// First short segment of a Wiktionary gloss, without parentheticals.
fn clean_gloss(raw: &str) -> Option<String> {
    let mut s = String::new();
    let mut depth = 0u32;
    for c in raw.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            '“' | '”' | '"' => {}
            _ if depth == 0 => s.push(c),
            _ => {}
        }
    }
    let s = match s.split_once(':') {
        Some((_, after)) if !after.trim().is_empty() => after.to_string(),
        _ => s,
    };
    let first = s.split(';').next()?.trim();
    let first = first.strip_prefix("translated as ").unwrap_or(first);
    let first = first
        .split(',')
        .map(str::trim)
        .filter(|p| !p.is_empty())
        .take(3)
        .collect::<Vec<_>>()
        .join(", ");
    let first = first.split_whitespace().collect::<Vec<_>>().join(" ");
    let first = first.trim_end_matches(['.', ',', ':', ';', ' ']);
    if first.is_empty() {
        return None;
    }
    Some(shorten(first, 40))
}

/// The English inside a "form of" gloss: "accusative of yo: me" → "me",
/// "apocopic form of mío, my" → "my", "masculine plural of el (“the”)" → "the".
fn clean_derived(raw: &str) -> Option<String> {
    if let (Some(a), Some(b)) = (raw.find('“'), raw.find('”')) {
        if a < b {
            return clean_gloss(&raw[a + '“'.len_utf8()..b]);
        }
    }
    if let Some(i) = raw.rfind(':') {
        return clean_gloss(&raw[i + 1..]);
    }
    let (_, rest) = raw.split_once(" of ")?;
    let (_, after) = rest.split_once([',', ';'])?;
    clean_gloss(after)
}

/// The mark at the end of a gloss that was cut in the middle of a phrase.
const CUT: char = '…';

/// `s` in at most `max` characters and a mark. A list is cut after a whole
/// alternative: "to go out, to leave, …" keeps what fits. A phrase can only
/// be cut in the middle, and then says so: "stone that separates the firebox
/// from" read as if it were a meaning, and "of, from or relating to the
/// Canary Islands" was cut down to "of".
fn shorten(s: &str, max: usize) -> String {
    if s.chars().count() <= max {
        return s.to_string();
    }
    let cut: String = s.chars().take(max).collect();
    // what stands before a comma is an alternative of its own only if it
    // says something
    const LINKS: [&str; 8] = ["of", "from", "to", "in", "on", "for", "or", "and"];
    let says_something = |list: &str| {
        list.split([',', ' '])
            .any(|w| !w.is_empty() && !LINKS.contains(&w))
    };
    match cut.rfind(", ") {
        Some(i) if i > 0 && says_something(&cut[..i]) => cut[..i].to_string(),
        _ => match cut.rfind(' ') {
            Some(i) if i > 0 => format!("{}{CUT}", &cut[..i]),
            _ => format!("{cut}{CUT}"),
        },
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sentences::{English, Pair};

    fn english() -> English {
        English::parse(include_str!("../curation/english_forms.tsv")).unwrap()
    }

    fn index(lines: &[&str]) -> Index {
        let jsonl: Vec<String> = lines.iter().map(|l| l.replace('\n', "")).collect();
        Index::build(jsonl.join("\n").as_bytes())
    }

    const TENER: &str = r#"{"word":"tener","pos":"verb","lang_code":"es","senses":[{"glosses":["to have; to possess"],"tags":["transitive"]}],"forms":[
        {"form":"irregular","tags":["table-tags"],"source":"conjugation"},
        {"form":"teniendo","tags":["gerund"],"source":"conjugation"},
        {"form":"tenido","tags":["masculine","participle","past","singular"],"source":"conjugation"},
        {"form":"tenidas","tags":["feminine","participle","past","plural"],"source":"conjugation"},
        {"form":"tengo","tags":["first-person","indicative","present","singular"],"source":"conjugation"},
        {"form":"tenés","tags":["indicative","informal","present","second-person","singular","vos-form"],"source":"conjugation"},
        {"form":"tienes","tags":["indicative","informal","present","second-person","singular"],"source":"conjugation"},
        {"form":"tenéis","tags":["indicative","plural","present","second-person"],"source":"conjugation"},
        {"form":"tuve","tags":["first-person","indicative","preterite","singular"],"source":"conjugation"},
        {"form":"tuviese","tags":["first-person","imperfect","imperfect-se","singular","subjunctive"],"source":"conjugation"},
        {"form":"tuviera","tags":["first-person","imperfect","singular","subjunctive"],"source":"conjugation"},
        {"form":"tendría","tags":["conditional","first-person","indicative","singular"],"source":"conjugation"},
        {"form":"ten","tags":["imperative","informal","second-person","singular"],"source":"conjugation"},
        {"form":"tenga","tags":["formal","imperative","second-person-semantically","singular","third-person"],"source":"conjugation"},
        {"form":"tengas","tags":["imperative","negative","second-person","singular"],"source":"conjugation"},
        {"form":"tenerlo","tags":["accusative","combined-form","infinitive"],"source":"conjugation"}]}"#;
    const TENGO: &str = r#"{"word":"tengo","pos":"verb","lang_code":"es","senses":[{"glosses":["first-person singular present indicative of tener"],"tags":["form-of"],"form_of":[{"word":"tener"}]}]}"#;
    const CASA_NOUN: &str = r#"{"word":"casa","pos":"noun","lang_code":"es","senses":[{"glosses":["house"],"tags":["feminine"]}],"forms":[{"form":"casas","tags":["plural"]}]}"#;
    const CASA_VERB: &str = r#"{"word":"casa","pos":"verb","lang_code":"es","senses":[{"glosses":["inflection of casar:"],"tags":["form-of"],"form_of":[{"word":"casar"}]}]}"#;
    const CASAR: &str =
        r#"{"word":"casar","pos":"verb","lang_code":"es","senses":[{"glosses":["to marry"]}]}"#;
    const SALE_INTJ: &str = r#"{"word":"sale","pos":"intj","lang_code":"es","senses":[{"glosses":["ok"],"tags":["Mexico"]}]}"#;
    const SALE_VERB: &str = r#"{"word":"sale","pos":"verb","lang_code":"es","senses":[{"glosses":["third-person singular present indicative of salir"],"tags":["form-of"],"form_of":[{"word":"salir"}]}]}"#;
    const SALIR: &str = r#"{"word":"salir","pos":"verb","lang_code":"es","senses":[{"glosses":["to leave, to go out"]}]}"#;
    const ME: &str = r#"{"word":"me","pos":"pron","lang_code":"es","senses":[{"glosses":["accusative of yo: me"],"tags":["form-of"],"form_of":[{"word":"yo"}]}]}"#;
    const YO: &str = r#"{"word":"yo","pos":"pron","lang_code":"es","senses":[{"glosses":["I"]}]}"#;
    const ERA_NOUN: &str =
        r#"{"word":"era","pos":"noun","lang_code":"es","senses":[{"glosses":["era, age"]}]}"#;
    const ERA_VERB: &str = r#"{"word":"era","pos":"verb","lang_code":"es","senses":[{"glosses":["first/third-person singular imperfect indicative of ser"],"tags":["form-of"],"form_of":[{"word":"ser"}]}]}"#;
    const SER: &str =
        r#"{"word":"ser","pos":"verb","lang_code":"es","senses":[{"glosses":["to be"]}]}"#;

    fn ranked(idx: &Index, freq: &[(&str, u64)]) -> Vec<String> {
        let freq: Vec<(String, u64)> = freq.iter().map(|(f, c)| (f.to_string(), *c)).collect();
        idx.rank(&freq).into_iter().map(|(w, _)| w).collect()
    }

    #[test]
    fn inflections_count_towards_their_lemma() {
        let idx = index(&[TENER, TENGO]);
        assert_eq!(ranked(&idx, &[("tengo", 100), ("tener", 5)]), ["tener"]);
    }

    #[test]
    fn a_mainstream_word_keeps_its_own_count() {
        let idx = index(&[CASA_NOUN, CASA_VERB, CASAR]);
        let r = ranked(&idx, &[("casa", 100), ("casar", 3)]);
        assert_eq!(r, ["casa", "casar"]);
    }

    #[test]
    fn a_regional_homograph_does_not_steal_the_verb_form() {
        let idx = index(&[SALE_INTJ, SALE_VERB, SALIR]);
        assert_eq!(ranked(&idx, &[("sale", 100)]), ["salir"]);
    }

    #[test]
    fn curated_forms_go_to_their_verb() {
        let idx = index(&[
            r#"{"word":"abra","pos":"noun","lang_code":"es","senses":[{"glosses":["mountain pass"]}]}"#,
            r#"{"word":"abra","pos":"verb","lang_code":"es","senses":[{"glosses":["first-person singular present subjunctive of abrir"],"tags":["form-of"],"form_of":[{"word":"abrir"}]}]}"#,
            r#"{"word":"abrir","pos":"verb","lang_code":"es","senses":[{"glosses":["to open"]}]}"#,
        ]);
        assert_eq!(ranked(&idx, &[("abra", 100)]), ["abrir"]);
    }

    #[test]
    fn a_listed_form_is_no_word_for_its_own_forms_either() {
        // "robado" is in inflections.txt: an adjective in the dictionary, but
        // nothing more than the participle of robar
        let idx = index(&[
            r#"{"word":"robar","pos":"verb","lang_code":"es","senses":[{"glosses":["to steal"]}]}"#,
            r#"{"word":"robado","pos":"adj","lang_code":"es","senses":[{"glosses":["stolen"]}]}"#,
            r#"{"word":"robado","pos":"verb","lang_code":"es","senses":[{"glosses":["past participle of robar"],"tags":["form-of","participle","past"],"form_of":[{"word":"robar"}]}]}"#,
            r#"{"word":"robada","pos":"adj","lang_code":"es","senses":[{"glosses":["feminine singular of robado"],"tags":["feminine","form-of","singular"],"form_of":[{"word":"robado"}]}]}"#,
            r#"{"word":"robados","pos":"adj","lang_code":"es","senses":[{"glosses":["masculine plural of robado"],"tags":["form-of","masculine","plural"],"form_of":[{"word":"robado"}]}]}"#,
        ]);
        // its feminine and plural would otherwise keep "robado" on the list
        assert_eq!(
            idx.rank(&freq(&[
                ("robado", 100),
                ("robada", 40),
                ("robados", 30),
                ("robar", 5)
            ])),
            [("robar".to_string(), 175.0)]
        );
        // and they are stored as forms of the verb, so a search finds it
        let wanted: HashSet<String> = ["robar".to_string(), "robado".to_string()].into();
        let forms = idx.inflections_of(&wanted);
        let mut of_robar = forms["robar"].clone();
        of_robar.sort();
        assert_eq!(of_robar, ["robada", "robado", "robados"]);
        assert!(!forms.contains_key("robado"));
    }

    #[test]
    fn curated_forms_go_to_their_adjective_too() {
        // "limpia" is in inflections.txt: a noun of its own ("a clean-up"), but
        // mostly the feminine of limpio or a form of limpiar
        let idx = index(&[
            r#"{"word":"limpia","pos":"noun","lang_code":"es","senses":[{"glosses":["cleaning, clean-up"]}]}"#,
            r#"{"word":"limpia","pos":"adj","lang_code":"es","senses":[{"glosses":["feminine singular of limpio"],"tags":["feminine","form-of","singular"],"form_of":[{"word":"limpio"}]}]}"#,
            r#"{"word":"limpia","pos":"verb","lang_code":"es","senses":[{"glosses":["third-person singular present indicative of limpiar"],"tags":["form-of"],"form_of":[{"word":"limpiar"}]}]}"#,
            r#"{"word":"limpio","pos":"adj","lang_code":"es","senses":[{"glosses":["clean"]}]}"#,
            r#"{"word":"limpiar","pos":"verb","lang_code":"es","senses":[{"glosses":["to clean"]}]}"#,
        ]);
        // shared in proportion to what each is known to get on its own
        assert_eq!(
            idx.rank(&freq(&[("limpia", 100), ("limpio", 29), ("limpiar", 9)])),
            [
                ("limpio".to_string(), 29.0 + 75.0),
                ("limpiar".to_string(), 9.0 + 25.0)
            ]
        );
    }

    #[test]
    fn comparatives_stay_words_and_apocopic_forms_fold() {
        let idx = index(&[
            r#"{"word":"malo","pos":"adj","lang_code":"es","senses":[{"glosses":["bad"]}]}"#,
            r#"{"word":"peor","pos":"adj","lang_code":"es","senses":[{"glosses":["comparative degree of malo: worse"],"tags":["comparative","form-of"],"form_of":[{"word":"malo"}]}]}"#,
            r#"{"word":"bueno","pos":"adj","lang_code":"es","senses":[{"glosses":["good"]}]}"#,
            r#"{"word":"buen","pos":"adj","lang_code":"es","senses":[{"glosses":["apocopic form of bueno"],"tags":["alt-of","apocopic"],"alt_of":[{"word":"bueno"}]}]}"#,
            r#"{"word":"mucho","pos":"adj","lang_code":"es","senses":[{"glosses":["much"]}]}"#,
            r#"{"word":"muy","pos":"adv","lang_code":"es","senses":[{"glosses":["apocopic form of mucho; very"],"tags":["alt-of","apocopic"],"alt_of":[{"word":"mucho"}]}]}"#,
        ]);
        let r = ranked(
            &idx,
            &[
                ("peor", 50),
                ("malo", 40),
                ("buen", 30),
                ("muy", 20),
                ("bueno", 5),
                ("mucho", 1),
            ],
        );
        assert_eq!(r, ["peor", "malo", "bueno", "muy", "mucho"]);
        let peor = full(&[
            r#"{"word":"peor","pos":"adj","senses":[{"glosses":["comparative degree of malo: worse"],"tags":["comparative","form-of"],"form_of":[{"word":"malo"}]}]}"#,
        ]);
        assert_eq!(
            join_glosses(&primary("peor", &peor).unwrap().1, false),
            "worse"
        );
        let muy = full(&[
            r#"{"word":"muy","pos":"adv","senses":[{"glosses":["apocopic form of mucho; very"],"tags":["alt-of","apocopic"],"alt_of":[{"word":"mucho"}]}]}"#,
        ]);
        assert_eq!(
            join_glosses(&primary("muy", &muy).unwrap().1, false),
            "very"
        );
    }

    #[test]
    fn function_words_are_not_folded_into_other_words() {
        let idx = index(&[ME, YO]);
        assert_eq!(ranked(&idx, &[("me", 100), ("yo", 50)]), ["me", "yo"]);
    }

    #[test]
    fn core_verbs_win_over_rare_homographs() {
        // the age is a word all the same, with the hundredth of them that
        // homographs.tsv gives it
        let idx = index(&[ERA_NOUN, ERA_VERB, SER]);
        assert_eq!(ranked(&idx, &[("era", 100)]), ["ser", "era"]);
        let shares = idx.rank(&[("era".to_string(), 1_000)]);
        assert_eq!(shares[0].1, 99.0 * shares[1].1);
    }

    #[test]
    fn abbreviations_and_fillers() {
        let idx = index(&[
            r#"{"word":"señor","pos":"noun","lang_code":"es","senses":[{"glosses":["sir"]}]}"#,
        ]);
        assert_eq!(ranked(&idx, &[("sr.", 10), ("oh", 99)]), ["señor"]);
    }

    #[test]
    fn conjugation_table_maps_to_app_slots_without_voseo() {
        let idx = index(&[TENER]);
        let wanted: HashSet<String> = ["tener".to_string()].into();
        let english = english();
        let found = details(
            TENER.replace('\n', "").as_bytes(),
            &wanted,
            &idx,
            &HashMap::new(),
            &Evidence::new(&[], &english),
        );
        let tener = &found.lemmas["tener"];
        let slot = |t: &str, p: &str| {
            tener
                .conjugations
                .iter()
                .find(|c| c.tense == t && c.person == p)
                .map(|c| c.form.as_str())
        };
        assert_eq!(slot("presente", "yo"), Some("tengo"));
        assert_eq!(slot("presente", "tú"), Some("tienes"));
        assert_eq!(slot("presente", "vosotros"), Some("tenéis"));
        assert_eq!(slot("pretérito", "yo"), Some("tuve"));
        assert_eq!(slot("subjuntivo imperfecto", "yo"), Some("tuviera"));
        assert_eq!(slot("condicional", "yo"), Some("tendría"));
        assert_eq!(slot("imperativo", "tú"), Some("ten"));
        assert_eq!(slot("gerundio", ""), Some("teniendo"));
        assert_eq!(slot("participio", ""), Some("tenido"));
        assert!(tener
            .conjugations
            .iter()
            .all(|c| !["tenés", "tuviese", "tengas", "tenerlo"].contains(&c.form.as_str())));
        assert!(tener
            .forms
            .contains(&("tenidas".into(), "participio".into())));
        assert_eq!(tener.gloss, "to have; to possess");
    }

    #[test]
    fn vos_forms_are_marked_unless_they_are_something_else_too() {
        const TENES: &str = r#"{"word":"tenés","pos":"verb","lang_code":"es","senses":[{"glosses":["second-person singular voseo present indicative of tener"],"tags":["form-of"],"form_of":[{"word":"tener"}]}]}"#;
        // "tenés" is in the forms (pass 1 saw it), though in no slot of the table
        let tener = detail("tener", &[TENER, TENGO, TENES]).unwrap();
        assert!(tener.forms.contains(&("tenés".into(), String::new())));
        assert_eq!(tener.voseo, ["tenés"]);
        // "sé" is ser's vos imperative and its tú imperative; "sos" is only vos
        let ser = [
            r#"{"word":"ser","pos":"verb","lang_code":"es","senses":[{"glosses":["to be"]}],"forms":[
                {"form":"sos","tags":["indicative","informal","present","second-person","singular","vos-form"],"source":"conjugation"},
                {"form":"eres","tags":["indicative","informal","present","second-person","singular"],"source":"conjugation"},
                {"form":"sé","tags":["imperative","informal","second-person","singular"],"source":"conjugation"},
                {"form":"sé","tags":["imperative","informal","second-person","singular","vos-form"],"source":"conjugation"}]}"#,
            r#"{"word":"sos","pos":"verb","lang_code":"es","senses":[{"glosses":["second-person singular voseo present indicative of ser"],"tags":["form-of"],"form_of":[{"word":"ser"}]}]}"#,
        ];
        assert_eq!(detail("ser", &ser).unwrap().voseo, ["sos"]);
        // "Tomás" is the name far more often than "vos tomás": the spelling
        // is in curation/exclude.txt, so tomar has no such form at all
        let tomar = [
            r#"{"word":"tomar","pos":"verb","lang_code":"es","senses":[{"glosses":["to take"]}],"forms":[
                {"form":"tomás","tags":["indicative","informal","present","second-person","singular","vos-form"],"source":"conjugation"},
                {"form":"tomá","tags":["imperative","informal","second-person","singular","vos-form"],"source":"conjugation"}]}"#,
            r#"{"word":"tomás","pos":"verb","lang_code":"es","senses":[{"glosses":["second-person singular voseo present indicative of tomar"],"tags":["form-of"],"form_of":[{"word":"tomar"}]}]}"#,
            r#"{"word":"tomá","pos":"verb","lang_code":"es","senses":[{"glosses":["second-person singular voseo imperative of tomar"],"tags":["form-of"],"form_of":[{"word":"tomar"}]}]}"#,
            r#"{"word":"Tomás","pos":"name","lang_code":"es","senses":[{"glosses":["a male given name"]}]}"#,
        ];
        let tomar = detail("tomar", &tomar).unwrap();
        assert_eq!(tomar.voseo, ["tomá"]);
        assert!(!tomar.forms.iter().any(|(f, _)| f == "tomás"));
        // that list is the only way out: a vos form Wiktionary also knows as
        // a name ("Salvá" is a surname) is a vos form like any other
        let salvar = [
            r#"{"word":"salvar","pos":"verb","lang_code":"es","senses":[{"glosses":["to save"]}],"forms":[
                {"form":"salvá","tags":["imperative","informal","second-person","singular","vos-form"],"source":"conjugation"}]}"#,
            r#"{"word":"salvá","pos":"verb","lang_code":"es","senses":[{"glosses":["second-person singular voseo imperative of salvar"],"tags":["form-of"],"form_of":[{"word":"salvar"}]}]}"#,
            r#"{"word":"Salvá","pos":"name","lang_code":"es","senses":[{"glosses":["a surname"]}]}"#,
        ];
        assert_eq!(detail("salvar", &salvar).unwrap().voseo, ["salvá"]);
        // a noun has no vos forms, whatever its verb homograph's table says
        assert!(detail("casa", &[CASA_NOUN]).unwrap().voseo.is_empty());
    }

    #[test]
    fn nouns_get_inflections_and_no_conjugations() {
        let casa = detail("casa", &[CASA_NOUN]).unwrap();
        assert!(casa.conjugations.is_empty());
        assert!(casa.forms.contains(&("casas".into(), "plural".into())));
        assert_eq!(casa.pos, "noun");
    }

    #[test]
    fn letter_name_entries_add_no_forms() {
        // "es" is the plural of the letter, and nearly always the verb
        let e = detail(
            "e",
            &[
                r#"{"word":"e","pos":"conj","lang_code":"es","senses":[{"glosses":["and (used before words that begin with an i sound)"]}]}"#,
                r#"{"word":"e","pos":"noun","lang_code":"es","senses":[{"glosses":["The name of the Latin-script letter E/e."],"tags":["feminine"]}],"forms":[{"form":"es","tags":["plural"]}]}"#,
            ],
        )
        .unwrap();
        assert_eq!(e.forms, [("e".to_string(), String::new())]);
        // "mi" is a noun too (the note), so pass 1 takes "míes", the plural
        // of the Greek letter, for its plural: still not a form of "mi"
        let mi = detail(
            "mi",
            &[
                r#"{"word":"mi","pos":"det","lang_code":"es","senses":[{"glosses":["apocopic form of mío, my"],"tags":["alt-of","apocopic"],"alt_of":[{"word":"mío"}]}],"forms":[{"form":"mis","tags":["plural"]}]}"#,
                r#"{"word":"mi","pos":"noun","lang_code":"es","senses":[{"glosses":["mu; the Greek letter Μ, μ"],"tags":["feminine"]}],"forms":[{"form":"míes","tags":["plural"]}]}"#,
                r#"{"word":"mi","pos":"noun","lang_code":"es","senses":[{"glosses":["mi"],"tags":["masculine"]}],"forms":[{"form":"mis","tags":["plural"]}]}"#,
                r#"{"word":"míes","pos":"noun","lang_code":"es","senses":[{"glosses":["plural of mi"],"tags":["form-of","plural"],"form_of":[{"word":"mi"}]}]}"#,
                r#"{"word":"mis","pos":"noun","lang_code":"es","senses":[{"glosses":["plural of mi"],"tags":["form-of","plural"],"form_of":[{"word":"mi"}]}]}"#,
            ],
        )
        .unwrap();
        assert_eq!(forms_of(&mi), [("mi", ""), ("mis", "plural")]);
        // an entry that also means something else keeps its forms
        let delta = detail(
            "delta",
            &[
                r#"{"word":"delta","pos":"noun","lang_code":"es","senses":[{"glosses":["delta (Greek letter)"]},{"glosses":["delta (landform at the mouth of a river)"]}],"forms":[{"form":"deltas","tags":["plural"]}]}"#,
            ],
        )
        .unwrap();
        assert!(delta.forms.contains(&("deltas".into(), "plural".into())));
    }

    fn listed(lemma: &str, pos: &str, forms: &[(&str, &str)]) -> Lemma {
        let mut all = vec![(lemma.to_string(), String::new())];
        all.extend(forms.iter().map(|(f, t)| (f.to_string(), t.to_string())));
        all.sort();
        Lemma {
            lemma: lemma.to_string(),
            pos: pos.to_string(),
            gloss: "gloss".to_string(),
            passed_over: None,
            gloss_es: None,
            article: None,
            gender: None,
            ipa: None,
            synonyms: Vec::new(),
            region: None,
            register: None,
            forms: all,
            conjugations: Vec::new(),
            voseo: Vec::new(),
        }
    }

    fn forms_of(l: &Lemma) -> Vec<(&str, &str)> {
        l.forms
            .iter()
            .map(|(f, t)| (f.as_str(), t.as_str()))
            .collect()
    }

    #[test]
    fn a_nouns_counterpart_is_not_its_form() {
        // the rows Wiktionary's noun tables give the two words
        let mut words = [
            listed(
                "madre",
                "noun",
                &[
                    ("madres", "plural"),
                    ("padre", "masculine"),
                    ("padres", "masculine plural"),
                ],
            ),
            listed(
                "padre",
                "noun",
                &[
                    ("madre", "feminine"),
                    ("madres", "feminine plural"),
                    ("padres", "feminine masculine plural"),
                    ("padres", "plural"),
                    ("padrecito", ""),
                ],
            ),
        ];
        assert_eq!(drop_counterparts(&mut words), 5);
        assert_eq!(forms_of(&words[0]), [("madre", ""), ("madres", "plural")]);
        // rows go, not spellings: "padres" is still padre's plural
        assert_eq!(
            forms_of(&words[1]),
            [("padre", ""), ("padrecito", ""), ("padres", "plural")]
        );
        // nothing left to drop
        assert_eq!(drop_counterparts(&mut words), 0);
    }

    #[test]
    fn pronouns_and_articles_lose_their_counterparts_too() {
        let mut words = [
            listed(
                "ella",
                "pron",
                &[
                    ("ellas", "plural"),
                    ("ellos", "masculine plural"),
                    ("él", "masculine"),
                ],
            ),
            listed(
                "él",
                "pron",
                &[
                    ("ella", "feminine"),
                    ("ellas", "feminine plural"),
                    ("ellos", "masculine plural"),
                ],
            ),
            listed(
                "el",
                "article",
                &[
                    ("la", "feminine"),
                    ("las", "feminine plural"),
                    ("los", "plural"),
                ],
            ),
            listed(
                "la",
                "article",
                &[
                    ("el", "masculine"),
                    ("las", "plural"),
                    ("los", "masculine plural"),
                ],
            ),
        ];
        assert_eq!(drop_counterparts(&mut words), 8);
        assert_eq!(forms_of(&words[0]), [("ella", ""), ("ellas", "plural")]);
        // its own gender stays, whatever the tag calls it
        assert_eq!(
            forms_of(&words[1]),
            [("ellos", "masculine plural"), ("él", "")]
        );
        assert_eq!(forms_of(&words[2]), [("el", ""), ("los", "plural")]);
        assert_eq!(forms_of(&words[3]), [("la", ""), ("las", "plural")]);
    }

    #[test]
    fn an_adjective_keeps_its_feminine_even_if_that_is_a_word() {
        // "nueva" is also listed as a noun ("news"): "una casa nueva" is
        // still nuevo, and the sentence's English says which it is
        let nuevo = [
            ("nueva", "feminine"),
            ("nuevas", "feminine plural"),
            ("nuevos", "masculine plural"),
        ];
        let este = [("esta", "feminine"), ("estas", "feminine plural")];
        let mut words = [
            listed("nuevo", "adj", &nuevo),
            listed("nueva", "noun", &[("nuevas", "plural")]),
            listed("este", "det", &este),
            listed("esta", "pron", &[]),
        ];
        assert_eq!(drop_counterparts(&mut words), 0);
        assert_eq!(
            forms_of(&words[0]),
            forms_of(&listed("nuevo", "adj", &nuevo))
        );
        assert_eq!(forms_of(&words[2]), forms_of(&listed("este", "det", &este)));
    }

    #[test]
    fn a_counterpart_not_in_the_list_is_kept() {
        let alcalde = [
            ("alcaldes", "plural"),
            ("alcaldesa", "feminine"),
            ("alcaldesas", "feminine plural"),
        ];
        let mut words = [
            listed("alcalde", "noun", &alcalde),
            // a word that is only somebody's plural triggers nothing
            listed("alcaldesas", "noun", &[]),
        ];
        assert_eq!(drop_counterparts(&mut words), 0);
        assert_eq!(
            forms_of(&words[0]),
            forms_of(&listed("alcalde", "noun", &alcalde))
        );
    }

    #[test]
    fn region_and_register_flags() {
        let idx = index(&[
            r#"{"word":"computadora","pos":"noun","lang_code":"es","senses":[{"glosses":["computer"],"tags":["Mexico","Peru"]}]}"#,
            r#"{"word":"ordenador","pos":"noun","lang_code":"es","senses":[{"glosses":["computer"],"tags":["Spain"]}]}"#,
            r#"{"word":"joder","pos":"verb","lang_code":"es","senses":[{"glosses":["to annoy"],"tags":["vulgar"]}]}"#,
            r#"{"word":"tonto","pos":"adj","lang_code":"es","senses":[{"glosses":["silly"],"tags":["derogatory","mildly","offensive"]}]}"#,
        ]);
        assert_eq!(idx.region("computadora"), Some("latam"));
        assert_eq!(idx.region("ordenador"), None);
        assert_eq!(idx.register("joder"), Some("vulgar"));
        assert_eq!(idx.register("tonto"), None);
    }

    fn full(lines: &[&str]) -> Vec<FullEntry> {
        lines
            .iter()
            .map(|l| serde_json::from_str(l).unwrap())
            .collect()
    }

    #[test]
    fn proper_names_with_only_obscure_senses_are_dropped() {
        let idx = index(&[
            r#"{"word":"Fernando","pos":"name","lang_code":"es","senses":[{"glosses":["a male given name"]}]}"#,
            r#"{"word":"fernando","pos":"noun","lang_code":"es","senses":[{"glosses":["a kind of bread"],"tags":["Colombia"]}]}"#,
            r#"{"word":"Rosa","pos":"name","lang_code":"es","senses":[{"glosses":["a female given name"]}]}"#,
            r#"{"word":"rosa","pos":"noun","lang_code":"es","senses":[{"glosses":["rose"]}]}"#,
        ]);
        assert_eq!(ranked(&idx, &[("fernando", 90), ("rosa", 10)]), ["rosa"]);
    }

    #[test]
    fn primary_entry_skips_letter_names_self_glosses_and_usage_notes() {
        let de = full(&[
            r#"{"word":"de","pos":"noun","senses":[{"glosses":["The name of the Latin script letter D/d."]}]}"#,
            r#"{"word":"de","pos":"prep","senses":[{"glosses":["of; 's"]},{"glosses":["from (with the source of)"]}]}"#,
        ]);
        let (e, g, _) = primary("de", &de).unwrap();
        assert_eq!(
            (e.pos.as_str(), join_glosses(&g, false).as_str()),
            ("prep", "of; from")
        );

        let mi = full(&[
            r#"{"word":"mi","pos":"noun","senses":[{"glosses":["mi"]}]}"#,
            r#"{"word":"mi","pos":"det","senses":[{"glosses":["apocopic form of mío, my"],"tags":["alt-of"],"alt_of":[{"word":"mío"}]}]}"#,
        ]);
        let (e, g, _) = primary("mi", &mi).unwrap();
        assert_eq!(
            (e.pos.as_str(), join_glosses(&g, false).as_str()),
            ("det", "my")
        );

        let venir = full(&[
            r#"{"word":"venir","pos":"verb","senses":[{"glosses":["Senses relating to literal movement"]},{"glosses":["Senses relating to literal movement","to come"]},{"glosses":["used to express something"]}]}"#,
        ]);
        assert_eq!(
            join_glosses(&primary("venir", &venir).unwrap().1, true),
            "to come"
        );
    }

    #[test]
    fn slang_and_insults_only_when_there_is_nothing_plainer() {
        let perro = full(&[
            r#"{"word":"perro","pos":"noun","senses":[{"glosses":["dog"]},{"glosses":["asshole (despicable person)"],"tags":["derogatory"]},{"glosses":["lazy person"]}]}"#,
        ]);
        assert_eq!(
            join_glosses(&primary("perro", &perro).unwrap().1, false),
            "dog; lazy person"
        );
        // with nothing plainer, the informal sense is still the gloss
        let pasta = full(&[
            r#"{"word":"pasta","pos":"noun","senses":[{"glosses":["dough"],"tags":["slang"]}]}"#,
        ]);
        assert_eq!(
            join_glosses(&primary("pasta", &pasta).unwrap().1, false),
            "dough"
        );
        // colloquial isn't slang: everyday Spain Spanish keeps its place
        let tio = full(&[
            r#"{"word":"tío","pos":"noun","senses":[{"glosses":["uncle"]},{"glosses":["dude, guy"],"tags":["colloquial"]}]}"#,
        ]);
        assert_eq!(
            join_glosses(&primary("tío", &tio).unwrap().1, false),
            "uncle; dude, guy"
        );
    }

    /// (part of speech, gloss) of the entry that defines `word`.
    fn defined(word: &str, lines: &[&str]) -> Option<(String, String)> {
        let entries = full(lines);
        let p = primary(word, &entries)?;
        Some((p.0.pos.clone(), join_glosses(&p.1, p.0.pos == "verb")))
    }

    /// What the word list would hold for `word`, given these dump lines.
    fn detail(word: &str, lines: &[&str]) -> Option<Lemma> {
        curated_detail(word, lines, "")
    }

    /// The same, with `glosses` as the curated glosses file.
    fn curated_detail(word: &str, lines: &[&str], glosses: &str) -> Option<Lemma> {
        told(word, lines, glosses, &[])
    }

    /// The same, with these (Spanish, English) sentences to go by.
    fn told(word: &str, lines: &[&str], glosses: &str, pairs: &[(&str, &str)]) -> Option<Lemma> {
        let english = english();
        let pairs: Vec<Pair> = pairs
            .iter()
            .map(|(es, en)| Pair {
                es: es.to_string(),
                en: en.to_string(),
                ..Pair::default()
            })
            .collect();
        let jsonl: Vec<String> = lines.iter().map(|l| l.replace('\n', "")).collect();
        let wanted: HashSet<String> = [word.to_string()].into();
        details(
            jsonl.join("\n").as_bytes(),
            &wanted,
            &index(lines),
            &parse_overrides(glosses).unwrap(),
            &Evidence::new(&pairs, &english),
        )
        .lemmas
        .remove(word)
    }

    #[test]
    fn every_sense_of_a_word_written_by_hand_is_there_to_hold_it_against() {
        let lines = [
            // left out of what a card says, and not of what the word means
            r#"{"word":"pila","pos":"noun","lang_code":"es","senses":[{"glosses":["pile"]},{"glosses":["battery"],"tags":["slang"]}]}"#,
            r#"{"word":"pila","pos":"name","lang_code":"es","senses":[{"glosses":["a surname"]}]}"#,
            r#"{"word":"pila","pos":"noun","lang_code":"it","senses":[{"glosses":["pylon"]}]}"#,
            r#"{"word":"pilas","pos":"noun","lang_code":"es","senses":[{"glosses":["plural of pila"],"form_of":[{"word":"pila"}]}]}"#,
            r#"{"word":"cagar","pos":"verb","lang_code":"es","senses":[{"glosses":["to shit"]}]}"#,
            r#"{"word":"suicidarse","pos":"verb","lang_code":"es","senses":[{"glosses":["to kill oneself"]}]}"#,
            r#"{"word":"sol","pos":"noun","lang_code":"es","senses":[{"glosses":["sun"]}]}"#,
        ];
        let by_hand = "pila\tbattery\npilas\tbatteries\ncagarla\tto fuck up\nsuicidar\tto kill\n";
        let english = english();
        let found = details(
            lines.join("\n").as_bytes(),
            &HashSet::new(),
            &index(&lines),
            &parse_overrides(by_hand).unwrap(),
            &Evidence::new(&[], &english),
        );
        let senses =
            |word: &str| -> Vec<&str> { found.senses[word].iter().map(String::as_str).collect() };
        assert_eq!(senses("pila"), ["pile", "battery", "a surname"]);
        assert_eq!(
            senses("pilas"),
            ["plural of pila", "pile", "battery", "a surname"]
        );
        assert_eq!(senses("cagarla"), ["to shit"]);
        assert_eq!(senses("suicidar"), ["to kill oneself"]);
        assert!(!found.senses.contains_key("sol"), "nobody wrote that one");
    }

    fn freq(counts: &[(&str, u64)]) -> Vec<(String, u64)> {
        counts.iter().map(|(f, c)| (f.to_string(), *c)).collect()
    }

    #[test]
    fn a_sense_that_names_spain_is_not_regional() {
        let patata = [
            r#"{"word":"patata","pos":"noun","lang_code":"es","senses":[{"glosses":["potato"],"tags":["Philippines","Spain","feminine"]},{"glosses":["piece of rubbish"],"tags":["colloquial","feminine"]}]}"#,
        ];
        assert_eq!(
            defined("patata", &patata).unwrap().1,
            "potato; piece of rubbish"
        );
        // a sense used only outside Spain still gives way to a plainer one
        let carro = [
            r#"{"word":"carro","pos":"noun","lang_code":"es","senses":[{"glosses":["car"],"tags":["Mexico"]},{"glosses":["cart"]}]}"#,
        ];
        assert_eq!(defined("carro", &carro).unwrap().1, "cart");
        // Spain doesn't excuse a sense that is also archaic, and a dialect
        // label alone is still regional
        let idx = index(&[
            r#"{"word":"zumo","pos":"noun","lang_code":"es","senses":[{"glosses":["juice"],"tags":["Equatorial-Guinea","Spain"]}]}"#,
            r#"{"word":"mancebo","pos":"noun","lang_code":"es","senses":[{"glosses":["youth"],"tags":["Spain","archaic"]}]}"#,
            r#"{"word":"guagua","pos":"noun","lang_code":"es","senses":[{"glosses":["bus"],"tags":["Canary-Islands"]}]}"#,
        ]);
        assert!(idx.mainstream("zumo"));
        assert!(!idx.mainstream("mancebo"));
        assert!(!idx.mainstream("guagua"));
        assert_eq!(idx.region("guagua"), Some("latam"));
    }

    #[test]
    fn a_cognate_is_its_own_translation_when_it_is_the_first_meaning() {
        let both = |pos: &str, gloss: &str| Some((pos.to_string(), gloss.to_string()));
        let casino = [
            r#"{"word":"casino","pos":"noun","senses":[{"glosses":["casino"]},{"glosses":["cafeteria, canteen"],"tags":["Chile"]}]}"#,
        ];
        assert_eq!(defined("casino", &casino), both("noun", "casino"));
        let nuclear = [
            r#"{"word":"nuclear","pos":"adj","senses":[{"glosses":["nuclear"]}]}"#,
            r#"{"word":"nuclear","pos":"verb","senses":[{"glosses":["to join up"]}]}"#,
        ];
        assert_eq!(defined("nuclear", &nuclear), both("adj", "nuclear"));
        let bravo = [r#"{"word":"bravo","pos":"intj","senses":[{"glosses":["bravo!"]}]}"#];
        assert_eq!(defined("bravo", &bravo), both("intj", "bravo!"));
        // a later sense that restates the word is a borrowed technical term
        let mesa = [
            r#"{"word":"mesa","pos":"noun","senses":[{"glosses":["table"]},{"glosses":["mesa"]},{"glosses":["desk"]}]}"#,
        ];
        assert_eq!(defined("mesa", &mesa), both("noun", "table; desk"));
        // "Romance" the language family is a name, not the word itself
        let romance = [
            r#"{"word":"romance","pos":"adj","senses":[{"glosses":["Romance"]}]}"#,
            r#"{"word":"romance","pos":"noun","senses":[{"glosses":["romance, love affair"]}]}"#,
        ];
        assert_eq!(
            defined("romance", &romance),
            both("noun", "romance, love affair")
        );
    }

    #[test]
    fn a_word_whose_only_sense_is_a_cognate_reaches_the_list() {
        let idea = detail(
            "idea",
            &[r#"{"word":"idea","pos":"noun","lang_code":"es","senses":[{"glosses":["idea"]}]}"#],
        );
        assert_eq!(idea.map(|l| l.gloss), Some("idea".to_string()));
    }

    #[test]
    fn feminine_and_clipped_nouns_take_the_meaning_they_point_to() {
        let moto = [
            r#"{"word":"moto","pos":"noun","senses":[{"glosses":["clipping of motocicleta; motorcycle"],"tags":["alt-of","clipping","feminine"],"alt_of":[{"word":"motocicleta"}]}]}"#,
            r#"{"word":"moto","pos":"noun","senses":[{"glosses":["milestone"]}]}"#,
        ];
        assert_eq!(defined("moto", &moto).unwrap().1, "motorcycle");
        let maestra = [
            r#"{"word":"maestra","pos":"noun","senses":[{"glosses":["female equivalent of maestro (“teacher”)"],"tags":["feminine","form-of"],"form_of":[{"word":"maestro"}]}]}"#,
            r#"{"word":"maestra","pos":"noun","senses":[{"glosses":["queen bee"]}]}"#,
        ];
        assert_eq!(defined("maestra", &maestra).unwrap().1, "teacher");
        // an entry with a meaning of its own keeps to it
        let prima = [
            r#"{"word":"prima","pos":"noun","senses":[{"glosses":["female equivalent of primo (“cousin”)"],"tags":["feminine","form-of"],"form_of":[{"word":"primo"}]},{"glosses":["bonus"]}]}"#,
        ];
        assert_eq!(defined("prima", &prima).unwrap().1, "bonus");
        // not verbs: a participle's quoted meaning is not a word to teach
        let alabado = [
            r#"{"word":"alabado","pos":"verb","senses":[{"glosses":["past participle of alabar (“praised”)"],"tags":["form-of","participle","past"],"form_of":[{"word":"alabar"}]}]}"#,
        ];
        assert_eq!(defined("alabado", &alabado), None);
        // and not slang
        let jefa = [
            r#"{"word":"jefa","pos":"noun","senses":[{"glosses":["female equivalent of jefe (“old man”)"],"tags":["feminine","form-of","slang"],"form_of":[{"word":"jefe"}]}]}"#,
        ];
        assert_eq!(defined("jefa", &jefa), None);
    }

    const CHILE: &str = r#"{"word":"chilito","pos":"noun","lang_code":"es","senses":[{"glosses":["chili pepper"],"tags":["Mexico"]},{"glosses":["penis"],"tags":["Mexico","vulgar"]}]}"#;

    #[test]
    fn vulgar_when_the_meaning_we_would_teach_is_vulgar() {
        // nothing plainer than a regional sense, so the vulgar one is taught too
        let chilito = detail("chilito", &[CHILE]).unwrap();
        assert_eq!(chilito.gloss, "chili pepper; penis");
        assert_eq!(chilito.register, Some("vulgar"));
        // one vulgar sense among plain ones is never shown, so it flags nothing
        let madre = detail(
            "madre",
            &[
                r#"{"word":"madre","pos":"noun","lang_code":"es","senses":[{"glosses":["mother"]},{"glosses":["a hell of a lot"],"tags":["Mexico","vulgar"]}]}"#,
            ],
        )
        .unwrap();
        assert_eq!((madre.gloss.as_str(), madre.register), ("mother", None));
        // a curated gloss is what gets taught, whatever Wiktionary leads with
        let curated = curated_detail("chilito", &[CHILE], "chilito\tchili pepper").unwrap();
        assert_eq!(curated.register, None);
    }

    #[test]
    fn listed_vulgar_words_are_flagged_whatever_their_other_senses() {
        let follar = detail(
            "follar",
            &[
                r#"{"word":"follar","pos":"verb","lang_code":"es","senses":[{"glosses":["to fuck"],"tags":["Spain","vulgar"]},{"glosses":["to compose in sheets"]},{"glosses":["to fart noiselessly"],"tags":["pronominal"]}]}"#,
            ],
        )
        .unwrap();
        assert_eq!(follar.register, Some("vulgar"));
    }

    #[test]
    fn what_curation_says_of_a_word_goes_before_its_labels_and_its_meaning() {
        let register = |word: &str, senses: &str| {
            let entry =
                format!(r#"{{"word":"{word}","pos":"noun","lang_code":"es","senses":[{senses}]}}"#);
            detail(word, &[&entry]).unwrap().register
        };
        // rude, whatever its label
        let vulgar = r#"{"glosses":["ass"],"tags":["vulgar"]}"#;
        assert_eq!(register("culo", vulgar), None);
        assert_eq!(register("nalgada", vulgar), Some("vulgar"));
        // an insult for what somebody is
        let plain = r#"{"glosses":["ladybug"]}"#;
        assert_eq!(register("marica", plain), Some("slur"));
        assert_eq!(register("mariquita", plain), None);
        // rude by its meaning alone, which Wiktionary calls colloquial
        let colloquial = r#"{"glosses":["penis"],"tags":["colloquial"]}"#;
        assert_eq!(register("nabo", colloquial), Some("vulgar"));
        let doctor = r#"{"glosses":["penis"]}"#;
        assert_eq!(register("pene", doctor), None);
    }

    #[test]
    fn a_phrase_is_for_the_adult_sessions_when_it_has_no_plainer_meaning() {
        let read = |senses: &str| {
            let entry = format!(
                r#"{{"word":"hacer eso","pos":"verb","lang_code":"es","senses":[{senses}]}}"#
            );
            phrase(&serde_json::from_str(&entry).unwrap()).map(|p| (p.gloss, p.adult))
        };
        let rude = r#"{"glosses":["to jerk off"],"tags":["vulgar"]}"#;
        let plain = r#"{"glosses":["to do that"]}"#;
        assert_eq!(read(rude), Some(("to jerk off".into(), true)));
        let both = format!("{rude},{plain}");
        assert_eq!(read(&both), Some(("to do that".into(), false)));
        // rude, and not said in Spain or no longer
        for tag in ["Mexico", "dated"] {
            let far = rude.replace("\"vulgar\"", &format!("\"vulgar\",\"{tag}\""));
            assert_eq!(read(&far), None);
        }
    }

    #[test]
    fn excluded_forms_count_for_nothing_and_never_become_words() {
        // "lindar" is listed for the sake of "lindo", "charles" as a name
        let idx = index(&[
            r#"{"word":"lindo","pos":"adj","lang_code":"es","senses":[{"glosses":["pretty"],"tags":["Latin-America","dated"]}]}"#,
            r#"{"word":"lindo","pos":"verb","lang_code":"es","senses":[{"glosses":["first-person singular present indicative of lindar"],"tags":["form-of"],"form_of":[{"word":"lindar"}]}]}"#,
            r#"{"word":"lindar","pos":"verb","lang_code":"es","senses":[{"glosses":["to abut"]}]}"#,
            r#"{"word":"charles","pos":"verb","lang_code":"es","senses":[{"glosses":["second-person singular present subjunctive of charlar"],"tags":["form-of"],"form_of":[{"word":"charlar"}]}]}"#,
            r#"{"word":"charlar","pos":"verb","lang_code":"es","senses":[{"glosses":["to chat"]}]}"#,
        ]);
        assert_eq!(
            idx.rank(&freq(&[("lindo", 100), ("charles", 50), ("charlar", 3)])),
            [("lindo".to_string(), 100.0), ("charlar".to_string(), 3.0)]
        );
        // an excluded lemma takes no share of a form it has in common
        let idx = index(&[
            r#"{"word":"duele","pos":"verb","lang_code":"es","senses":[{"glosses":["third-person singular present indicative of doler"],"tags":["form-of"],"form_of":[{"word":"doler"}]},{"glosses":["third-person singular present indicative of dolar"],"tags":["form-of"],"form_of":[{"word":"dolar"}]}]}"#,
            r#"{"word":"doler","pos":"verb","lang_code":"es","senses":[{"glosses":["to hurt"]}]}"#,
            r#"{"word":"dolar","pos":"verb","lang_code":"es","senses":[{"glosses":["to hew"]}]}"#,
        ]);
        assert_eq!(
            idx.rank(&freq(&[("duele", 10), ("dolar", 4)])),
            [("doler".to_string(), 10.0)]
        );
    }

    #[test]
    fn excluded_forms_are_no_form_of_any_word() {
        let forms = |l: &Lemma| -> Vec<String> { l.forms.iter().map(|(f, _)| f.clone()).collect() };
        // "china" is the country far more often than the feminine of chino
        let chino = detail(
            "chino",
            &[
                r#"{"word":"chino","pos":"adj","lang_code":"es","senses":[{"glosses":["Chinese"]}],"forms":[{"form":"china","tags":["feminine"]},{"form":"chinos","tags":["masculine","plural"]},{"form":"chinas","tags":["feminine","plural"]}]}"#,
            ],
        )
        .unwrap();
        assert_eq!(forms(&chino), ["chinas", "chino", "chinos"]);
        // "charles" is a name, and a cell of charlar's table as well as a
        // form pass 1 saw; "charlan" is only the latter and stays
        let charlar = detail(
            "charlar",
            &[
                r#"{"word":"charlar","pos":"verb","lang_code":"es","senses":[{"glosses":["to chat"]}],"forms":[
                    {"form":"charlo","tags":["first-person","indicative","present","singular"],"source":"conjugation"},
                    {"form":"charles","tags":["informal","present","second-person","singular","subjunctive"],"source":"conjugation"}]}"#,
                r#"{"word":"charles","pos":"verb","lang_code":"es","senses":[{"glosses":["second-person singular present subjunctive of charlar"],"tags":["form-of"],"form_of":[{"word":"charlar"}]}]}"#,
                r#"{"word":"charlan","pos":"verb","lang_code":"es","senses":[{"glosses":["third-person plural present indicative of charlar"],"tags":["form-of"],"form_of":[{"word":"charlar"}]}]}"#,
            ],
        )
        .unwrap();
        assert_eq!(forms(&charlar), ["charlan", "charlar", "charlo"]);
        // the table itself is whole: "que no charles" is still drilled
        assert!(charlar
            .conjugations
            .iter()
            .any(|c| c.form == "charles" && c.tense == "subjuntivo presente" && c.person == "tú"));
    }

    const IR: &str =
        r#"{"word":"ir","pos":"verb","lang_code":"es","senses":[{"glosses":["to go"]}]}"#;

    #[test]
    fn a_form_listed_as_its_own_word_beats_the_core_verbs() {
        let fuera = [
            r#"{"word":"fuera","pos":"adv","lang_code":"es","senses":[{"glosses":["outside"]},{"glosses":["out"]}]}"#,
            r#"{"word":"fuera","pos":"verb","lang_code":"es","senses":[{"glosses":["first/third-person singular imperfect subjunctive of ser"],"tags":["form-of"],"form_of":[{"word":"ser"}]},{"glosses":["first/third-person singular imperfect subjunctive of ir"],"tags":["form-of"],"form_of":[{"word":"ir"}]}]}"#,
            SER,
            IR,
        ];
        let r = index(&fuera).rank(&freq(&[("fuera", 100), ("ser", 10), ("ir", 10)]));
        assert_eq!(r[0], ("fuera".to_string(), 100.0));
        assert_eq!(r.len(), 3);
        // and its verb senses add nothing to what it means
        let l = detail("fuera", &fuera).unwrap();
        assert_eq!((l.pos.as_str(), l.gloss.as_str()), ("adv", "outside; out"));
    }

    #[test]
    fn words_wiktionary_mislabels_as_latin_american_are_general() {
        let idx = index(&[
            r#"{"word":"herir","pos":"verb","lang_code":"es","senses":[{"glosses":["to hurt, to wound"],"tags":["Latin-America","colloquial","transitive"]},{"glosses":["to offend"],"tags":["Latin-America","colloquial","transitive"]}]}"#,
            r#"{"word":"computadora","pos":"noun","lang_code":"es","senses":[{"glosses":["computer"],"tags":["Latin-America"]}]}"#,
        ]);
        assert_eq!(idx.region("herir"), None);
        assert!(idx.mainstream("herir"));
        assert_eq!(idx.region("computadora"), Some("latam"));
        assert!(!idx.mainstream("computadora"));
    }

    #[test]
    fn only_verbs_carry_conjugation_tables() {
        // "militar" is first of all an adjective; its verb homograph has a table
        let militar = detail(
            "militar",
            &[
                r#"{"word":"militar","pos":"adj","lang_code":"es","senses":[{"glosses":["military"]}],"forms":[{"form":"militares","tags":["plural"]}]}"#,
                &TENER.replace(r#""word":"tener""#, r#""word":"militar""#),
            ],
        )
        .unwrap();
        assert_eq!(militar.pos, "adj");
        assert!(militar.conjugations.is_empty());
        assert!(
            militar
                .forms
                .iter()
                .all(|(_, tag)| !tag.contains('|') && tag != "participio"),
            "{:?}",
            militar.forms
        );
        assert!(militar
            .forms
            .contains(&("militares".into(), "plural".into())));
        // "placer" is first a verb in Wiktionary, but curated as the noun
        let placer = [
            &TENER.replace(r#""word":"tener""#, r#""word":"placer""#),
            r#"{"word":"placer","pos":"noun","lang_code":"es","senses":[{"glosses":["pleasure"]}],"forms":[{"form":"placeres","tags":["plural"]}]}"#,
        ];
        assert!(!detail("placer", &placer).unwrap().conjugations.is_empty());
        let noun = curated_detail("placer", &placer, "placer\tpleasure\tnoun").unwrap();
        assert_eq!(
            (noun.pos.as_str(), noun.gloss.as_str()),
            ("noun", "pleasure")
        );
        assert!(noun.conjugations.is_empty());
        assert!(noun.forms.contains(&("placeres".into(), "plural".into())));
    }

    #[test]
    fn curated_part_of_speech_wins() {
        let veces = [
            r#"{"word":"veces","pos":"prep","lang_code":"es","senses":[{"glosses":["by, times"]}]}"#,
            r#"{"word":"veces","pos":"noun","lang_code":"es","senses":[{"glosses":["plural of vez"],"tags":["form-of","plural"],"form_of":[{"word":"vez"}]}]}"#,
        ];
        let l = curated_detail("veces", &veces, "veces\ttimes (plural of vez)\tnoun").unwrap();
        assert_eq!(
            (l.pos.as_str(), l.gloss.as_str()),
            ("noun", "times (plural of vez)")
        );
        // without the column, the part of speech is still Wiktionary's
        let l = curated_detail("veces", &veces, "veces\ttimes (plural of vez)").unwrap();
        assert_eq!(
            (l.pos.as_str(), l.gloss.as_str()),
            ("prep", "times (plural of vez)")
        );
    }

    #[test]
    fn override_file_errors_name_the_line() {
        let ok = parse_overrides("# comment\n\na\tto\ngato\tcat, tomcat\tnoun\n").unwrap();
        assert_eq!(ok.len(), 2);
        assert_eq!(
            ok["a"],
            Override {
                gloss: "to".into(),
                pos: None
            }
        );
        assert_eq!(
            ok["gato"],
            Override {
                gloss: "cat, tomcat".into(),
                pos: Some("noun".into())
            }
        );
        for (bad, why) in [
            ("gato\tcat\tnoon", "unknown part of speech"),
            ("gato\tcat\t", "unknown part of speech"),
            ("gato\tcat\tnoun\tx", "expected"),
            ("gato cat", "expected"),
            ("gato\t", "empty lemma or gloss"),
            ("gato\t \tnoun", "empty lemma or gloss"),
            ("\tcat", "empty lemma or gloss"),
            ("gato\tcat\ngato\ttomcat", "lemma listed twice"),
            // an excluded form can never be a word, so a gloss for it is a mistake
            ("dolar\tdollar", "exclude.txt"),
        ] {
            let text = format!("# header\nperro\tdog\n{bad}\n");
            let err = parse_overrides(&text).expect_err(bad);
            let line = 2 + bad.lines().count();
            assert!(
                err.starts_with(&format!("line {line}: ")) && err.contains(why),
                "{bad:?}: {err}"
            );
        }
    }

    #[test]
    fn curation_files_agree() {
        let glosses = parse_overrides(include_str!("../curation/glosses.tsv")).unwrap();
        let lists = [
            ("lemmas.txt", &LEMMAS),
            ("inflections.txt", &INFLECTIONS),
            ("not_regional.txt", &NOT_REGIONAL),
            ("exclude.txt", &EXCLUDE),
            ("uncounted.txt", &UNCOUNTED),
        ];
        for (file, list) in lists {
            assert!(!list.words().is_empty(), "{file} is empty");
            for word in list.words() {
                // lowercase letters only: catches typos and stray spaces
                assert!(is_word(word), "{file}: {word:?} is not a word");
                // an excluded form is never a word, so no other list can want it
                assert!(
                    file == "exclude.txt" || !excluded(word),
                    "{word} is in exclude.txt and {file}"
                );
            }
            // an entry listed twice is a slip of the hand
            let entries = list
                .text
                .lines()
                .filter(|l| !l.starts_with('#'))
                .flat_map(str::split_whitespace)
                .count();
            assert_eq!(entries, list.words().len(), "{file} lists a word twice");
        }
        for word in curated_registers().keys() {
            assert!(is_word(word), "registers.tsv: {word:?} is not a word");
            assert!(
                !excluded(word),
                "{word} is in exclude.txt and registers.tsv"
            );
        }
        for (word, curated) in &glosses {
            assert!(is_word(word), "glosses.tsv: {word:?} is not a word");
            // the length `join_glosses` keeps to: it has to fit an answer button
            assert!(
                curated.gloss.chars().count() <= 48,
                "glosses.tsv: the gloss of {word} is too long"
            );
        }
        // a slip in one of these files is a panic with the line
        assert!(!spellings().is_empty());
        for (entry, common) in spellings() {
            assert!(
                is_word(common) && !excluded(common),
                "spellings.tsv: {common}"
            );
            assert!(
                entry != common,
                "spellings.tsv: {common} is its own spelling"
            );
        }
        assert_eq!(curated_gender("color").unwrap().gender, ("m", false));
        assert_eq!(curated_gender("app").unwrap().article, Some("la"));
        assert!(without_article("enero") && !without_article("app") && !without_article("casa"));
        // a word can't be both its own entry and credited to what it inflects
        for word in LEMMAS.words() {
            assert!(!prefer_inflection(word), "{word} is in both lists");
        }
        // nor part of another and something by itself
        for (word, whole) in merged() {
            assert!(
                !merged().contains_key(whole),
                "merged.tsv: {whole} is merged too"
            );
            assert!(
                !excluded(word) && !excluded(whole),
                "{word}: merged.tsv and exclude.txt"
            );
            assert!(
                !(prefer_inflection(word) || keep_as_word(word) || wanted(word)),
                "{word} is in merged.tsv and in inflections.txt, lemmas.txt or wanted.txt"
            );
            for (file, words) in curated_words() {
                assert!(!words.contains(word), "{word} is in merged.tsv and {file}");
            }
        }
        for word in homographs().keys() {
            assert!(
                !prefer_inflection(word),
                "{word}: homographs.tsv and inflections.txt"
            );
        }
        assert_eq!(curated_cell("haber", "imperativo", "tú"), Cell::None);
    }

    const SAPO: &str = r#"{"word":"sapo","pos":"noun","lang_code":"es","senses":[{"glosses":["snitch, informer"]},{"glosses":["toad"]},{"glosses":["wart"]}],"forms":[{"form":"sapos","tags":["plural"]}]}"#;

    #[test]
    fn translations_choose_what_a_word_mostly_means() {
        // the dictionary's order, with nothing to go by
        let as_listed = detail("sapo", &[SAPO]).unwrap();
        assert_eq!(as_listed.gloss, "snitch, informer; toad; wart");
        // three sentences say toad, two of them of its plural, and none snitch
        let toads = [
            ("Los sapos cantan.", "The toads are singing."),
            ("El sapo salta.", "The toad jumps."),
            ("Vi dos sapos.", "I saw two toads."),
        ];
        let told_so = told("sapo", &[SAPO], "", &toads).unwrap();
        assert_eq!(told_so.gloss, "toad; snitch, informer; wart");
        // two could be chance
        assert_eq!(
            told("sapo", &[SAPO], "", &toads[..2]).unwrap().gloss,
            as_listed.gloss
        );
        // what a person wrote stays
        let curated = told("sapo", &[SAPO], "sapo\ttattletale", &toads).unwrap();
        assert_eq!(curated.gloss, "tattletale");
        // after many sentences, a sense that none has is not worth teaching
        let many: Vec<(&str, &str)> = toads.iter().copied().cycle().take(MANY).collect();
        assert_eq!(told("sapo", &[SAPO], "", &many).unwrap().gloss, "toad");
    }

    #[test]
    fn translations_choose_between_entries_too() {
        const GENERADOR: [&str; 2] = [
            r#"{"word":"generador","pos":"adj","lang_code":"es","senses":[{"glosses":["generating"]}],"forms":[{"form":"generadora","tags":["feminine"]}]}"#,
            r#"{"word":"generador","pos":"noun","lang_code":"es","head_templates":[{"name":"es-noun","args":{"1":"m"}}],"senses":[{"glosses":["generator"]}],"forms":[{"form":"generadores","tags":["plural"]}]}"#,
        ];
        let sentences = [("El generador no funciona.", "The generator doesn't work.")];
        let (three, one) = (sentences.repeat(3), sentences);
        let of = |pairs: &[(&str, &str)]| {
            let lemma = told("generador", &GENERADOR, "", pairs).unwrap();
            (lemma.pos, lemma.gloss, lemma.article)
        };
        assert_eq!(of(&one), ("adj".into(), "generating".into(), None));
        assert_eq!(of(&three), ("noun".into(), "generator".into(), Some("el")));
    }

    #[test]
    fn a_word_written_like_a_form_of_a_verb_shares_its_count() {
        // "vela" is a candle nine times in ten, and never went to ver alone
        let idx = index(&[
            r#"{"word":"vela","pos":"noun","lang_code":"es","senses":[{"glosses":["candle"]}]}"#,
            r#"{"word":"vela","pos":"verb","lang_code":"es","senses":[{"glosses":["second-person singular imperative of ver combined with la"],"tags":["form-of"],"form_of":[{"word":"ver"}]}]}"#,
            r#"{"word":"ver","pos":"verb","lang_code":"es","senses":[{"glosses":["to see"]}]}"#,
        ]);
        let ranks = idx.rank(&[("vela".to_string(), 100)]);
        let ranks: Vec<(&str, f64)> = ranks.iter().map(|(w, n)| (w.as_str(), n.round())).collect();
        assert_eq!(ranks, [("vela", 90.0), ("ver", 10.0)]);
        assert!(mostly_another("era") && !mostly_another("vela") && !mostly_another("casa"));
    }

    #[test]
    fn a_merged_word_counts_for_the_one_it_is_part_of() {
        // "éste" is how "este" was written until 2010
        let idx = index(&[
            r#"{"word":"éste","pos":"pron","lang_code":"es","senses":[{"glosses":["this one"]}]}"#,
            r#"{"word":"este","pos":"det","lang_code":"es","senses":[{"glosses":["this"]}]}"#,
        ]);
        let ranks = idx.rank(&[("éste".to_string(), 30), ("este".to_string(), 70)]);
        assert_eq!(ranks, [("este".to_string(), 100.0)]);
    }

    #[test]
    fn a_wanted_word_is_in_the_list_though_nobody_counted_it() {
        let idx = index(&[
            CASA_NOUN,
            r#"{"word":"gazpacho","pos":"noun","lang_code":"es","senses":[{"glosses":["gazpacho"]}]}"#,
        ]);
        assert_eq!(ranked(&idx, &[("casa", 100)]), ["casa", "gazpacho"]);
        // and a build without one of them stops
        assert!(none_missing(&[]).unwrap_err().contains("gazpacho"));
    }

    #[test]
    fn what_spain_does_not_say_is_marked_though_the_dictionary_does_not() {
        const NEVERA: &str = r#"{"word":"heladera","pos":"noun","lang_code":"es","head_templates":[{"name":"es-noun","args":{"1":"f"}}],"senses":[{"glosses":["fridge"]}]}"#;
        assert_eq!(index(&[NEVERA]).region("heladera"), Some("latam"));
        assert_eq!(index(&[CASA_NOUN]).region("casa"), None);
    }

    #[test]
    fn a_label_on_a_rare_gender_is_none_on_the_meaning() {
        // "m,f<l:nonstandard,uncommon>": the feminine is uncommon, "fin" isn't
        let fin = r#"{"word":"fin","pos":"noun","lang_code":"es","head_templates":[{"name":"es-noun","args":{"1":"m,f<l:nonstandard,uncommon>"}}],"senses":[{"glosses":["end"],"tags":["masculine","nonstandard","uncommon"]},{"glosses":["purpose"],"tags":["masculine","nonstandard","uncommon"]}]}"#;
        let fin = detail("fin", &[fin]).unwrap();
        assert_eq!(
            (fin.gloss.as_str(), fin.article),
            ("end; purpose", Some("el"))
        );
    }

    #[test]
    fn a_meaning_that_needs_se_says_so_and_comes_second() {
        let levantar = r#"{"word":"levantar","pos":"verb","lang_code":"es","senses":[{"glosses":["to get up"],"tags":["reflexive"]},{"glosses":["to lift"],"tags":["transitive"]}]}"#;
        assert_eq!(
            detail("levantar", &[levantar]).unwrap().gloss,
            "to lift; to get up (levantarse)"
        );
        // "to fall" is "intransitive, also pronominal": of both
        let caer = r#"{"word":"caer","pos":"verb","lang_code":"es","senses":[{"glosses":["to fall"],"tags":["intransitive","reflexive"]}]}"#;
        assert_eq!(detail("caer", &[caer]).unwrap().gloss, "to fall");
        // and a verb that is never without it has nothing to say
        let quejarse = r#"{"word":"quejarse","pos":"verb","lang_code":"es","senses":[{"glosses":["to complain"],"tags":["reflexive"]}]}"#;
        assert_eq!(
            detail("quejarse", &[quejarse]).unwrap().gloss,
            "to complain"
        );
    }

    #[test]
    fn a_word_with_one_meaning_gets_the_rest_of_its_wording() {
        let zapateria = r#"{"word":"zapatería","pos":"noun","lang_code":"es","senses":[{"glosses":["factory that makes shoes; shoe shop"]}]}"#;
        assert!(detail("zapatería", &[zapateria])
            .unwrap()
            .gloss
            .ends_with("; shoe shop"));
    }

    #[test]
    fn a_verb_with_se_has_its_forms_without_the_pronoun_too() {
        let quejarse = r#"{"word":"quejarse","pos":"verb","lang_code":"es","senses":[{"glosses":["to complain"]}],"forms":[
            {"form":"me quejo","tags":["first-person","indicative","present","singular"],"source":"conjugation"},
            {"form":"os quejáis","tags":["second-person","indicative","present","plural"],"source":"conjugation"}]}"#;
        let quejarse = detail("quejarse", &[quejarse]).unwrap();
        let cells: Vec<&str> = quejarse
            .conjugations
            .iter()
            .map(|c| c.form.as_str())
            .collect();
        assert_eq!(cells, ["me quejo", "os quejáis"]);
        let forms: Vec<&str> = quejarse
            .forms
            .iter()
            .map(|(form, _)| form.as_str())
            .collect();
        assert_eq!(forms, ["quejarse", "quejo", "quejáis"]);
    }

    #[test]
    fn a_table_has_no_cell_that_nobody_says() {
        let table = |verb: &str, rows: &str| {
            let entry = format!(
                r#"{{"word":"{verb}","pos":"verb","lang_code":"es","senses":[{{"glosses":["to do"]}}],"forms":[{rows}]}}"#
            );
            let cells = detail(verb, &[&entry]).unwrap().conjugations;
            cells.into_iter().map(|c| c.form).collect::<Vec<_>>()
        };
        // curation/conjugations.tsv takes out "habe"
        let haber = r#"{"form":"habe","tags":["second-person","imperative","singular"],"source":"conjugation"},
            {"form":"habré","tags":["first-person","indicative","future","singular"],"source":"conjugation"}"#;
        assert_eq!(table("haber", haber), ["habré"]);
        // and a dash in the dictionary's own table does, whatever follows it
        let llover = r#"{"form":"-","tags":["first-person","indicative","present","singular"],"source":"conjugation"},
            {"form":"lluevo","tags":["first-person","indicative","present","singular"],"source":"conjugation"},
            {"form":"llueve","tags":["third-person","indicative","present","singular"],"source":"conjugation"}"#;
        assert_eq!(table("llover", llover), ["llueve"]);
    }

    #[test]
    fn the_table_is_that_of_the_verb_on_the_card() {
        // "aterrar" is to terrify ("aterro"), and to bring down ("atierro")
        let entry = |gloss: &str, form: &str| {
            format!(
                r#"{{"word":"aterrar","pos":"verb","lang_code":"es","senses":[{{"glosses":["{gloss}"],"tags":["{}"]}}],"forms":[{{"form":"{form}","tags":["first-person","indicative","present","singular"],"source":"conjugation"}}]}}"#,
                if form == "atierro" {
                    "archaic"
                } else {
                    "transitive"
                }
            )
        };
        let (down, terrify) = (
            entry("to bring down", "atierro"),
            entry("to terrify", "aterro"),
        );
        let aterrar = detail("aterrar", &[&down, &terrify]).unwrap();
        assert_eq!(aterrar.gloss, "to terrify");
        assert_eq!(aterrar.conjugations[0].form, "aterro");
    }

    #[test]
    fn a_form_counts_for_no_other_way_to_write_a_rare_word() {
        // "vezar" is another spelling of avezar, which nobody says (here it is
        // "abezar": the real one is in uncounted.txt too)
        let idx = index(&[
            r#"{"word":"vez","pos":"noun","lang_code":"es","senses":[{"glosses":["time"]}]}"#,
            r#"{"word":"vezar","pos":"verb","lang_code":"es","senses":[{"glosses":["alternative form of abezar"],"tags":["alt-of","alternative"],"alt_of":[{"word":"abezar"}]}]}"#,
            r#"{"word":"abezar","pos":"verb","lang_code":"es","senses":[{"glosses":["to accustom"]}]}"#,
            r#"{"word":"veces","pos":"noun","lang_code":"es","senses":[{"glosses":["plural of vez"],"tags":["form-of","plural"],"form_of":[{"word":"vez"}]}]}"#,
            r#"{"word":"veces","pos":"verb","lang_code":"es","senses":[{"glosses":["second-person singular present subjunctive of vezar"],"tags":["form-of"],"form_of":[{"word":"vezar"}]}]}"#,
        ]);
        assert_eq!(ranked(&idx, &[("veces", 100)]), ["vez"]);
    }

    #[test]
    fn a_pair_of_words_that_are_no_synonyms_is_listed_once() {
        assert!(not_synonyms(include_str!("../curation/bad_synonyms.tsv")).is_ok());
        assert!(not_synonyms("pegar\tinflar\nalto\tbajo")
            .unwrap()
            .contains(&("alto", "bajo")));
        for twice in ["a\tb\na\tb", "a\tb\nb\ta"] {
            assert!(not_synonyms(twice).unwrap_err().contains("twice"));
        }
    }

    #[test]
    fn a_noun_has_its_gender_and_the_article_to_learn_it_with() {
        let noun = |word: &str, code: &str, ipa: &str| {
            let entry = format!(
                r#"{{"word":"{word}","pos":"noun","lang_code":"es","head_templates":[{{"name":"es-noun","args":{{"1":"{code}"}}}}],"senses":[{{"glosses":["thing"]}}],
                   "sounds":[{{"ipa":"/x/","tags":["Latin-America"]}},{{"ipa":"[phonetic]"}},{{"ipa":"{ipa}"}},{{"ipa":"/later/"}}]}}"#
            );
            let l = detail(word, &[&entry]).unwrap();
            (l.gender.unwrap(), l.article.unwrap(), l.ipa.unwrap())
        };
        let has = |gender, article, ipa: &'static str| (gender, article, ipa.to_string());
        assert_eq!(noun("libro", "m", "/ˈlibɾo/"), has("m", "el", "/ˈlibɾo/"));
        assert_eq!(noun("casa", "f", "/ˈkasa/"), has("f", "la", "/ˈkasa/"));
        // feminine, and said with "el" for its stressed a
        assert_eq!(noun("agua", "f", "/ˈaɡwa/"), has("f", "el", "/ˈaɡwa/"));
        assert_eq!(noun("abeja", "f", "/aˈbexa/"), has("f", "la", "/aˈbexa/"));
        assert_eq!(
            noun("gafas", "f-p", "/ˈɡafas/"),
            has("f", "las", "/ˈɡafas/")
        );
        assert_eq!(
            noun("estudiante", "mfbysense", "/estuˈdjante/"),
            has("mf", "el/la", "/estuˈdjante/")
        );
        // the usual one of two; and the curation's word against the dictionary's
        assert_eq!(noun("sartenazo", "m,f<q:less common>", "/x/").0, "m");
        assert_eq!(noun("color", "f", "/koˈloɾ/").1, "el");
        // Spain's own, where every one of them has a label
        let gracias = r#"{"word":"gracias","pos":"intj","lang_code":"es","senses":[{"glosses":["thanks"]}],"sounds":[
            {"ipa":"/ˈɡɾasjas/ [ˈɡɾa.sjas]","tags":["Latin-America"]},{"ipa":"/ˈɡɾaθjas/ [ˈɡɾa.θjas]","note":"Spain, Equatorial Guinea"}]}"#;
        assert_eq!(
            detail("gracias", &[gracias]).unwrap().ipa.unwrap(),
            "/ˈɡɾaθjas/"
        );
        // only nouns have an article
        assert_eq!(detail("casar", &[CASAR]).unwrap().article, None);
    }

    #[test]
    fn another_spelling_counts_for_the_word_it_spells() {
        const QUIZA: &str =
            r#"{"word":"quizá","pos":"adv","lang_code":"es","senses":[{"glosses":["maybe"]}]}"#;
        const QUIZAS: &str = r#"{"word":"quizás","pos":"adv","lang_code":"es","senses":[{"glosses":["alternative form of quizá"],"tags":["alt-of","alternative"],"alt_of":[{"word":"quizá"}]}]}"#;
        let idx = index(&[QUIZA, QUIZAS]);
        assert_eq!(
            idx.rank(&freq(&[("quizás", 90), ("quizá", 10)])),
            [("quizá".to_string(), 100.0)]
        );
        // unless it is a word of its own too
        let idx = index(&[
            QUIZA,
            QUIZAS,
            r#"{"word":"quizás","pos":"noun","lang_code":"es","senses":[{"glosses":["perhapses"]}]}"#,
        ]);
        assert_eq!(
            ranked(&idx, &[("quizás", 90), ("quizá", 10)]),
            ["quizás", "quizá"]
        );
    }

    #[test]
    fn an_uncounted_word_comes_last_with_all_its_forms() {
        // "mas" is in uncounted.txt: nearly always a hasty "más"
        let idx = index(&[
            r#"{"word":"mas","pos":"conj","lang_code":"es","senses":[{"glosses":["but"]}]}"#,
            CASAR,
        ]);
        assert_eq!(
            idx.rank(&freq(&[("mas", 5_000), ("casar", 1)])),
            [("casar".to_string(), 1.0), ("mas".to_string(), 0.0)]
        );
        // and it is there without being in the frequency list at all
        assert_eq!(ranked(&idx, &[("casar", 1)]), ["casar", "mas"]);
    }

    #[test]
    fn synonyms_are_shown_by_the_meaning_they_share() {
        let word = |lemma: &str, gloss: &str, synonyms: &[&str]| Lemma {
            gloss: gloss.to_string(),
            synonyms: synonyms.iter().map(|s| s.to_string()).collect(),
            ..listed(lemma, "verb", &[])
        };
        let mut words = vec![
            word(
                "pasar",
                "to pass; to happen",
                &["ocurrir", "suceder", "inflar", "acaecer"],
            ),
            word("ocurrir", "to happen (to someone)", &[]),
            word("suceder", "to happen", &[]),
            // happens to mean it too, but that isn't what its card says first
            word("inflar", "to inflate; to happen", &[]),
        ];
        let shown =
            |words: &[Lemma], blocked: &HashSet<(&str, &str)>| -> Vec<(i64, Vec<(i64, String)>)> {
                synonyms_of(words, &[1, 2, 3, 4], blocked)
                    .into_iter()
                    .map(|(id, all)| (id, all.into_iter().map(|s| (s.id, s.meaning)).collect()))
                    .collect()
            };
        let happen = |id| (id, "to happen".to_string());
        // both ways round, though only one of the two entries lists the other
        assert_eq!(
            shown(&words, &HashSet::new()),
            [(1, vec![happen(2), happen(3)])]
        );
        words[0].gloss = "to happen; to pass".into();
        assert_eq!(
            shown(&words, &HashSet::new()),
            [
                (1, vec![happen(2), happen(3)]),
                (2, vec![happen(1)]),
                (3, vec![happen(1)]),
                (4, vec![happen(1)])
            ]
        );
        // a pair from bad_synonyms.tsv, in either order; and a vulgar word
        words[2].register = Some("vulgar");
        assert_eq!(
            shown(&words, &[("ocurrir", "pasar"), ("inflar", "pasar")].into()),
            []
        );
    }

    #[test]
    fn phrases_and_example_sentences_are_collected() {
        let lines = [
            r#"{"word":"echar de menos","pos":"verb","lang_code":"es","senses":[{"glosses":["to miss (someone)"],"tags":["Spain"]}]}"#,
            r#"{"word":"cachar la onda","pos":"verb","lang_code":"es","senses":[{"glosses":["to get it"],"tags":["Mexico"]}]}"#,
            r#"{"word":"casa","pos":"noun","lang_code":"es","senses":[{"glosses":["house"],"examples":[
                {"text":"Vivo en una casa.","english":"I live in a house.","type":"example"},
                {"text":"casa de campo","english":"country house","type":"example"},
                {"text":"En una casa de la Mancha.","english":"In a house in La Mancha.","type":"quotation"}]}]}"#,
        ]
        .map(|l| l.replace('\n', ""));
        let english = english();
        let found = details(
            lines.join("\n").as_bytes(),
            &["casa".to_string()].into(),
            &index(&[]),
            &HashMap::new(),
            &Evidence::new(&[], &english),
        );
        let phrases: Vec<&str> = found.phrases.iter().map(|p| p.text.as_str()).collect();
        assert_eq!(phrases, ["echar de menos"]);
        // whole sentences its editors wrote, not bits nor other people's text
        assert_eq!(
            found.examples,
            [(
                "casa".into(),
                "Vivo en una casa.".into(),
                "I live in a house.".into()
            )]
        );
    }

    #[test]
    fn gloss_cleaning() {
        assert_eq!(
            clean_gloss("translated as to like").as_deref(),
            Some("to like")
        );
        assert_eq!(
            clean_gloss("to do, perform, execute, carry out").as_deref(),
            Some("to do, perform, execute")
        );
        assert_eq!(
            clean_gloss("yes, yeah, (used to respond)").as_deref(),
            Some("yes, yeah")
        );
        assert_eq!(
            clean_gloss("from (with the source or provenance of or at)").as_deref(),
            Some("from")
        );
        assert_eq!(
            clean_gloss("of; 's; used after the thing owned").as_deref(),
            Some("of")
        );
        assert_eq!(
            clean_gloss("A reflexive pronoun: oneself, himself").as_deref(),
            Some("oneself, himself")
        );
        assert_eq!(clean_derived("accusative of yo: me").as_deref(), Some("me"));
        assert_eq!(
            clean_derived("apocopic form of mío, my").as_deref(),
            Some("my")
        );
        assert_eq!(
            clean_derived("masculine plural of el (“the”)").as_deref(),
            Some("the")
        );
        assert_eq!(
            clean_derived("neuter singular of ése; that").as_deref(),
            Some("that")
        );
    }

    #[test]
    fn a_gloss_cut_in_the_middle_says_so() {
        // a list is cut after a whole alternative, and that is a gloss
        assert_eq!(
            shorten("to pamper, to indulge, to spoil", 24),
            "to pamper, to indulge"
        );
        // a phrase can't be: it is marked, not passed off as a meaning
        let stone =
            clean_gloss("stone that separates the firebox from the altar in a forge").unwrap();
        assert_eq!(stone, "stone that separates the firebox from…");
        // "of" is no alternative of its own
        let canarian = clean_gloss("of, from or relating to the Canary Islands").unwrap();
        assert_eq!(canarian, "of, from or relating to the Canary…");
        // a word that has a whole sense shows only that
        let glosses = |senses: &[&str]| {
            join_glosses(
                &senses.iter().map(|s| s.to_string()).collect::<Vec<_>>(),
                false,
            )
        };
        assert_eq!(glosses(&["altar", &stone]), "altar");
        assert_eq!(glosses(&[&canarian, "canary"]), "canary");
        // one that has none keeps the cut one, mark and all
        assert_eq!(glosses(&[&stone]), stone);
        assert_eq!(glosses(&[&stone, &canarian]), stone);
    }

    #[test]
    fn joined_glosses_do_not_repeat_themselves() {
        let senses = |s: &[&str]| s.iter().map(|g| g.to_string()).collect::<Vec<_>>();
        assert_eq!(
            join_glosses(&senses(&["and", "plus, and", "well"]), false),
            "and; plus; well"
        );
        assert_eq!(
            join_glosses(&senses(&["father, parent", "father"]), false),
            "father, parent"
        );
        assert_eq!(
            join_glosses(&senses(&["Saturday", "Sabbath, sabbath"]), false),
            "Saturday; Sabbath"
        );
        assert_eq!(
            join_glosses(
                &senses(&["to see, to spot", "to see, to look at, to view"]),
                true
            ),
            "to see, to spot; to look at, to view"
        );
        assert_eq!(
            join_glosses(&senses(&["to hope", "to wait, wait"]), true),
            "to hope; to wait"
        );
        assert_eq!(
            join_glosses(
                &senses(&["to start, begin, to get started", "to begin"]),
                true
            ),
            "to start, begin, to get started"
        );
        // a pronoun's "to you" is not its "you"
        assert_eq!(
            join_glosses(&senses(&["to you, for you", "you", "yourself"]), false),
            "to you, for you; you; yourself"
        );
    }
}
