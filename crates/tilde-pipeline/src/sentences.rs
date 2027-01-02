//! Example sentences: Spanish with its English, linked to the words they contain.

use crate::lexicon::excluded;
use crate::unfit::{Unfit, Verdict};
use std::collections::{HashMap, HashSet};
use std::io::BufRead;
use std::sync::OnceLock;
use tilde_core::srt::strip_accents;

/// Stop picking sentences for a word once it has this many.
const PER_WORD: u32 = 12;
/// How many examples of a word may have the same English, as long as there are
/// others.
const VARIANTS: u32 = 1;
/// Share of a sentence's words that must be in the lexicon, so learners can read it.
const MIN_COVERAGE: f32 = 0.8;

/// The lengths, in characters, the app shows as an example (see
/// `ContentDb::sentences_for_word`). Any other is no use to a word.
pub const SHOWN: std::ops::RangeInclusive<usize> = 15..=140;

/// Where a sentence is from, to credit whoever wrote it.
#[derive(Debug, Clone, PartialEq, Default)]
pub struct Credit {
    /// "tatoeba" or "wiktionary"
    pub source: &'static str,
    /// The sentence's number on Tatoeba, or the entry it illustrates.
    pub reference: String,
    pub author: String,
    /// The same of the English, which on Tatoeba is somebody else's work.
    pub en_reference: String,
    pub en_author: String,
}

#[derive(Debug, Clone, PartialEq, Default)]
pub struct Pair {
    pub es: String,
    pub en: String,
    pub credit: Credit,
    /// Only for the 18+ sessions: see `take_unfit`.
    pub adult: bool,
}

/// The snapshot `sources::tatoeba_pairs` makes: Spanish id, text and author,
/// then the same of the English.
pub fn load_tatoeba(text: impl BufRead) -> Vec<Pair> {
    // "\N" is a sentence nobody has claimed
    let author = |name: &str| name.trim_start_matches("\\N").to_string();
    text.lines()
        .map(|l| l.expect("read the Tatoeba snapshot"))
        .filter_map(|line| match line.split('\t').collect::<Vec<_>>()[..] {
            [id, es, by, en_id, en, en_by] if !es.is_empty() && !en.is_empty() => Some(Pair {
                es: tidy(es),
                en: tidy(en),
                credit: Credit {
                    source: "tatoeba",
                    reference: id.to_string(),
                    author: author(by),
                    en_reference: en_id.to_string(),
                    en_author: author(en_by),
                },
                adult: false,
            }),
            _ => None,
        })
        .collect()
}

/// A sentence without what nobody can see or type (one had a zero-width space
/// in it, so no dictation of it was ever right), and with its full stop.
pub fn tidy(s: &str) -> String {
    let unseen = |c: char| {
        matches!(
            c,
            '\u{200b}'..='\u{200f}' | '\u{2060}' | '\u{feff}' | '\u{ad}'
        )
    };
    let seen: String = s.chars().filter(|c| !unseen(*c)).collect();
    let mut out = seen.split_whitespace().collect::<Vec<_>>().join(" ");
    for mark in [".", ",", "?", "!"] {
        out = out.replace(&format!(" {mark}"), mark);
    }
    if out.ends_with(char::is_alphanumeric) {
        out.push('.');
    }
    out
}

/// Why a pair can't be an example of anything, if it can't: it would teach a
/// mistake. What only a person can tell is in curation/bad_sentences.txt.
pub fn flaw(pair: &Pair, linker: &Linker) -> Option<&'static str> {
    let es = pair.es.as_str();
    let count = |c: char| es.matches(c).count();
    if count('¿') != count('?') || count('¡') != count('!') {
        return Some("a question or an exclamation not opened or not closed");
    }
    let first = es.chars().find(|c| c.is_alphanumeric())?;
    if first.is_lowercase() {
        return Some("no capital letter");
    }
    let (toks, en) = (tokens(es), english_tokens(&pair.en));
    if toks.len() > 2 && toks == tokens(&pair.en) {
        return Some("the same in both languages");
    }
    // "El tuvo que irse."
    if es.starts_with("El ")
        && en
            .first()
            .is_some_and(|w| w == "he" || w.starts_with("he'"))
    {
        let next = toks.get(1).map_or("", String::as_str);
        if linker.only_a_verb(next)
            || ["no", "me", "te", "se", "lo", "la", "le", "nos"].contains(&next)
        {
            return Some("El for Él");
        }
    }
    if linker.misspelt(es) || unaccented(es, &toks, linker) {
        return Some("an accent missing, or one too many");
    }
    if other_day(&toks, &en) {
        return Some("another day of the week");
    }
    None
}

/// Whether a word is written without the accent that it has in this place,
/// though it is a word without it too: "¿Quienes son?", "No sabe donde está",
/// "Tu eres médico", "No se si vendrá", "para mi.".
fn unaccented(es: &str, toks: &[String], linker: &Linker) -> bool {
    const ASKS: [&str; 9] = [
        "quien", "quienes", "donde", "cual", "cuales", "cuanto", "cuantos", "cuanta", "cuantas",
    ];
    // after these a question follows; "Decidlo donde podáis" asks nothing
    const WONDERS: [&str; 7] = [
        "saber",
        "preguntar",
        "averiguar",
        "explicar",
        "mostrar",
        "entender",
        "adivinar",
    ];
    const TELLS: [&str; 8] = [
        "dime", "dinos", "dígame", "díganos", "decirme", "decirnos", "decirte", "decirle",
    ];
    // "¿Quien…", "¿De donde…", but not "¿Te sientas donde siempre?"
    let asked = es.split('¿').skip(1).any(|question| {
        let words = tokens(question);
        let first = usize::from(
            words.len() > 1
                && ["a", "de", "en", "con", "por", "para", "hacia", "desde", "y"]
                    .contains(&words[0].as_str()),
        );
        words
            .get(first)
            .is_some_and(|w| ASKS.contains(&w.as_str()) || w == "adonde")
    });
    // "para mi.", "a mi no": nothing follows that could be mine
    let alone = es
        .to_lowercase()
        .split([',', '.', ';', '?', '!', ':'])
        .any(|part| {
            let part = tokens(part);
            part.len() > 1 && part.last().is_some_and(|w| w == "mi" || w == "tu")
        });
    // "saberlo cuanto antes" is "as soon as possible"
    let soon = toks.windows(2).any(|w| w[0] == "cuanto" && w[1] == "antes");
    let pair = |words: &[String]| {
        let (a, b) = (words[0].as_str(), words[1].as_str());
        let wonders = || {
            TELLS.contains(&a)
                || (linker.lookup(a).iter())
                    .any(|id| WONDERS.contains(&linker.words[id].headword.as_str()))
        };
        ASKS.contains(&b) && !soon && wonders()
            || a == "tu" && linker.only_a_verb(b)
            || a == "si" && ["mismo", "misma", "mismos", "mismas"].contains(&b)
    };
    let knows = |words: &[String]| {
        words[0] == "no"
            && words[1] == "se"
            && [
                "si", "qué", "quién", "cómo", "dónde", "cuándo", "cuánto", "nada",
            ]
            .contains(&words[2].as_str())
            && toks.len() > 3
    };
    asked
        || alone
        || toks.iter().any(|t| t == "mas")
        || toks.windows(2).any(pair)
        || toks.windows(3).any(knows)
}

/// Whether the two languages name different days: "Cada sábado" is not "Every
/// Sunday".
fn other_day(es: &[String], en: &[String]) -> bool {
    const DAYS: [(&str, &str); 7] = [
        ("lunes", "monday"),
        ("martes", "tuesday"),
        ("miércoles", "wednesday"),
        ("jueves", "thursday"),
        ("viernes", "friday"),
        ("sábado", "saturday"),
        ("domingo", "sunday"),
    ];
    let has = |words: &[String], day: &str| {
        words
            .iter()
            .any(|w| w == day || w.strip_suffix('s') == Some(day))
    };
    let named = |day: &&(&str, &str)| (has(es, day.0), has(en, day.1));
    let days: Vec<(bool, bool)> = DAYS.iter().map(|d| named(&d)).collect();
    days.iter().any(|(ours, theirs)| *ours && !theirs)
        && days.iter().any(|(ours, theirs)| *theirs && !ours)
}

/// How the sentences write a word in the middle of a sentence: "Marco" always
/// with a capital is a person, whatever a "marco" is.
#[derive(Default)]
struct Written {
    /// word → how often with a capital, and how often without
    seen: HashMap<String, (u32, u32)>,
}

impl Written {
    fn of(pairs: &[Pair]) -> Written {
        let mut seen: HashMap<String, (u32, u32)> = HashMap::new();
        for pair in pairs {
            let names = proper(&pair.es);
            for token in tokens(&pair.es).into_iter().skip(1) {
                let named = names.contains(&token);
                let (capital, small) = seen.entry(token).or_default();
                *(if named { capital } else { small }) += 1;
            }
        }
        Written { seen }
    }

    /// Mostly a name, wherever it is not the first word.
    fn is_name(&self, token: &str) -> bool {
        self.seen
            .get(token)
            .is_some_and(|(capital, small)| *capital > 2 * small)
    }
}

/// The words of a Spanish sentence, lowercased. Letters that touch a digit
/// are no word: the "CO" of "CO2", the "e" of the chess square "e5" and the
/// "pm" of "2pm" would otherwise be examples of "co", "e" and "pm".
pub fn tokens(s: &str) -> Vec<String> {
    s.split(|c: char| !c.is_alphanumeric())
        .filter(|t| !t.is_empty() && t.chars().all(char::is_alphabetic))
        .map(str::to_lowercase)
        .collect()
}

/// The `[a-z']` runs of an English sentence, lowercased: what a gloss is
/// compared with. An apostrophe counts inside a word ("don't", "o'clock"),
/// not around one: 'yes' is "yes", and the travelers' checks are "travelers".
pub fn english_tokens(s: &str) -> Vec<String> {
    s.to_lowercase()
        .replace('’', "'")
        .split(|c: char| !c.is_ascii_lowercase() && c != '\'')
        .map(|t| t.trim_matches('\''))
        .filter(|t| !t.is_empty())
        .map(str::to_string)
        .collect()
}

/// Words of a gloss that say nothing about which word it glosses.
const FUNCTION_WORDS: [&str; 5] = ["a", "an", "the", "of", "to"];
/// Stand-ins in a gloss ("to give something to someone"): no part of the
/// meaning, unless they are all of it ("algo" is "something").
const PLACEHOLDERS: [&str; 7] = [
    "one's",
    "oneself",
    "someone",
    "someone's",
    "something",
    "somebody",
    "somebody's",
];

/// The senses of a gloss, each as the words an English translation must use
/// to show it: "to give birth; to bear (a child)" → [give, birth], [bear].
/// Parentheses hold notes, not meanings. "or" joins two wordings of the same
/// length, and what the longer side has more goes with both: "to rear or
/// raise" is [rear] and [raise], "to be useful or valid" is [be, useful] and
/// [be, valid], "angry or fierce person" is [angry, person] and [fierce,
/// person]. So a word of a phrase never becomes a sense of its own.
pub fn gloss_senses(gloss: &str) -> Vec<Vec<String>> {
    let mut bare = String::new();
    let mut depth = 0u32;
    for c in gloss.chars() {
        match c {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            _ if depth == 0 => bare.push(c),
            _ => {}
        }
    }
    let mut senses: Vec<Vec<String>> = Vec::new();
    let mut keep = |words: &[&[Vec<String>]]| {
        let mut sense: Vec<String> = Vec::new();
        for w in words.iter().copied().flatten().flatten() {
            if !sense.contains(w) {
                sense.push(w.clone());
            }
        }
        if !sense.is_empty() && !senses.contains(&sense) {
            senses.push(sense);
        }
    };
    for part in bare.split([';', ',']) {
        // word by word: "medium-sized" is one word of two tokens
        let words: Vec<Vec<String>> = part
            .split_whitespace()
            .map(english_tokens)
            .filter(|w| !w.is_empty())
            .collect();
        let is = |list: &[&str], w: &str| list.contains(&w);
        let means = |w: &str| w.len() >= 2 && !is(&FUNCTION_WORDS, w);
        let only_stand_ins = !words
            .iter()
            .flatten()
            .any(|w| means(w) && !is(&PLACEHOLDERS, w));
        // "or" alone is what "o" means
        let joins = words.len() > 1;
        let mut sides: Vec<Vec<Vec<String>>> = vec![Vec::new()];
        for word in words {
            if joins && word == ["or"] {
                sides.push(Vec::new());
                continue;
            }
            let word: Vec<String> = word
                .into_iter()
                .filter(|w| means(w) && (only_stand_ins || !is(&PLACEHOLDERS, w)))
                .collect();
            if let (false, Some(side)) = (word.is_empty(), sides.last_mut()) {
                side.push(word);
            }
        }
        sides.retain(|side| !side.is_empty());
        match sides.as_slice() {
            // "deliberately or not": the second is no other meaning
            [a, b] if b.concat() == ["not"] => keep(&[a]),
            [a, b] => {
                let n = a.len().min(b.len());
                keep(&[a, &b[n..]]);
                keep(&[&a[..a.len() - n], b]);
            }
            // one wording; or three and more, which no gloss needs told apart
            _ => keep(&sides.iter().map(Vec::as_slice).collect::<Vec<_>>()),
        }
    }
    senses
}

/// English inflections, to tell whether a translation uses a gloss: regular
/// ones by their ending ("dog" in "dogs", see `inflects`), the others from
/// curation/english_forms.tsv ("come" in "came", "big" in "bigger").
pub struct English {
    /// word → its listed forms and the bases it is a listed form of
    related: HashMap<String, Vec<String>>,
    /// The words the list gives forms to: each a word of its own.
    bases: HashSet<String>,
}

impl English {
    /// Reads `base<TAB>form,form,…` lines; `#` comments and blank lines are
    /// skipped. Anything else is an error naming the line.
    pub fn parse(text: &str) -> Result<English, String> {
        let mut related: HashMap<String, Vec<String>> = HashMap::new();
        let mut bases: HashSet<String> = HashSet::new();
        for (n, line) in text.lines().enumerate() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            let at = |what: &str| format!("line {}: {what}: {line:?}", n + 1);
            let Some((base, forms)) = line.split_once('\t') else {
                return Err(at("expected base<TAB>form,form"));
            };
            // what `english_tokens` can produce: anything else never matches
            let word =
                |w: &str| !w.is_empty() && w.chars().all(|c| c.is_ascii_lowercase() || c == '\'');
            let forms: Vec<&str> = forms.split(',').map(str::trim).collect();
            if !word(base) || !forms.iter().all(|f| word(f)) {
                return Err(at("not a lowercase English word"));
            }
            if !bases.insert(base.to_string()) {
                return Err(at("base listed twice"));
            }
            for form in forms {
                for (a, b) in [(base, form), (form, base)] {
                    let list = related.entry(a.to_string()).or_default();
                    if a != b && !list.iter().any(|x| x == b) {
                        list.push(b.to_string());
                    }
                }
            }
        }
        Ok(English { related, bases })
    }

    /// Is `token` the gloss word `g`, or a form of it?
    fn is_form_of(&self, g: &str, token: &str) -> bool {
        let is = |t: &str| {
            t == g
                || self
                    .related
                    .get(g)
                    .is_some_and(|r| r.iter().any(|x| x == t))
                // a listed base is no form of a shorter word, whatever it
                // ends in: "evening" is not "even", nor "early" "ear"
                || (!self.bases.contains(t) && inflects(g, t))
        };
        // "the driver's", "the children's": the word before the apostrophe.
        // Not of a negative: "won't" has nothing to do with "won".
        is(token)
            || (!token.ends_with("n't") && token.split_once('\'').is_some_and(|(word, _)| is(word)))
    }

    /// Does the English sentence show one of these senses (see
    /// `gloss_senses`)? Every word of the sense has to be there: "give" alone
    /// doesn't show "to give birth", nor "is" "to be superfluous".
    pub fn supports(&self, senses: &[Vec<String>], en_tokens: &[String]) -> bool {
        senses
            .iter()
            .any(|sense| sense.iter().all(|g| self.has(en_tokens, g)))
    }

    fn has(&self, en_tokens: &[String], g: &str) -> bool {
        en_tokens.iter().any(|t| self.is_form_of(g, t))
    }
}

const VOWELS: &[u8] = b"aeiou";

/// Does the word end in consonant, one vowel, consonant ("stop", "plan",
/// "prefer"; not "need", "help" or "snow")? Such a word doubles its last
/// letter before an ending: "stopped", "planning".
fn doubles(g: &str) -> bool {
    let vowel = |c: u8| VOWELS.contains(&c);
    let [head @ .., before, v, last] = g.as_bytes() else {
        return false;
    };
    // "quit": the u belongs to the q
    let after_consonant = !vowel(*before) || (*before == b'u' && head.ends_with(b"q"));
    after_consonant && vowel(*v) && !vowel(*last) && !b"wxy'".contains(last)
}

/// ...and always does, having that one syllable only: "hatted", never
/// "hated". ("Opened" and "visited" don't, "preferred" does.)
fn must_double(g: &str) -> bool {
    let head = &g[..g.len().saturating_sub(2)];
    let head = head.strip_suffix("qu").unwrap_or(head);
    doubles(g) && !head.bytes().any(|c| VOWELS.contains(&c))
}

/// Is `token` a regular form of the English word `g`: "dogs", "boxes",
/// "walked", "making", "stopped", "tried", "quickly", "you're"? By its
/// ending, not by its beginning ("for" is not in "forget", nor "see" in
/// "seem"), and as English spells it: "hated" is a form of "hate", not of
/// "hat", and "seed" is none of "see". The forms in -er and -est are in the
/// list of irregulars: "bigger" and "swimmer" end like "butter" and "corner".
fn inflects(g: &str, token: &str) -> bool {
    // "he" is not in "her", nor "be" in "best": the forms of words this
    // short are in the list too
    if g.len() < 3 {
        return false;
    }
    let ends = |word: &str, letters: &[u8]| {
        word.bytes()
            .next_back()
            .is_some_and(|c| letters.contains(&c))
    };
    let Some(end) = token.strip_prefix(g) else {
        // the last letter gives way: "make" → "making", "simple" → "simply",
        // "try" → "tried". ("happiness" is another word than "happy".)
        let (stem, last) = g.split_at(g.len() - 1);
        let Some(end) = token.strip_prefix(stem) else {
            return false;
        };
        return match (last, end) {
            // not after a vowel: "see" → "seeing", so "being" is no bee
            ("e", "ing") => !ends(stem, b"eioy"),
            // "possible" → "possibly"; "hole" has nothing to do with "holy"
            ("e", "y") => stem.ends_with('l') && !ends(&stem[..stem.len() - 1], VOWELS),
            // "day" → "days"
            ("y", "ies" | "ied" | "ily") => !ends(stem, VOWELS),
            _ => false,
        };
    };
    match end {
        "s" | "ly" | "n't" => true,
        "es" => ["s", "x", "z", "ch", "sh", "o"]
            .iter()
            .any(|e| g.ends_with(e)),
        // "agreed" is in the list: "seed" and "feed" end that way too
        "d" => g.ends_with('e') && !g.ends_with("ee"),
        "ed" | "ing" => !must_double(g),
        _ if end.starts_with('\'') => true,
        _ => {
            let last = &g[g.len() - 1..];
            doubles(g)
                && end
                    .strip_prefix(last)
                    .is_some_and(|rest| rest == "ed" || rest == "ing")
        }
    }
}

/// What only a noun or an adjective follows, never a verb with a person.
const BEFORE_NOUNS: [&str; 41] = [
    "el",
    "del",
    "un",
    "una",
    "unos",
    "unas",
    "mi",
    "mis",
    "tu",
    "tus",
    "su",
    "sus",
    "nuestro",
    "nuestra",
    "nuestros",
    "nuestras",
    "vuestro",
    "vuestra",
    "vuestros",
    "vuestras",
    "cada",
    "algún",
    "alguna",
    "ningún",
    "ninguna",
    "otro",
    "otra",
    "otros",
    "otras",
    "cualquier",
    "este",
    "esta",
    "estos",
    "estas",
    "ese",
    "esa",
    "esos",
    "esas",
    "aquel",
    "aquella",
    "varios",
];
/// What no verb with a person follows, but what a participle can: "de hecho",
/// "está vacía", "muy cerca".
const BEFORE_NO_VERB: [&str; 37] = [
    "de",
    "con",
    "en",
    "sin",
    "sobre",
    "hacia",
    "desde",
    "entre",
    "contra",
    "para",
    "al",
    "muy",
    "tan",
    "estar",
    "estoy",
    "estás",
    "está",
    "estamos",
    "estáis",
    "están",
    "estaba",
    "estabas",
    "estábamos",
    "estaban",
    "estuvo",
    "estuve",
    "estuvieron",
    "esté",
    "estén",
    "es",
    "eres",
    "somos",
    "son",
    "soy",
    "era",
    "eran",
    "fueron",
];
/// What only a verb follows, or another of these. ("Lo" and "la" are
/// articles as well.)
const BEFORE_VERBS: [&str; 7] = ["me", "te", "se", "nos", "os", "le", "les"];
/// Forms of haber, which a participle follows: "has estado" has no "state",
/// and "le han roto el corazón" is no form of rotar.
const BEFORE_PARTICIPLES: [&str; 41] = [
    "he",
    "has",
    "ha",
    "hemos",
    "habéis",
    "han",
    "habías",
    "habíamos",
    "habíais",
    "habían",
    "habré",
    "habrás",
    "habremos",
    "habréis",
    "habrán",
    "habrías",
    "habríamos",
    "habríais",
    "habrían",
    "hayas",
    "hayamos",
    "hayáis",
    "hayan",
    "hubieras",
    "hubiéramos",
    "hubierais",
    "hubieran",
    "hubiese",
    "hubieses",
    "hubiesen",
    "haberlo",
    "haberla",
    "haberlos",
    "haberlas",
    "haberme",
    "haberte",
    "haberse",
    "haberle",
    "haberles",
    "habernos",
    "haberos",
];
/// Those that also say "there is". A participle follows them when the next
/// word can be one in "-o": nobody says "había hecho" for "there was a fact".
const THERE_IS: [&str; 7] = [
    "haber", "había", "haya", "hubiera", "habrá", "habría", "habiendo",
];

/// Who does something, in the English, and what may stand between them and
/// what they do.
const DOERS: [&str; 7] = ["i", "you", "he", "she", "we", "they", "it"];
const BETWEEN: [&str; 27] = [
    "always",
    "never",
    "also",
    "just",
    "only",
    "really",
    "still",
    "usually",
    "often",
    "don't",
    "doesn't",
    "do",
    "sometimes",
    "hardly",
    "now",
    "will",
    "can",
    "could",
    "should",
    "would",
    "must",
    "am",
    "are",
    "is",
    "was",
    "were",
    "not",
];
/// After these it is only what ends in "-ing" that somebody does: "it is work".
const BE: [&str; 5] = ["am", "are", "is", "was", "were"];

/// The pronouns that are written onto a command.
const ATTACHED: [&str; 11] = [
    "me", "te", "lo", "la", "le", "nos", "los", "las", "les", "melo", "mela",
];

/// A word as the linker needs it.
pub struct LinkWord<'a> {
    pub id: i64,
    pub lemma: &'a str,
    pub gloss: &'a str,
    pub forms: &'a [(String, String)],
    /// Those of `forms` that are only *vos* forms (see `Lemma::voseo`).
    pub voseo: &'a [String],
    pub verb: bool,
    pub noun: bool,
    /// Not for the normal sessions: rude, or used only outside Spain (see
    /// `Lemma::register` and `Lemma::region`).
    pub untaught: bool,
    /// Taught in the 18+ sessions: flagged vulgar or a slur.
    pub rude: bool,
    /// Written like a form of a commoner word, which it mostly is: "llama" is
    /// llamar far more often than a flame (see `lexicon::mostly_another`).
    pub minor: bool,
}

struct Known {
    /// The lemma, lowercased, and the same without accents.
    headword: String,
    headword_loose: String,
    senses: Vec<Vec<String>>,
    /// The function words that are a meaning by themselves: "a" and "an" for
    /// "un", "I" for "yo". They tell no reading of a token from another, being everywhere,
    /// but a first example of "el" should have a "the" in it.
    function: Vec<String>,
    verb: bool,
    noun: bool,
    /// The forms that follow haber: "roto", but also "rota" and "rotos".
    participles: Vec<String>,
    /// Its English has a capital too: "God", "Christmas".
    names_something: bool,
    minor: bool,
    /// 1 for the commonest word.
    rank: usize,
}

/// Looks words up by exact form first, falling back to accent-insensitive
/// matching only when there is no exact match (so "de" never links to "dé").
/// A token listed in curation/exclude.txt is no word and finds nothing.
pub struct Linker {
    exact: HashMap<String, Vec<i64>>,
    loose: HashMap<String, Vec<i64>>,
    /// Keys of `exact` and of `loose` that nothing but a *vos* form answers.
    vos_exact: HashSet<String>,
    vos_loose: HashSet<String>,
    words: HashMap<i64, Known>,
    /// The words that the normal sessions don't teach, and those of them that
    /// the 18+ ones do.
    untaught: HashSet<i64>,
    rude: HashSet<i64>,
    /// Forms that are the pretérito of a verb and nothing else: "comí".
    preterites: HashSet<String>,
    written: Written,
    english: English,
}

impl Linker {
    /// `words` in the order they are taught, the commonest first.
    pub fn new<'a>(words: impl IntoIterator<Item = LinkWord<'a>>, english: English) -> Linker {
        let mut exact: HashMap<String, Vec<i64>> = HashMap::new();
        let mut loose: HashMap<String, Vec<i64>> = HashMap::new();
        let mut known: HashMap<i64, Known> = HashMap::new();
        let mut untaught: HashSet<i64> = HashSet::new();
        let mut rude: HashSet<i64> = HashSet::new();
        // forms with a row of the pretérito, and with any other
        let mut past: [HashSet<String>; 2] = Default::default();
        // keys with a vos reading, and keys with any other reading
        let mut vos: [HashSet<String>; 2] = Default::default();
        let mut plain: [HashSet<String>; 2] = Default::default();
        let all: Vec<LinkWord> = words.into_iter().collect();
        for (i, w) in all.iter().enumerate() {
            if w.untaught {
                untaught.insert(w.id);
            }
            if w.rude {
                rude.insert(w.id);
            }
            let headword = w.lemma.to_lowercase();
            known.insert(
                w.id,
                Known {
                    headword_loose: strip_accents(&headword),
                    headword,
                    senses: gloss_senses(w.gloss),
                    function: w
                        .gloss
                        .split([';', ','])
                        .map(|part| part.trim().to_lowercase())
                        .filter(|part| part == "i" || FUNCTION_WORDS.contains(&part.as_str()))
                        .collect(),
                    verb: w.verb,
                    noun: w.noun,
                    participles: w
                        .forms
                        .iter()
                        // "participio|" in the table, "participio" the others
                        .filter(|(_, tag)| tag.starts_with("participio"))
                        .map(|(form, _)| form.to_lowercase())
                        .collect(),
                    names_something: w.gloss.starts_with(char::is_uppercase),
                    minor: w.minor,
                    rank: i + 1,
                },
            );
            for (form, tag) in w.forms {
                past[usize::from(!tag.starts_with("pretérito|"))].insert(form.to_lowercase());
                let kind = match w.voseo.contains(form) {
                    true => &mut vos,
                    false => &mut plain,
                };
                let form = form.to_lowercase();
                let folded = strip_accents(&form);
                kind[0].insert(form.clone());
                kind[1].insert(folded.clone());
                let e = exact.entry(form).or_default();
                if !e.contains(&w.id) {
                    e.push(w.id);
                }
                let l = loose.entry(folded).or_default();
                if !l.contains(&w.id) {
                    l.push(w.id);
                }
            }
        }
        // "quedate" is the command "quedá" and a pronoun. A verb whose tú form
        // is one syllable says the same ("dame"), and "tomate" is a word
        let mut attached: Vec<(String, i64)> = Vec::new();
        for w in &all {
            let commands = w.voseo.iter().filter(|f| f.ends_with(['á', 'é', 'í']));
            for (command, pronoun) in commands.flat_map(|c| ATTACHED.map(|p| (c, p))) {
                let form = strip_accents(&format!("{}{pronoun}", command.to_lowercase()));
                let others = exact.get(&form).map_or(&[][..], Vec::as_slice);
                if others.iter().all(|id| *id == w.id) {
                    attached.push((form, w.id));
                }
            }
        }
        for (form, id) in attached {
            // the dictionary has some of these as forms of the verb
            plain[0].remove(&form);
            plain[1].remove(&form);
            vos[0].insert(form.clone());
            vos[1].insert(form.clone());
            for list in [&mut exact, &mut loose] {
                let ids = list.entry(form.clone()).or_default();
                if ids.is_empty() {
                    ids.push(id);
                }
            }
        }
        let [vos_exact, vos_loose] = vos;
        let [plain_exact, plain_loose] = plain;
        Linker {
            exact,
            loose,
            vos_exact: &vos_exact - &plain_exact,
            vos_loose: &vos_loose - &plain_loose,
            words: known,
            untaught,
            rude,
            preterites: &past[0] - &past[1],
            written: Written::default(),
            english,
        }
    }

    /// Learns from all the sentences which words are mostly names.
    pub fn read(&mut self, pairs: &[Pair]) {
        self.written = Written::of(pairs);
    }

    /// Whether `token` is a verb with a person in every reading it has.
    fn only_a_verb(&self, token: &str) -> bool {
        let readings = self.lookup(token);
        let verb = |id: &i64| {
            (self.words.get(id)).is_some_and(|w| {
                w.verb && w.headword != token && !w.participles.iter().any(|p| p == token)
            })
        };
        !readings.is_empty() && readings.iter().all(verb)
    }

    /// Whether a word of `es` is none as it is written, and would be with its
    /// accents put right: "facil", "ésto", "tí". Not of a name.
    fn misspelt(&self, es: &str) -> bool {
        let names = proper(es);
        tokens(es).iter().enumerate().any(|(i, token)| {
            let (found, exact) = self.candidates(token);
            !found.is_empty()
                && !exact
                && !names.contains(token)
                && !(i == 0 && self.written.is_name(token))
        })
    }

    /// Whether the English has somebody doing what the verb says in `token`:
    /// "I work in Milan", and not "I have work".
    fn done_by_somebody(&self, word_id: i64, token: &str, before: &str, en: &[String]) -> bool {
        // "comida" is no eating, whoever else eats
        let person = |w: &&Known| w.verb && !w.participles.iter().any(|p| p == token);
        let Some(word) = self.words.get(&word_id).filter(person) else {
            return false;
        };
        // "May I have this magazine?" has nobody doing anything
        let says = |w: &&String| !["have", "be", "do", "get", "make"].contains(&w.as_str());
        let heads: Vec<&String> = (word.senses.iter().filter(|s| s.len() == 1).flatten())
            .filter(says)
            .collect();
        let deed = |w: &String| heads.iter().any(|head| self.english.is_form_of(head, w));
        let by_a_pronoun = en.iter().enumerate().any(|(i, doer)| {
            // "I'll", "you're"
            let (doer, be) = match doer.split_once('\'') {
                Some((doer, "ll" | "ve" | "d")) => (doer, false),
                Some((doer, "m" | "re" | "s")) => (doer, true),
                _ => (doer.as_str(), false),
            };
            let rest = &en[i + 1..];
            let skipped = rest
                .iter()
                .take_while(|w| BETWEEN.contains(&w.as_str()))
                .count();
            let be = be || rest[..skipped].iter().any(|w| BE.contains(&w.as_str()));
            let told =
                i > 0 && en[i - 1] == "let" && ["me", "him", "her", "us", "them"].contains(&doer);
            (told || DOERS.contains(&doer))
                && (rest.get(skipped)).is_some_and(|w| deed(w) && (!be || w.ends_with("ing")))
        });
        // "Cada persona cuenta", "every person counts": there is one of it, so
        // it is no "counts" that somebody has. After a verb it can be: "tengo
        // duda", "I have doubts"
        let by_one = token.ends_with(['a', 'e'])
            && !before.is_empty()
            && !before.ends_with('r')
            && !["la", "una", "a", "de", "con", "sin", "por", "en", "y", "o"].contains(&before)
            && !self.only_a_verb(before)
            && heads.iter().any(|head| {
                let third = |w: &String| w.strip_suffix('s').is_some_and(|w| w == head.as_str());
                en.iter().any(third) && !en.contains(head)
            });
        by_a_pronoun || by_one
    }

    /// Every word `token` could be a form of, and whether it was found as
    /// written (rather than without its accents).
    fn candidates(&self, token: &str) -> (&[i64], bool) {
        // not even without its accent: "Charles" would reach charlar through
        // the voseo form "charlés"
        if excluded(token) {
            return (&[], true);
        }
        match self.exact.get(token) {
            Some(ids) => (ids, true),
            None => (
                self.loose
                    .get(&strip_accents(token))
                    .map(Vec::as_slice)
                    .unwrap_or(&[]),
                false,
            ),
        }
    }

    pub fn lookup(&self, token: &str) -> &[i64] {
        self.candidates(token).0
    }

    /// Whether one of `tokens` is an example of a rude word.
    pub fn rude(&self, tokens: &[String], en: &[String]) -> bool {
        (0..tokens.len()).any(|i| {
            // most tokens can't be one, and this is quicker to ask
            (self.lookup(&tokens[i]).iter()).any(|id| self.rude.contains(id))
                && (self.link_in(tokens, i, en).iter()).any(|id| self.rude.contains(id))
        })
    }

    /// Whether one of `tokens` can only be a word that the normal sessions
    /// don't teach: a rude one, or one that Spain doesn't use. Such a sentence
    /// is a poor example of the other words in it.
    pub fn unsuitable(&self, tokens: &[String]) -> bool {
        tokens.iter().any(|t| {
            let readings = self.lookup(t);
            !readings.is_empty() && readings.iter().all(|id| self.untaught.contains(id))
        })
    }

    /// The first of `tokens` whose only reading is a *vos* form ("tenés",
    /// "sos", "vení"): a sentence with one is Rioplatense, not Castilian.
    /// "Mamá" and "así" are vos forms too (of mamar and asir), but words
    /// first. A token listed in curation/exclude.txt has no reading at all,
    /// so a name spelled like a vos form ("Tomás") goes there.
    pub fn voseo<'t>(&self, tokens: &'t [String]) -> Option<&'t str> {
        tokens.iter().map(String::as_str).find(|t| {
            let (candidates, exact) = self.candidates(t);
            !candidates.is_empty()
                && match exact {
                    true => self.vos_exact.contains(*t),
                    false => self.vos_loose.contains(&strip_accents(t)),
                }
        })
    }

    /// Does the English sentence show one of these senses (see `gloss_senses`)?
    pub fn shows(&self, senses: &[Vec<String>], en: &[String]) -> bool {
        self.english.supports(senses, en)
    }

    /// Does the English sentence show this word's gloss: one sense of it, in
    /// full?
    pub fn supports(&self, word_id: i64, en: &[String]) -> bool {
        self.words
            .get(&word_id)
            .is_some_and(|w| self.english.supports(&w.senses, en))
    }

    /// `supports`, or the English has a function word that is all the gloss
    /// says: "the" for "el".
    fn shown(&self, word_id: i64, en: &[String]) -> bool {
        self.supports(word_id, en)
            || self
                .words
                .get(&word_id)
                .is_some_and(|w| w.function.iter().any(|f| en.contains(f)))
    }

    /// The words the `i`th of `tokens` is an example of: see `link`. What
    /// stands before it can rule readings out: "sus nombres" is no form of
    /// nombrar, and "no te cortes" none of "corte".
    pub fn link_in(&self, tokens: &[String], i: usize, en: &[String]) -> Vec<i64> {
        let token = &tokens[i];
        let (candidates, exact) = self.candidates(token);
        let before = i.checked_sub(1).map_or("", |i| tokens[i].as_str());
        let is_participle =
            |id: &i64| (self.words.get(id)).is_some_and(|w| w.participles.contains(token));
        let after_haber = BEFORE_PARTICIPLES.contains(&before)
            || THERE_IS.contains(&before)
                && token.ends_with('o')
                && candidates.iter().any(is_participle);
        let fits = |id: &&i64| {
            self.words.get(id).is_none_or(|w| {
                // "el poder" is the verb's infinitive as much as a noun, and
                // so is the verb of "para verte"
                let finite = w.verb && !strip_accents(token).starts_with(&w.headword_loose);
                let gerund = token.ends_with("ndo");
                !(finite && BEFORE_NOUNS.contains(&before))
                    && !(finite
                        && BEFORE_NO_VERB.contains(&before)
                        && !w.participles.contains(token)
                        && !gerund)
                    && (w.verb || !BEFORE_VERBS.contains(&before))
                    && (w.participles.contains(token) || !after_haber)
            })
        };
        let mut fitting: Vec<i64> = candidates.iter().filter(fits).copied().collect();
        if fitting.is_empty() {
            fitting = candidates.to_vec();
        }
        // "las compras" can be "you buy them", and is the shopping when the
        // English doesn't say
        if ["la", "los", "las"].contains(&before)
            && !fitting.iter().any(|id| self.supports(*id, en))
        {
            let no_verb = |id: &&i64| self.words.get(id).is_some_and(|w| !w.verb);
            let things: Vec<i64> = fitting.iter().filter(no_verb).copied().collect();
            if !things.is_empty() {
                fitting = things;
            }
        }
        self.choose(token, before, &fitting, exact, en)
    }

    /// The words `token` is an example of in a sentence translated as `en`
    /// (see `english_tokens`). A token that is a word's own headword belongs
    /// to that word ("padre" is padre, not a form of madre), unless the
    /// English shows another reading and not this one: "vino" with "came" is
    /// venir. One that is mostly a form of another word ("llama") is no better
    /// than any reading: the English has to show it. A token that is nobody's
    /// headword goes to the readings the
    /// English shows ("fue" with "was" is ser), or to all of them when it
    /// shows none. "Shows" is `supports`: a whole sense of the gloss.
    pub fn link(&self, token: &str, en: &[String]) -> Vec<i64> {
        let (candidates, exact) = self.candidates(token);
        self.choose(token, "", candidates, exact, en)
    }

    fn choose(
        &self,
        token: &str,
        before: &str,
        candidates: &[i64],
        exact: bool,
        en: &[String],
    ) -> Vec<i64> {
        if candidates.len() < 2 {
            return candidates.to_vec();
        }
        let keep = |test: &dyn Fn(i64) -> bool| -> Vec<i64> {
            candidates.iter().copied().filter(|id| test(*id)).collect()
        };
        let folded = strip_accents(token);
        let heads = keep(&|id| {
            self.words.get(&id).is_some_and(|w| {
                !w.minor
                    && match exact {
                        true => w.headword == token,
                        false => w.headword_loose == folded,
                    }
            })
        });
        let shown = keep(&|id| self.supports(id, en));
        if heads.is_empty() {
            // a word of a gloss is not the gloss: "are" doesn't make "calles"
            // callar ("to be quiet"), nor "on" "fines" finar ("to pass on")
            let told = !shown.is_empty();
            let left = if told { &shown[..] } else { candidates };
            // where nothing tells them apart it is hardly ever the rare one:
            // "sentamos" is no example of "sentar" a learner needs, nor
            // "iguales" one of igualar. "I have two conditions" shows the
            // noun's gloss and that of condicionar, and isn't about the verb
            let rank = |id: &i64| self.words.get(id).map_or(usize::MAX, |w| w.rank);
            let commonest = left.iter().map(rank).min().unwrap_or(0);
            let near = commonest.saturating_mul(3).max(300);
            return keep(&|id| {
                left.contains(&id)
                    && rank(&id) <= near
                    && (told || !self.words.get(&id).is_some_and(|w| w.minor))
            });
        }
        // "Trabajo en Milán" is "I work in Milan", which is no work of one's own
        // (and "escobar" is no reading of "escoba", whatever sweeps)
        let rank = |id: &i64| self.words.get(id).map_or(usize::MAX, |w| w.rank);
        let near = heads
            .iter()
            .map(rank)
            .min()
            .unwrap_or(0)
            .saturating_mul(4)
            .max(600);
        let done = keep(&|id| {
            !heads.contains(&id)
                && shown.contains(&id)
                && rank(&id) <= near
                && self.done_by_somebody(id, token, before, en)
        });
        let nouns = heads
            .iter()
            .all(|id| self.words.get(id).is_some_and(|w| w.noun));
        if nouns && !done.is_empty() {
            return done;
        }
        // several heads only without accents: "pápa" for papa and papá
        let shown_heads = keep(&|id| heads.contains(&id) && shown.contains(&id));
        if !shown_heads.is_empty() {
            shown_heads
        } else if shown.is_empty() {
            heads
        } else {
            shown
        }
    }
}

/// A word a sentence is an example of.
#[derive(Debug, PartialEq)]
pub struct Link {
    pub word_id: i64,
    /// The token, lowercased, that is this word: the first one in the sentence.
    pub form: String,
    /// 0 when the English shows the word's gloss, 1 when it doesn't (so the
    /// sentence may use the word in a sense the card doesn't teach) or shows
    /// that of another word spelled the same just as well, or the word is
    /// part of a name.
    pub quality: u8,
}

pub struct Picked {
    pub es: String,
    pub en: String,
    /// One per word, ordered by word id.
    pub links: Vec<Link>,
    pub credit: Credit,
    pub adult: bool,
}

/// Reads `curation/bad_sentences.txt`: one Spanish sentence per line, `#`
/// comments. Compared without case or outer spaces.
pub fn blocklist(text: &str) -> HashSet<String> {
    text.lines()
        .filter(|l| !l.starts_with('#'))
        .map(sentence_key)
        .filter(|l| !l.is_empty())
        .collect()
}

/// What the hand-kept lists know a sentence by.
pub fn sentence_key(es: &str) -> String {
    es.trim().to_lowercase()
}

/// Judges every pair (see `unfit`). Those that are fit for the 18+ sessions
/// only are marked, and those that may not be an example of anything are taken
/// out of `pairs`: the ones in `blocked` (see `blocklist`), the ones with a
/// mistake in them (see `flaw`), and the ones with a word they shouldn't have.
pub fn take_unfit(
    pairs: &mut Vec<Pair>,
    blocked: &HashSet<String>,
    unfit: &Unfit,
    linker: &Linker,
) -> TakenOut {
    let mut flaws: HashMap<&'static str, usize> = HashMap::new();
    let mut cost: HashMap<String, usize> = HashMap::new();
    let mut out: Vec<Pair> = Vec::new();
    let mut fit: Vec<Pair> = Vec::with_capacity(pairs.len());
    for mut pair in std::mem::take(pairs) {
        if blocked.contains(&sentence_key(&pair.es)) {
            out.push(pair);
            continue;
        }
        if let Some(flaw) = flaw(&pair, linker) {
            *flaws.entry(flaw).or_default() += 1;
            out.push(pair);
            continue;
        }
        let en = english_tokens(&pair.en);
        match unfit.judge(&pair.es, &pair.en, linker.rude(&tokens(&pair.es), &en)) {
            Verdict::Out(term) => {
                *cost.entry(term.to_string()).or_default() += 1;
                out.push(pair);
            }
            verdict => {
                pair.adult = verdict == Verdict::Adult;
                fit.push(pair);
            }
        }
    }
    *pairs = fit;
    TakenOut {
        pairs: out,
        cost,
        flaws,
    }
}

/// What `take_unfit` took.
pub struct TakenOut {
    pub pairs: Vec<Pair>,
    /// A word of curation/unfit.tsv → how many pairs it cost.
    pub cost: HashMap<String, usize>,
    /// What is wrong (see `flaw`) → in how many pairs.
    pub flaws: HashMap<&'static str, usize>,
}

/// The blocklisted sentences that no pair has any more: stale curation.
pub fn not_found<'a>(blocked: &'a HashSet<String>, pairs: &[Pair]) -> Vec<&'a str> {
    let present: HashSet<String> = pairs.iter().map(|p| sentence_key(&p.es)).collect();
    let mut missing: Vec<&str> = blocked
        .iter()
        .filter(|b| !present.contains(*b))
        .map(String::as_str)
        .collect();
    missing.sort_unstable();
    missing
}

/// The words of `es` that are names, and nothing the dictionary knows. "Tom es
/// inspector" is as easy to read as "Él es inspector". The first word always
/// has a capital: it is a name if the English has it too, or if it has one in
/// the middle of other sentences.
fn unknown_names(es: &str, en: &[String], linker: &Linker) -> usize {
    let names = proper(es);
    tokens(es)
        .iter()
        .enumerate()
        .filter(|(_, t)| linker.lookup(t).is_empty())
        .filter(|(i, t)| {
            names.contains(*t) || *i == 0 && (linker.written.is_name(t) || en.contains(t))
        })
        .count()
}

/// Whether a sentence is a poor example of the Spanish of Spain, though there
/// is nothing wrong with it: it is used for words that have no better one.
/// - said as in America: see curation/not_from_spain.txt;
/// - about the site that it is from, which only its members smile at;
/// - written as before 2010: "sólo", "éste";
/// - "Hoy comí tarde", "¿Ya comiste?": what was done today, or is done by now,
///   is the perfecto's in Spain.
fn second_choice(toks: &[String], en: &[String], linker: &Linker) -> bool {
    const BEFORE_2010: [&str; 11] = [
        "sólo", "éste", "ése", "aquél", "ésta", "ésa", "aquélla", "éstos", "ésos", "éstas", "ésas",
    ];
    let has = |word: &str| toks.iter().any(|t| t == word);
    let after = |first: &str| toks.iter().skip_while(move |t| *t != first).nth(1);
    let today = has("hoy")
        || ["mañana", "semana", "tarde", "noche"]
            .iter()
            .any(|time| after("esta").is_some_and(|t| t == time));
    let by_now = has("ya") && en.iter().any(|w| w == "already" || w == "yet");
    has("tatoeba")
        || BEFORE_2010.iter().any(|old| has(old))
        || (today || by_now) && toks.iter().any(|t| linker.preterites.contains(t))
        || not_from_spain().iter().any(|way| way.is_in(toks, en, linker))
        // "¿Cuál libro?"
        || after("cuál").is_some_and(|next| {
            let meant = linker.link(next, en);
            !meant.is_empty() && meant.iter().all(|id| linker.words[id].noun)
        })
}

/// A row of `curation/not_from_spain.txt`.
struct Way {
    /// A word as it is written, or any form of it.
    words: Vec<(&'static str, bool)>,
    english: Option<&'static str>,
}

impl Way {
    fn is_in(&self, toks: &[String], en: &[String], linker: &Linker) -> bool {
        let is = |token: &String, (word, any_form): &(&str, bool)| {
            token == word
                || *any_form
                    && (linker.lookup(token).iter()).any(|id| linker.words[id].headword == *word)
        };
        let says = |words: &str| {
            let words: Vec<&str> = words.split(' ').collect();
            en.windows(words.len()).any(|part| part == words)
        };
        self.english.is_none_or(says)
            && (toks.windows(self.words.len())).any(|part| {
                part.iter()
                    .zip(&self.words)
                    .all(|(token, word)| is(token, word))
            })
    }
}

fn not_from_spain() -> &'static [Way] {
    static WAYS: OnceLock<Vec<Way>> = OnceLock::new();
    WAYS.get_or_init(|| {
        crate::curation::rows(include_str!("../curation/not_from_spain.txt"))
            .map(|line| {
                let (words, english) = match line.split_once('\t') {
                    Some((words, english)) => (words, Some(english)),
                    None => (line, None),
                };
                let word = |w: &'static str| match w.strip_prefix('(') {
                    Some(w) => (w.trim_end_matches(')'), true),
                    None => (w, false),
                };
                Way {
                    words: words.split(' ').map(word).collect(),
                    english,
                }
            })
            .collect()
    })
}

/// The words of `es`, lowercased, that are capitalised in the middle of a
/// sentence: in "A Ron le gusta el surf" nobody has any rum, and in "Es de
/// Estados Unidos" there is no state to learn.
fn proper(es: &str) -> HashSet<String> {
    let mut out = HashSet::new();
    let mut start = true;
    for part in es.split_inclusive(|c: char| !c.is_alphanumeric()) {
        let word = part.trim_end_matches(|c: char| !c.is_alphanumeric());
        if word.starts_with(char::is_uppercase) && !start {
            out.insert(word.to_lowercase());
        }
        start &= word.is_empty();
        // a full stop, a quotation, a bracket: a sentence begins
        start |= part.ends_with(|c: char| !c.is_alphanumeric() && !" ,'-".contains(c));
    }
    out
}

/// How far along a learner is who knows a word of this rank: 0 for the first
/// hundred or so, and one more each time the words known double.
fn level(rank: usize) -> u32 {
    const FIRST: usize = 128;
    (rank.max(1) - 1)
        .div_euclid(FIRST)
        .checked_ilog2()
        .map_or(0, |n| n + 1)
}

/// Short, readable sentences, spread so each word gets a handful of examples.
/// Those that show a word in the meaning its card teaches are picked first,
/// and only a word still short of them gets others.
///
/// The easiest come first, by the rarest word in them: whoever meets "ser"
/// knows hardly any other word yet, so "¿Qué es eso?" shows it better than
/// "Nada es eterno". Next to a rare word all the common ones are as good, and
/// the shortest sentence is the best.
///
/// `pairs` are those that `take_unfit` left. Sentences written with *vos*
/// forms are never picked, nor any the app would not show for its length. A
/// sentence with a word that Spain doesn't use comes after all the others: it
/// is picked only for words still short of examples, and the app, which shows
/// a word's examples in this order, shows it last.
///
/// Those for the 18+ sessions are few, so all of them are picked, and they
/// take no other sentence's place: no other session shows them.
///
/// `quoted` are the numbers on Tatoeba of the sentences that the app's own
/// texts use (see `quoted`): all of them are picked, and take no other's place
/// either.
pub fn pick(pairs: &[Pair], linker: &Linker, quoted: &HashSet<String>) -> Vec<Picked> {
    struct Candidate<'a> {
        pair: &'a Pair,
        links: Vec<Link>,
        /// Smallest first: for the 18+ sessions; with an untaught word, or
        /// otherwise a `second_choice`; one of Wiktionary's, which are written
        /// to show a turn of phrase; words the dictionary lacks; the level of
        /// its rarest word; its length.
        order: (bool, bool, bool, u32, u32, usize),
        /// The same for "¿Estás listo?", "¿Estás lista?" and "¿Estáis listos?".
        english: String,
        picked: bool,
    }
    let mut seen: HashSet<(String, bool)> = HashSet::new();
    let mut candidates: Vec<Candidate> = Vec::new();
    let is_quoted =
        |pair: &Pair| pair.credit.source == "tatoeba" && quoted.contains(&pair.credit.reference);
    let (first, others): (Vec<&Pair>, Vec<&Pair>) = pairs.iter().partition(|p| is_quoted(p));
    for pair in first.into_iter().chain(others) {
        let toks = tokens(&pair.es);
        if !(3..=18).contains(&toks.len())
            || !SHOWN.contains(&pair.es.chars().count())
            || linker.voseo(&toks).is_some()
            // "¡Ven aquí!" and "Ven aquí." are one sentence, and so are two
            // that differ in an accent, but a question is another
            || !seen.insert((strip_accents(&toks.join(" ")), pair.es.contains('?')))
        {
            continue;
        }
        let en = english_tokens(&pair.en);
        let names = proper(&pair.es);
        let mut links: Vec<Link> = Vec::new();
        let mut linked = 0usize;
        let mut rarest = 0usize;
        for (i, t) in toks.iter().enumerate() {
            // readability is about knowing the word at all, whichever
            // reading the example ends up under
            if linker.lookup(t).is_empty() {
                continue;
            }
            linked += 1;
            let meant = linker.link_in(&toks, i, &en);
            let rank = |id: &i64| linker.words[id].rank;
            rarest = rarest.max(meant.iter().map(rank).min().unwrap_or(0));
            // "Confesé mis pecados" is as good English for pecar as for
            // pecado: one that can only be the word itself is a better example
            let named = (names.contains(t) || i == 0 && linker.written.is_name(t))
                && !(meant.iter()).any(|id| linker.words[id].names_something);
            let sure = meant.len() == 1 && !named;
            for word_id in meant {
                // "A Ron le gusta el surf" has no rum in it. "La Luna" is the
                // moon all the same
                if named && !linker.shown(word_id, &en) {
                    continue;
                }
                if !links.iter().any(|l| l.word_id == word_id) {
                    links.push(Link {
                        word_id,
                        form: t.clone(),
                        quality: u8::from(!sure || !linker.shown(word_id, &en)),
                    });
                }
            }
        }
        links.sort_by_key(|l| l.word_id);
        let to_read = toks
            .len()
            .saturating_sub(unknown_names(&pair.es, &en, linker))
            .max(1);
        let coverage = linked as f32 / to_read as f32;
        if !links.is_empty() && coverage >= MIN_COVERAGE {
            candidates.push(Candidate {
                pair,
                links,
                order: (
                    pair.adult,
                    linker.unsuitable(&toks) || second_choice(&toks, &en, linker),
                    pair.credit.source == "wiktionary",
                    ((1.0 - coverage) * 100.0) as u32,
                    level(rarest),
                    toks.len(),
                ),
                english: en.join(" "),
                picked: pair.adult || is_quoted(pair),
            });
        }
    }
    candidates.sort_by_key(|c| c.order);

    // how many examples each word has, by how good they are
    let mut per_word: HashMap<i64, [u32; 2]> = HashMap::new();
    let mut said: HashMap<(i64, String), u32> = HashMap::new();
    // first what shows a word's meaning, not all of it the same thing said to
    // one, to two and to a woman; then those too; then anything that has the
    // word
    for (worst, alike) in [(0, VARIANTS), (0, u32::MAX), (1, u32::MAX)] {
        for c in candidates.iter_mut().filter(|c| !c.picked) {
            let short = |l: &Link| {
                let [good, any] = per_word.get(&l.word_id).copied().unwrap_or_default();
                let has = if worst == 0 { good } else { good + any };
                let same = (said.get(&(l.word_id, c.english.clone())))
                    .copied()
                    .unwrap_or(0);
                l.quality <= worst && has < PER_WORD && same < alike
            };
            if !c.links.iter().any(short) {
                continue;
            }
            c.picked = true;
            for l in &c.links {
                per_word.entry(l.word_id).or_default()[usize::from(l.quality)] += 1;
                *said.entry((l.word_id, c.english.clone())).or_default() += 1;
            }
        }
    }
    candidates
        .into_iter()
        .filter(|c| c.picked)
        .map(|c| Picked {
            es: c.pair.es.clone(),
            en: c.pair.en.clone(),
            links: c.links,
            credit: c.pair.credit.clone(),
            adult: c.pair.adult,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    struct Word {
        id: i64,
        lemma: &'static str,
        gloss: &'static str,
        forms: Vec<(String, String)>,
        voseo: Vec<String>,
        untaught: bool,
        rude: bool,
        minor: bool,
    }

    /// A word with its own row and the given (form, tag) rows.
    fn word(id: i64, lemma: &'static str, gloss: &'static str, forms: &[(&str, &str)]) -> Word {
        let mut all = vec![(lemma.to_string(), String::new())];
        all.extend(forms.iter().map(|(f, t)| (f.to_string(), t.to_string())));
        Word {
            id,
            lemma,
            gloss,
            forms: all,
            voseo: Vec::new(),
            untaught: false,
            rude: false,
            minor: false,
        }
    }

    /// A word for the 18+ sessions.
    fn rude(id: i64, lemma: &'static str, gloss: &'static str, forms: &[(&str, &str)]) -> Word {
        Word {
            untaught: true,
            rude: true,
            ..word(id, lemma, gloss, forms)
        }
    }

    /// A verb whose `vos` forms are only that.
    fn verb(
        id: i64,
        lemma: &'static str,
        gloss: &'static str,
        forms: &[(&str, &str)],
        vos: &[&str],
    ) -> Word {
        let mut verb = word(id, lemma, gloss, forms);
        for v in vos {
            verb.forms.push((v.to_string(), String::new()));
            verb.voseo.push(v.to_string());
        }
        verb
    }

    fn english() -> English {
        English::parse(include_str!("../curation/english_forms.tsv")).unwrap()
    }

    fn linker(words: &[Word]) -> Linker {
        Linker::new(
            words.iter().map(|w| LinkWord {
                id: w.id,
                lemma: w.lemma,
                gloss: w.gloss,
                forms: &w.forms,
                voseo: &w.voseo,
                verb: w.gloss.starts_with("to "),
                noun: !w.gloss.starts_with("to "),
                minor: w.minor,
                untaught: w.untaught,
                rude: w.rude,
            }),
            english(),
        )
    }

    fn pair(es: &str, en: &str) -> Pair {
        Pair {
            es: es.into(),
            en: en.into(),
            ..Pair::default()
        }
    }

    fn link(word_id: i64, form: &str, quality: u8) -> Link {
        Link {
            word_id,
            form: form.into(),
            quality,
        }
    }

    const MADRE: i64 = 165;
    const PADRE: i64 = 122;

    /// madre as the forms table had it: with its masculine counterpart.
    fn family() -> Vec<Word> {
        vec![
            word(
                MADRE,
                "madre",
                "mother",
                &[
                    ("madres", "plural"),
                    ("padre", "masculine"),
                    ("padres", "masculine plural"),
                ],
            ),
            word(PADRE, "padre", "father, parent", &[("padres", "plural")]),
            word(21, "mi", "my", &[("mis", "plural")]),
            word(4, "y", "and", &[]),
        ]
    }

    #[test]
    fn exact_forms_win_over_accent_insensitive_ones() {
        let linker = linker(&[
            word(1, "de", "of; from", &[]),
            word(2, "dar", "to give", &[("dé", "subjuntivo presente|yo")]),
            word(3, "estar", "to be", &[("está", "presente|él/ella/usted")]),
        ]);
        assert_eq!(linker.lookup("de"), [1]);
        assert_eq!(linker.lookup("dé"), [2]);
        assert_eq!(linker.lookup("esta"), [3]);
        assert!(linker.lookup("nada").is_empty());
        assert!(linker.link("nada", &[]).is_empty());
    }

    #[test]
    fn letters_that_touch_a_digit_are_no_word() {
        assert_eq!(
            tokens("El CO2 y el H₂O, a las 2pm (casilla e5)."),
            ["el", "y", "el", "a", "las", "casilla"]
        );
        // a number standing alone takes no word with it
        assert_eq!(tokens("Tengo 30 años."), ["tengo", "años"]);
    }

    #[test]
    fn a_token_listed_as_a_non_word_links_to_nothing() {
        // "charles" and "linea" are in curation/exclude.txt: a name that the
        // voseo form "charlés" would answer for, and a misspelling
        let linker = linker(&[
            word(1, "charlar", "to chat", &[("charlés", "")]),
            word(2, "línea", "line", &[]),
        ]);
        assert!(linker.lookup("charles").is_empty());
        assert!(linker.lookup("linea").is_empty());
        assert!(linker
            .link("charles", &english_tokens("Charles likes to chat."))
            .is_empty());
        assert_eq!(linker.lookup("charlés"), [1]);
        assert_eq!(linker.lookup("línea"), [2]);
    }

    #[test]
    fn tokens_keep_accents_and_enye() {
        assert_eq!(
            tokens("¿Dónde está el niño?"),
            ["dónde", "está", "el", "niño"]
        );
    }

    #[test]
    fn english_tokens_keep_an_apostrophe_inside_a_word_only() {
        assert_eq!(
            english_tokens("Don't say 'yes' at 5 o'clock."),
            ["don't", "say", "yes", "at", "o'clock"]
        );
        // the plural's possessive, a dropped letter, a typographic apostrophe
        assert_eq!(
            english_tokens("The travelers' checks; rock 'n' roll; it’s ‘his’."),
            [
                "the",
                "travelers",
                "checks",
                "rock",
                "n",
                "roll",
                "it's",
                "his"
            ]
        );
        let english = english();
        let supports =
            |gloss: &str, en: &str| english.supports(&gloss_senses(gloss), &english_tokens(en));
        assert!(supports("yes", "He said 'yes'."));
        assert!(supports("traveler", "Do you take travelers' checks?"));
        assert!(supports("to be", "It’s late."));
    }

    #[test]
    fn gloss_senses_leave_out_notes_and_function_words() {
        let senses = |gloss: &str| -> Vec<String> {
            gloss_senses(gloss).iter().map(|s| s.join(" ")).collect()
        };
        assert_eq!(senses("to come"), ["come"]);
        assert_eq!(senses("new (feminine); news"), ["new", "news"]);
        assert_eq!(senses("the"), [] as [&str; 0]);
        assert_eq!(
            senses("to put on (clothes); to dress oneself"),
            ["put on", "dress"]
        );
        // a note with a comma in it is still one note
        assert_eq!(senses("lady; queen (chess, cards)"), ["lady", "queen"]);
        assert_eq!(senses("one's own; a, I"), ["own"]);
        assert_eq!(senses("o'clock; Father, father"), ["o'clock", "father"]);
        // two wordings of one sense
        assert_eq!(
            senses("to give birth; to rear or raise"),
            ["give birth", "rear", "raise"]
        );
        assert_eq!(
            senses("finger or toe; thimble"),
            ["finger", "toe", "thimble"]
        );
        assert_eq!(senses("to go up or come up"), ["go up", "come up"]);
        // two single words are two wordings, be the phrase an idiom or not
        assert_eq!(senses("more or less"), ["more", "less"]);
        assert_eq!(senses("or; either"), ["or", "either"]);
        assert_eq!(
            senses("an examination, test, or quiz"),
            ["examination", "test", "quiz"]
        );
        // what the longer wording has more goes with both: no word of a
        // phrase is a sense of its own ("large" is not what serpiente means)
        assert_eq!(
            senses("snake; a large or medium-sized snake"),
            ["snake", "large snake", "medium sized snake"]
        );
        assert_eq!(
            senses("tiger; angry or fierce person"),
            ["tiger", "angry person", "fierce person"]
        );
        assert_eq!(
            senses("wall, especially of a house or room"),
            ["wall", "especially house", "especially room"]
        );
        assert_eq!(
            senses("to be worth; to be useful or valid"),
            ["be worth", "be useful", "be valid"]
        );
        assert_eq!(
            senses("to regret, feel or be sorry"),
            ["regret", "feel sorry", "be sorry"]
        );
        assert_eq!(
            senses("to touch; to be someone's time or turn"),
            ["touch", "be time", "be turn"]
        );
        assert_eq!(
            senses("of, from or relating to Misiones"),
            ["from misiones", "relating misiones"]
        );
        // "or not" is no second meaning
        assert_eq!(
            senses("to find something, deliberately or not"),
            ["find", "deliberately"]
        );
        // three wordings: none is told apart
        assert_eq!(
            senses("to raise or hoist a standard or flag"),
            ["raise hoist standard flag"]
        );
        // a stand-in is the meaning where the gloss is nothing else
        assert_eq!(
            senses("something, anything; to give something to someone"),
            ["something", "anything", "give"]
        );
    }

    #[test]
    fn english_support_matches_inflections_and_irregulars() {
        let english = english();
        let supports =
            |gloss: &str, en: &str| english.supports(&gloss_senses(gloss), &english_tokens(en));
        // irregular forms, both ways
        assert!(supports("to come", "He came running."));
        assert!(supports("to send", "I sent it"));
        assert!(supports("to be", "It was easy."));
        assert!(supports("better", "That's a good one."));
        // regular ones by their ending
        assert!(supports("dog", "two dogs"));
        assert!(supports("to make", "She's making tea."));
        assert!(supports("to carry", "He carried it."));
        assert!(supports("to help", "Tom helped me."));
        assert!(supports("to stop", "He stopped running."));
        assert!(supports("to run", "He stopped running."));
        assert!(supports("big; easy", "It's bigger."));
        assert!(supports("big; easy", "Easily done."));
        assert!(supports("possible", "Possibly."));
        assert!(supports("you", "You're late."));
        assert!(supports("box", "Two boxes."));
        assert!(supports("to drive; child", "The driver's seat."));
        assert!(supports("to drive; child", "The children's room."));
        assert!(supports("can; not", "I couldn't."));
        assert!(supports("can", "You can't."));
        assert!(supports("luck", "You're lucky."));
        assert!(supports("to be afraid", "I'm afraid not."));
        assert!(!supports("to win; to do", "I won't. I don't."));
        // but not a longer word that merely starts the same, or a short one
        assert!(!supports("happy", "happiness"));
        assert!(!supports("to go", "It's good."));
        assert!(!supports("to be", "The best one."));
        assert!(!supports("for", "Don't forget the fork."));
        assert!(!supports("to see", "It seems so."));
        assert!(!supports("many", "Look at the mangoes."));
        assert!(!supports("wine; note", "Not at the window."));
        assert!(!supports("you; here", "Your hat and her hat."));
        assert!(!supports("car; hat", "Who cares? He hates it."));
        assert!(!supports("bee", "I have been there."));
        assert!(!supports("bee", "A human being."));
        // nor a word that only ends like a form. A short word doubles its
        // last letter ("hatted"), so "hated" is not its form:
        assert!(!supports("car; hat", "He hated it and cared."));
        assert!(!supports("not", "He noted it."));
        assert!(!supports("star", "He stared at the scar."));
        assert!(!supports("scar", "I'm scared."));
        assert!(supports("to hate; to care", "He hated it."));
        assert!(supports("to plan", "We planned it."));
        assert!(supports("to open; to visit", "He opened it."));
        assert!(supports("to open; to visit", "She visited us."));
        assert!(supports("to prefer", "I preferred it."));
        assert!(supports("to quit", "He's quitting."));
        // the verbs in -ee have their past in the list:
        assert!(!supports("to see", "A seed."));
        assert!(!supports("fee", "Feed the dog."));
        assert!(supports("to agree; to free", "We agreed."));
        assert!(supports("to agree; to free", "They were freed."));
        assert!(supports("to see", "Seeing is believing."));
        // and so have the words that take -er and -est:
        assert!(!supports("but", "Pass the butter."));
        assert!(!supports("let", "A letter came."));
        assert!(!supports("for", "In the forest."));
        assert!(!supports("to bet", "It's better."));
        assert!(!supports("sum", "In summer."));
        assert!(!supports("corn", "At the corner."));
        assert!(supports("hot; nice", "It's hotter."));
        assert!(supports("hot; nice", "The nicest one."));
        assert!(supports("happy", "I'm happier now."));
        assert!(supports("to swim", "He's a good swimmer."));
        // a word the list has as a base is a word of its own
        assert!(!supports("even", "Good evening."));
        assert!(!supports("ear", "Come early."));
        assert!(supports("even", "It evened out."));
        assert!(supports("early", "Come earlier."));
        assert!(!supports("hole", "Holy cow!"));
        assert!(supports("day", "My daily bread."));
        assert!(!supports("day", "Daisies."));
        // a form's other forms are not its relatives: "was" is not "is"
        assert!(!supports("was", "It is."));
        // a sense of several words needs them all
        assert!(supports("to give birth", "She gave birth to twins."));
        assert!(!supports("to give birth", "Give me time."));
        assert!(!supports("to be superfluous", "This is a paper."));
        assert!(supports("to be worth", "It's worth a fortune."));
        assert!(supports("to fall in love; to charm", "He fell in love."));
        assert!(supports(
            "to fall in love; to charm",
            "She charms everyone."
        ));
        assert!(supports("to put on", "Put your coat on."));
        // nothing to compare
        assert!(!supports("the", "the end"));
        assert!(!supports("new (feminine); news", "a feminine form"));
        assert!(!supports("to come", ""));
    }

    #[test]
    fn english_forms_file_errors_name_the_line() {
        let ok = English::parse("# irregular\n\ncome\tcame, coming\ngood\tbetter,best\n").unwrap();
        assert!(ok.is_form_of("come", "came"));
        assert!(ok.is_form_of("came", "come"));
        assert!(!ok.is_form_of("came", "coming"));
        assert!(ok.is_form_of("come", "coming"));
        for (bad, why) in [
            ("come came", "expected"),
            ("come\t", "not a lowercase English word"),
            ("\tcame", "not a lowercase English word"),
            ("must\thad to", "not a lowercase English word"),
            ("Come\tcame", "not a lowercase English word"),
            ("go\twent\ngo\tgone", "base listed twice"),
        ] {
            let text = format!("# header\nbe\twas\n{bad}\n");
            let err = English::parse(&text).err().expect(bad);
            let line = 2 + bad.lines().count();
            assert!(
                err.starts_with(&format!("line {line}: ")) && err.contains(why),
                "{bad:?}: {err}"
            );
        }
    }

    #[test]
    fn a_token_that_is_a_lemma_links_to_that_lemma() {
        let linker = linker(&family());
        let en = english_tokens("My father grew old.");
        assert_eq!(linker.lookup("padre"), [MADRE, PADRE]);
        assert_eq!(linker.link("padre", &en), [PADRE]);
        // and with nothing in the English to go by
        assert_eq!(linker.link("padre", &[]), [PADRE]);
        // a headword written without its accent is still that headword
        let linker = linker_of_tia();
        assert_eq!(linker.link("tia", &english_tokens("My aunt.")), [822]);
    }

    fn linker_of_tia() -> Linker {
        linker(&[
            word(
                284,
                "tío",
                "uncle; guy",
                &[("tía", "feminine"), ("tíos", "plural")],
            ),
            word(822, "tía", "aunt; girl", &[("tías", "plural")]),
        ])
    }

    #[test]
    fn english_moves_a_homograph_to_the_word_it_translates() {
        let linker = linker(&[
            word(700, "vino", "wine", &[("vinos", "plural")]),
            word(
                60,
                "venir",
                "to come",
                &[("vino", "pretérito|él/ella/usted")],
            ),
        ]);
        let came = english_tokens("He came running.");
        let wine = english_tokens("Do you drink wine?");
        assert_eq!(linker.link("vino", &came), [60]);
        assert_eq!(linker.link("vino", &wine), [700]);
        assert_eq!(linker.lookup("vino"), [700, 60]);
    }

    #[test]
    fn the_headword_wins_when_the_english_supports_both_or_neither() {
        let linker = linker(&[
            word(300, "ayuda", "help", &[("ayudas", "plural")]),
            word(
                150,
                "ayudar",
                "to help",
                &[("ayuda", "presente|él/ella/usted")],
            ),
            word(30, "como", "how; as; like", &[]),
            word(200, "comer", "to eat", &[("como", "presente|yo")]),
        ]);
        // both: "help" is the noun's gloss and the verb's
        let en = english_tokens("I need your help.");
        assert_eq!(linker.link("ayuda", &en), [300]);
        // neither
        let en = english_tokens("Bread, please.");
        assert_eq!(linker.link("como", &en), [30]);
        // only the other reading: the English decides
        let en = english_tokens("I eat bread.");
        assert_eq!(linker.link("como", &en), [200]);
    }

    #[test]
    fn a_non_lemma_token_follows_the_english_or_keeps_all() {
        let linker = linker(&[
            word(3, "ser", "to be", &[("fue", "pretérito|él/ella/usted")]),
            word(15, "ir", "to go", &[("fue", "pretérito|él/ella/usted")]),
        ]);
        assert_eq!(linker.link("fue", &english_tokens("It was easy.")), [3]);
        assert_eq!(linker.link("fue", &english_tokens("He went home.")), [15]);
        assert_eq!(linker.link("fue", &english_tokens("Tom did it.")), [3, 15]);
    }

    #[test]
    fn a_headword_gives_way_only_to_a_whole_sense() {
        let linker = linker(&[
            word(27, "para", "for, to; in order to, so", &[]),
            word(
                929,
                "parir",
                "to give birth",
                &[("para", "subjuntivo presente|yo")],
            ),
            word(
                466,
                "parar",
                "to stop, to halt",
                &[("para", "presente|él/ella/usted")],
            ),
        ]);
        // "give" is not "to give birth"
        let en = english_tokens("Give me time to think it over.");
        assert_eq!(linker.link("para", &en), [27]);
        let en = english_tokens("She gave birth to twins, so they say.");
        assert_eq!(linker.link("para", &en), [27]);
        let en = english_tokens("May she give birth in peace.");
        assert_eq!(linker.link("para", &en), [929]);
        let en = english_tokens("Stop criticizing me!");
        assert_eq!(linker.link("para", &en), [466]);
    }

    #[test]
    fn a_word_of_a_gloss_shows_no_reading() {
        let linker = linker(&[
            word(494, "calle", "street; lane", &[("calles", "plural")]),
            word(
                767,
                "callar",
                "to be quiet, to keep silent",
                &[("calles", "subjuntivo presente|tú")],
            ),
            word(339, "fin", "end; purpose, aim", &[("fines", "plural")]),
            word(
                9067,
                "finar",
                "to pass on, pass away",
                &[("fines", "subjuntivo presente|tú")],
            ),
            word(
                35,
                "ver",
                "to see, to spot; to look at",
                &[("ves", "presente|tú")],
            ),
            word(15, "ir", "to go", &[("ves", "imperativo|tú")]),
        ]);
        // "are" is in "to be quiet" and "on" in "to pass on": that says
        // nothing, and the street and the weekend stay what they are
        let en = english_tokens("The roads are dirty.");
        assert_eq!(linker.link("calles", &en), [494, 767]);
        let en = english_tokens("I work on weekends.");
        assert_eq!(linker.link("fines", &en), [339, 9067]);
        // nor does "look" without its "at"
        let en = english_tokens("You look pale.");
        assert_eq!(linker.link("ves", &en), [35, 15]);
        // a whole sense does
        let en = english_tokens("The streets are dirty.");
        assert_eq!(linker.link("calles", &en), [494]);
        let en = english_tokens("Don't be quiet about it.");
        assert_eq!(linker.link("calles", &en), [767]);
        assert_eq!(linker.link("ves", &english_tokens("Go and look!")), [15]);
        assert_eq!(linker.link("ves", &english_tokens("Look at me.")), [35]);
    }

    #[test]
    fn headwords_that_differ_only_in_accents_follow_the_english() {
        // a slip of the accent: neither word is written "pápa"
        let linker = linker(&[
            word(900, "papa", "potato; pope", &[]),
            word(400, "papá", "dad", &[]),
            word(
                500,
                "papar",
                "to gulp down",
                &[("papa", "presente|él/ella/usted")],
            ),
        ]);
        assert_eq!(
            linker.link("pápa", &english_tokens("My dad is here.")),
            [400]
        );
        assert_eq!(linker.link("pápa", &english_tokens("One potato.")), [900]);
        assert_eq!(linker.link("pápa", &english_tokens("Hello!")), [900, 400]);
        // and both give way together when only a third reading is shown
        assert_eq!(
            linker.link("pápa", &english_tokens("He gulps it down.")),
            [500]
        );
    }

    #[test]
    fn picks_readable_sentences_only() {
        let linker = linker(&[
            word(1, "yo", "I", &[]),
            word(2, "tener", "to have", &[("tengo", "presente|yo")]),
            word(3, "un", "a, an", &[]),
            word(4, "perro", "dog", &[]),
        ]);
        let pairs = [
            pair("Yo tengo un perro.", "I have a dog."),
            pair("Yo tengo un perro.", "Duplicate."),
            pair("Yo tengo un xilófono azulado.", "Too many unknown words."),
            pair("Perro.", "Too short."),
        ];
        let picked = pick(&pairs, &linker, &HashSet::new());
        assert_eq!(picked.len(), 1);
        let ids: Vec<i64> = picked[0].links.iter().map(|l| l.word_id).collect();
        assert_eq!(ids, [1, 2, 3, 4]);
    }

    #[test]
    fn links_record_their_token_and_quality() {
        let mut words = family();
        words.push(word(700, "vino", "wine", &[]));
        words.push(word(
            60,
            "venir",
            "to come",
            &[("vino", "pretérito|él/ella/usted")],
        ));
        let linker = linker(&words);
        let pairs = [
            pair("Mi madre y mi padre.", "My mother and my father."),
            // nothing in the English says which "vino" this is
            pair("Mis padres y el vino.", "Dinner with the family."),
        ];
        let picked = pick(&pairs, &linker, &HashSet::new());
        assert_eq!(picked.len(), 2);
        assert_eq!(
            picked[0].links,
            [
                link(4, "y", 0),
                link(21, "mi", 0),
                link(PADRE, "padre", 0),
                link(MADRE, "madre", 0),
            ]
        );
        // "padres" is nobody's headword and the English shows neither parent:
        // both keep it, unconfirmed. "vino" is the noun's headword.
        assert_eq!(
            picked[1].links,
            [
                link(4, "y", 1),
                link(21, "mis", 1),
                link(PADRE, "padres", 1),
                link(MADRE, "padres", 1),
                link(700, "vino", 1),
            ]
        );
    }

    #[test]
    fn a_word_is_linked_by_its_first_token() {
        let linker = linker(&[
            word(
                2,
                "tener",
                "to have",
                &[("tengo", "presente|yo"), ("tienes", "presente|tú")],
            ),
            word(5, "lo", "it", &[]),
            word(6, "que", "that; than", &[]),
        ]);
        let picked = pick(
            &[pair("Tengo lo que tienes.", "I have what you have.")],
            &linker,
            &HashSet::new(),
        );
        assert_eq!(
            picked[0].links,
            [link(2, "tengo", 0), link(5, "lo", 1), link(6, "que", 1)]
        );
    }

    /// "Es un problema.", which a lesson asks about, was left out of a build:
    /// twelve others showed "problema" as well.
    #[test]
    fn a_sentence_that_tilde_quotes_is_picked_whatever_else_there_is() {
        let linker = linker(&[word(5, "perro", "dog", &[("perros", "plural")])]);
        let numbered = |n: usize| Pair {
            es: format!("perro {}", "perros ".repeat(n + 2)),
            en: format!("dog number {n}"),
            credit: Credit {
                source: "tatoeba",
                reference: n.to_string(),
                ..Credit::default()
            },
            ..Pair::default()
        };
        let pairs: Vec<Pair> = (0..15).map(numbered).collect();
        let quoted = HashSet::from(["14".to_string()]);
        let has = |picked: &[Picked], n: &str| picked.iter().any(|p| p.credit.reference == n);
        let without = pick(&pairs, &linker, &HashSet::new());
        let with = pick(&pairs, &linker, &quoted);
        assert!(!has(&without, "14") && has(&with, "14"));
        // and it takes the place of no other
        assert_eq!(with.len(), without.len() + 1);
    }

    #[test]
    fn sentences_written_with_vos_forms_are_not_picked() {
        let linker = linker(&[
            verb(
                15,
                "tener",
                "to have",
                &[("tienes", "presente|tú"), ("ten", "imperativo|tú")],
                &["tenés", "tené"],
            ),
            verb(900, "mamar", "to suckle", &[], &["mamá", "mamás"]),
            verb(
                950,
                "finar",
                "to die",
                &[("fines", "subjuntivo presente|tú")],
                &["finés"],
            ),
            verb(960, "charlar", "to chat", &[], &["charlés"]),
            word(400, "mamá", "mom", &[("mamás", "plural")]),
            word(500, "hambre", "hunger", &[]),
            word(21, "mi", "my", &[]),
            word(7, "fin", "end", &[("fines", "plural")]),
        ]);
        let voseo = |es: &str| linker.voseo(&tokens(es)).map(str::to_string);
        assert_eq!(voseo("¿Tenés hambre?"), Some("tenés".into()));
        assert_eq!(voseo("¿Tienes hambre?"), None);
        // written without its accent it is still nothing else
        assert_eq!(voseo("Tene cuidado, tenes hambre."), Some("tene".into()));
        // a vos form that is a word of its own, or another word's form, is that
        assert_eq!(voseo("Mi mamá tiene dos mamás."), None);
        // "fines" is found as written, so the vos form "finés" isn't asked
        assert_eq!(voseo("Con fines de lucro."), None);
        assert_eq!(voseo("No finés."), Some("finés".into()));
        // a name in curation/exclude.txt has no reading, so it is no vos form
        // either: "Charles" is not "vos charlés"
        assert_eq!(voseo("No charlés tanto."), Some("charlés".into()));
        assert_eq!(voseo("Charles tiene hambre."), None);

        let pairs = [
            pair("¿Tenés hambre, mamá?", "Are you hungry, mom?"),
            pair("¿Tienes hambre, mamá?", "Are you hungry, mom?"),
        ];
        let picked = pick(&pairs, &linker, &HashSet::new());
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].es, "¿Tienes hambre, mamá?");
        // "mamá" is mamar's vos form as well: a token that is a headword
        // belongs to that word
        let ids: Vec<i64> = picked[0].links.iter().map(|l| l.word_id).collect();
        assert_eq!(ids, [15, 400, 500]);
    }

    #[test]
    fn blocklisted_sentences_are_not_picked() {
        let linker = linker(&[
            word(8, "el", "the", &[]),
            word(
                300,
                "depender",
                "to depend",
                &[("depende", "presente|él/ella/usted")],
            ),
            word(900, "contexto", "context", &[]),
            word(7, "de", "of; from", &[("del", "")]),
        ]);
        let blocked = blocklist("# ungrammatical\n\n  Depende el contexto.\n");
        assert_eq!(blocked.len(), 1);
        let mut pairs = vec![
            pair("Depende el contexto.", "It depends on the context."),
            pair("DEPENDE el contexto. ", "It depends on the context."),
            pair("Depende del contexto.", "It depends on the context."),
        ];
        // without the list both spellings are one sentence, picked once
        assert_eq!(pick(&pairs, &linker, &HashSet::new()).len(), 2);
        assert!(not_found(&blocked, &pairs).is_empty());

        let out = take_unfit(&mut pairs, &blocked, &Unfit::default(), &linker);
        assert_eq!((out.pairs.len(), out.cost.len()), (2, 0));
        let picked = pick(&pairs, &linker, &HashSet::new());
        assert_eq!(picked.len(), 1);
        assert_eq!(picked[0].es, "Depende del contexto.");
        assert_eq!(not_found(&blocked, &pairs), ["depende el contexto."]);
    }

    #[test]
    fn a_pair_is_marked_or_taken_out_by_its_words() {
        let unfit = Unfit::parse("en out\tstabbed\nes out\tapuñal*\nen 18+\tnaked\n").unwrap();
        let linker = linker(&[
            word(1, "perro", "dog", &[]),
            rude(2, "perra", "bitch", &[]),
            rude(3, "cagar", "to shit", &[("cago", "presente|yo")]),
        ]);
        let mut pairs = vec![
            pair("Lo apuñalaron.", "They stuck a knife in him."),
            pair("Lo mataron en la playa.", "They stabbed him on the beach."),
            pair("Lo mataron en la playa.", "They killed him on the beach."),
            pair("Lo apuñalaron.", "They stabbed him."),
            pair("Bailaron en la playa.", "They danced naked on the beach."),
            pair("Me cago en todo.", "Damn it all."),
        ];
        let out = take_unfit(&mut pairs, &HashSet::new(), &unfit, &linker);
        assert_eq!(out.pairs.len(), 3);
        // only one translation of a sentence was at fault
        let left: Vec<(&str, bool)> = pairs.iter().map(|p| (p.en.as_str(), p.adult)).collect();
        assert_eq!(
            left,
            [
                ("They killed him on the beach.", false),
                ("They danced naked on the beach.", true),
                // nothing in the lists: the word itself is a rude one
                ("Damn it all.", true),
            ]
        );
        // each is counted once
        let cost: std::collections::BTreeMap<String, usize> = out.cost.into_iter().collect();
        assert_eq!(
            Vec::from_iter(cost),
            [("apuñal*".to_string(), 2), ("stabbed".to_string(), 1)]
        );
    }

    #[test]
    fn a_token_is_rude_only_where_it_is_the_rude_word() {
        let linker = linker(&[
            word(1, "polla", "chick", &[]),
            rude(2, "pollo", "dick", &[("polla", "feminine")]),
            rude(
                3,
                "correrse",
                "to cum",
                &[("corre", "presente|él/ella/usted")],
            ),
            word(
                4,
                "correr",
                "to run",
                &[("corre", "presente|él/ella/usted")],
            ),
        ]);
        let is_rude = |es: &str, en: &str| linker.rude(&tokens(es), &english_tokens(en));
        assert!(!is_rude("La polla corre.", "The chick runs."));
        assert!(is_rude("La polla.", "The dick."));
        assert!(!is_rude("Nada.", "The dick."));
    }

    #[test]
    fn sentences_for_the_adult_sessions_come_last_and_take_no_place() {
        let linker = linker(&[
            word(1, "el", "the", &[]),
            word(2, "banco", "bench", &[]),
            word(3, "ver", "to see", &[("veo", "presente|yo")]),
        ]);
        let mut pairs: Vec<Pair> = Vec::new();
        for i in 0..PER_WORD as usize + 1 {
            for (start, adult) in [("Veo el puto banco", true), ("Veo el banco", false)] {
                pairs.push(Pair {
                    adult,
                    ..pair(
                        &format!("{start} {}", "el ".repeat(i + 1)),
                        "The bench I see.",
                    )
                });
            }
        }
        let picked = pick(&pairs, &linker, &HashSet::new());
        let adult: Vec<bool> = picked.iter().map(|p| p.adult).collect();
        // of the plain ones as many as a word gets, and every other
        let (plain, all) = (PER_WORD as usize, 2 * PER_WORD as usize + 1);
        assert_eq!(adult.len(), all);
        assert!(!adult[..plain].contains(&true) && !adult[plain..].contains(&false));
    }

    #[test]
    fn what_stands_before_a_token_rules_readings_out() {
        let linker = linker(&[
            word(1, "nombre", "name", &[("nombres", "plural")]),
            word(
                2,
                "nombrar",
                "to name",
                &[("nombres", "subjuntivo presente|tú")],
            ),
            word(3, "corte", "cut", &[("cortes", "plural")]),
            word(
                4,
                "cortar",
                "to cut",
                &[("cortes", "subjuntivo presente|tú")],
            ),
            word(5, "romper", "to break", &[("roto", "participio|")]),
            word(6, "rotar", "to spin", &[("roto", "presente|yo")]),
        ]);
        let read = |es: &str, en: &str| {
            let toks = tokens(es);
            linker.link_in(&toks, toks.len() - 1, &english_tokens(en))
        };
        assert_eq!(read("Conozco sus nombres.", "I know their names."), [1]);
        assert_eq!(read("Que te nombres.", "Name yourself."), [2]);
        assert_eq!(read("¡Que no te cortes!", "Don't cut yourself!"), [4]);
        // after haber, only a participle
        assert_eq!(read("Le han roto.", "He was heartbroken."), [5]);
        // nothing to tell by: both, and neither is a good example then
        assert_eq!(read("Hay nombres.", "There are names."), [1, 2]);
    }

    #[test]
    fn a_capital_in_the_middle_of_a_sentence_is_a_name() {
        let named = |es: &str| {
            let mut all: Vec<String> = proper(es).into_iter().collect();
            all.sort();
            all
        };
        assert_eq!(named("A Ron le gusta el surf."), ["ron"]);
        assert_eq!(named("Es de los Estados Unidos."), ["estados", "unidos"]);
        // where a sentence begins every word has one
        assert!(named("¿Qué? ¡Nada! —Bueno —dijo. \"Ven\", y vino.").is_empty());
    }

    #[test]
    fn a_sentence_is_written_with_what_can_be_seen() {
        // a zero-width space: a dictation of it could never be right
        assert_eq!(
            tidy("Un paquete\u{200b} pesado\u{200b}."),
            "Un paquete pesado."
        );
        assert_eq!(tidy("  Ven  aquí , por favor"), "Ven aquí, por favor.");
        assert_eq!(tidy("¿Qué tal ?"), "¿Qué tal?");
    }

    #[test]
    fn a_pair_that_teaches_a_mistake_is_left_out() {
        let linker = linker(&[
            word(
                1,
                "tener",
                "to have",
                &[("tuvo", "pretérito|él/ella/usted")],
            ),
            word(2, "fácil", "easy", &[]),
            word(3, "el", "the", &[]),
            word(4, "ser", "to be", &[("es", "presente|él/ella/usted")]),
            word(5, "perro", "dog", &[]),
            word(6, "él", "he", &[]),
            word(
                7,
                "saber",
                "to know",
                &[("sabes", "presente|tú"), ("saberlo", "")],
            ),
        ]);
        let wrong = |es: &str, en: &str| flaw(&pair(es, en), &linker);
        for (es, en) in [
            ("Qué es?", "What is it?"),
            ("es fácil.", "It is easy."),
            ("Es facil.", "It is easy."),
            ("El tuvo un perro.", "He had a dog."),
            ("El no es fácil.", "He's not easy."),
            ("Cada sábado es fácil.", "Every Sunday is easy."),
            ("Mi salario es mensual.", "Mi salario es mensual."),
            // a word without its accent too, but not here
            ("¿Quienes son?", "Who are they?"),
            ("¿De donde es?", "Where is he from?"),
            ("¿Sabes cual es?", "Do you know which it is?"),
            ("Dime donde está.", "Tell me where it is."),
            ("Tu tuvo un perro.", "You had a dog."),
            ("Es fácil para mi.", "It is easy for me."),
            ("Habla por si mismo.", "He speaks for himself."),
            ("No se si es fácil.", "I don't know if it is easy."),
            ("El perro es mas fácil.", "The dog is easier."),
        ] {
            assert!(wrong(es, en).is_some(), "{es} = {en}");
        }
        for (es, en) in [
            ("Es fácil.", "It is easy."),
            ("El perro es fácil.", "He is an easy dog."),
            ("Él tuvo un perro.", "He had a dog."),
            ("El sábado es fácil.", "Saturday is easy."),
            ("¡Es fácil!", "It is easy!"),
            ("Es donde tuvo un perro.", "It is where he had a dog."),
            (
                "Quiero saberlo cuanto antes.",
                "I want to know as soon as possible.",
            ),
            ("Tu perro es fácil.", "Your dog is easy."),
            ("Mi perro no se pierde.", "My dog doesn't get lost."),
            ("Do, re, mi, fa.", "C, D, E, F."),
        ] {
            assert_eq!(wrong(es, en), None, "{es} = {en}");
        }
    }

    #[test]
    fn what_somebody_does_is_the_verb() {
        let linker = linker(&[
            word(1, "trabajo", "work, job", &[]),
            word(2, "trabajar", "to work", &[("trabajo", "presente|yo")]),
            word(3, "cuenta", "bill; account; count", &[]),
            word(
                4,
                "contar",
                "to count; to tell",
                &[("cuenta", "presente|él/ella/usted")],
            ),
            word(5, "persona", "person", &[]),
            word(6, "baile", "dance", &[]),
            word(
                7,
                "bailar",
                "to dance",
                &[("baile", "subjuntivo presente|yo")],
            ),
            word(8, "tener", "to have", &[("tengo", "presente|yo")]),
            word(9, "duda", "doubt", &[]),
            word(
                10,
                "dudar",
                "to doubt",
                &[("duda", "presente|él/ella/usted")],
            ),
        ]);
        let read =
            |es: &str, i: usize, en: &str| linker.link_in(&tokens(es), i, &english_tokens(en));
        assert_eq!(read("Trabajo en Milán.", 0, "I work in Milan."), [2]);
        assert_eq!(read("Hoy no trabajo.", 2, "I'm not working today."), [2]);
        assert_eq!(read("Tengo trabajo.", 1, "I have work."), [1]);
        assert_eq!(read("Es trabajo.", 1, "It is work."), [1]);
        assert_eq!(read("Cada persona cuenta.", 2, "Every person counts."), [4]);
        assert_eq!(read("Perdí la cuenta.", 2, "I've lost count."), [3]);
        assert_eq!(
            read("Deja que baile contigo.", 2, "Let me dance with you."),
            [7]
        );
        assert_eq!(read("Voy al baile.", 2, "I am going to the dance."), [6]);
        // one of his own in Spanish, more than one in English
        assert_eq!(read("No tengo duda.", 2, "I have no doubts."), [9]);
        assert_eq!(read("Tom duda.", 1, "Tom doubts it."), [10]);
    }

    #[test]
    fn a_rare_reading_gives_way_to_a_common_one() {
        // the English has the gloss of both: "conditions" is a form of each
        let mut words = vec![word(
            1,
            "condición",
            "condition",
            &[("condiciones", "plural")],
        )];
        let fillers: Vec<String> = (0..400).map(|i| format!("relleno{i}")).collect();
        for (i, name) in fillers.iter().enumerate() {
            words.push(word(100 + i as i64, name.clone().leak(), "filler", &[]));
        }
        words.push(word(
            2,
            "condicionar",
            "to condition",
            &[("condiciones", "subjuntivo presente|tú")],
        ));
        let linker = linker(&words);
        let en = english_tokens("I have two conditions.");
        assert_eq!(linker.link("condiciones", &en), [1]);
    }

    #[test]
    fn a_vos_command_with_a_pronoun_is_rioplatense_too() {
        let linker = linker(&[
            verb(
                1,
                "quedar",
                "to stay",
                &[("queda", "imperativo|tú"), ("quédate", "")],
                &["quedá"],
            ),
            verb(
                2,
                "tomar",
                "to take",
                &[("toma", "imperativo|tú")],
                &["tomá"],
            ),
            word(3, "tomate", "tomato", &[]),
        ]);
        assert_eq!(linker.voseo(&tokens("Quedate un rato.")), Some("quedate"));
        assert_eq!(linker.voseo(&tokens("Quédate un rato.")), None);
        assert_eq!(linker.voseo(&tokens("Un tomate, por favor.")), None);
    }

    #[test]
    fn what_is_said_otherwise_in_spain_comes_after_all_the_others() {
        let linker = linker(&[
            word(
                1,
                "comer",
                "to eat",
                &[("comí", "pretérito|yo"), ("he", "")],
            ),
            word(2, "libro", "book", &[]),
            word(3, "hoy", "today", &[]),
            word(4, "cuál", "which", &[]),
            word(5, "querer", "to want", &[("quieres", "presente|tú")]),
            word(6, "ayer", "yesterday", &[]),
            word(7, "solo", "only", &[("sólo", "")]),
        ]);
        let second = |es: &str, en: &str| second_choice(&tokens(es), &english_tokens(en), &linker);
        assert!(second("¿Cuál libro quieres?", "Which book do you want?"));
        assert!(!second("¿Cuál quieres?", "Which do you want?"));
        assert!(second("Hoy comí.", "I ate today."));
        assert!(!second("Ayer comí.", "I ate yesterday."));
        assert!(second("Ya comí.", "I already ate."));
        assert!(!second("Ya comí ayer.", "Well, I ate yesterday."));
        assert!(second("Sólo comí un libro.", "I only ate one book."));
        assert!(!second("Solo comí un libro.", "I only ate one book."));
        // curation/not_from_spain.txt, by its English too
        assert!(second("Voy a la preparatoria.", "I go to high school."));
        assert!(!second("La clase preparatoria.", "The preparatory class."));
    }

    #[test]
    fn a_name_is_no_word_to_know() {
        let linker = linker(&[
            word(1, "ser", "to be", &[("es", "presente|él/ella/usted")]),
            word(2, "inspector", "inspector", &[]),
        ]);
        let es = |pairs: &[Pair]| -> Vec<String> {
            let picked = pick(pairs, &linker, &HashSet::new());
            picked.into_iter().map(|p| p.es).collect()
        };
        // one word in three is not in the dictionary: a name can be read all
        // the same, any other word can't
        let named = [pair("Tom es inspector.", "Tom is an inspector.")];
        assert_eq!(es(&named), ["Tom es inspector."]);
        assert!(es(&[pair("Es nunca inspector.", "He is never an inspector.")]).is_empty());
    }

    #[test]
    fn examples_that_show_the_meaning_are_picked_before_any_others() {
        let linker = linker(&[
            word(1, "banco", "bank", &[]),
            word(2, "el", "the", &[]),
            word(3, "ver", "to see", &[("veo", "presente|yo")]),
        ]);
        // as many as a word gets of each kind, those about a bench shorter
        let mut pairs: Vec<Pair> = Vec::new();
        for i in 0..PER_WORD as usize {
            pairs.push(pair(
                &format!("Veo el banco {}", "el ".repeat(i + 1)),
                "I see the bench.",
            ));
            pairs.push(pair(
                &format!("El banco veo {}", "el ".repeat(i + 2)),
                "I see the bank.",
            ));
        }
        // and one too short for the app to show, which takes nobody's place
        pairs.push(pair("Veo el banco.", "I see the bank."));
        let picked = pick(&pairs, &linker, &HashSet::new());
        let bank = picked.iter().filter(|p| p.en == "I see the bank.").count();
        assert_eq!(bank, PER_WORD as usize);
        assert!(picked.iter().all(|p| p.es != "Veo el banco."));
    }

    #[test]
    fn a_sentence_with_a_word_that_normal_sessions_do_not_teach_comes_last() {
        let mut culo = word(30, "culo", "arse", &[]);
        culo.untaught = true;
        // "pavo" is a turkey, and a flagged word too: a reading that isn't
        // flagged is enough for a token to be an ordinary one
        let mut pavo = word(31, "pavo", "idiot", &[]);
        pavo.untaught = true;
        // Spain says "ordenador"
        let mut computadora = word(32, "computadora", "computer", &[]);
        computadora.untaught = true;
        let linker = linker(&[
            word(
                1,
                "besar",
                "to kiss",
                &[("bésame", ""), ("besa", "presente|él/ella/usted")],
            ),
            word(2, "mi", "my", &[]),
            word(3, "mano", "hand", &[]),
            word(4, "el", "the", &[("la", "feminine")]),
            word(5, "pavo", "turkey", &[]),
            culo,
            pavo,
            computadora,
        ]);
        let pairs = [
            pair("Bésame el culo.", "Kiss my arse."),
            pair("Besa la computadora.", "He kisses the computer."),
            pair("Besa el pavo...", "He kisses the turkey."),
            pair("Bésame la mano.", "Kiss my hand."),
        ];
        let picked = pick(&pairs, &linker, &HashSet::new());
        let picked: Vec<&str> = picked.iter().map(|p| p.es.as_str()).collect();
        // the first two would otherwise lead: they are as short as the
        // others, all their words are known, and they come first in the file
        assert_eq!(
            picked,
            [
                "Besa el pavo...",
                "Bésame la mano.",
                "Bésame el culo.",
                "Besa la computadora."
            ]
        );
        // each is still an example, of the flagged word too
        assert!(linker.unsuitable(&tokens("Bésame el culo.")));
        assert!(!linker.unsuitable(&tokens("Besa el pavo...")));
    }
}
