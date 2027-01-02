//! What somebody has read, and found right. Nothing else reaches a player: a
//! sentence that nobody read stays out, and a word, a set phrase or a pair of
//! synonyms that nobody read stops the build. How they are read, and by whom:
//! docs/WORD_CHECK.md.
//!
//! What was read is kept by its fingerprint (see `mark`), so a text that
//! changes in any way is one that nobody has read.
//!
//! `curation/read_sentences.tsv` has one sentence to a line: its mark, and for
//! one that isn't to be shown a tab and what is wrong with it. A mark can be
//! of a Spanish sentence with its English, or, for a mistake in the Spanish,
//! of the Spanish alone, whatever English it comes with.
//! `curation/read_cards.tsv` has the words, the phrases and the synonyms: what
//! it is, a tab, and its mark.

use crate::lexicon::{Lemma, Synonym};
use crate::phrases::Kept;
use crate::sentences::Pair;
use sha2::{Digest, Sha256};
use std::collections::{BTreeMap, BTreeSet, HashMap, HashSet};
use std::path::{Path, PathBuf};

/// What a reader writes next to what is right.
const RIGHT: &str = "ok";
/// What can be wrong with a sentence, and whether that is so whatever its
/// English is.
pub const WRONG: [(&str, bool); 4] = [
    ("english", false),
    ("spanish", true),
    ("latam", true),
    ("unfit", true),
];

/// The fingerprint of a text that has these parts.
pub fn mark(parts: &[&str]) -> String {
    let hash = Sha256::digest(parts.join("\t").as_bytes());
    hash[..6].iter().map(|byte| format!("{byte:02x}")).collect()
}

#[derive(Debug, PartialEq)]
pub enum Reading {
    Right,
    Wrong,
    Never,
}

/// A word, a phrase or a pair of synonyms, as the app shows it: what it is
/// ("casa", "echar de menos", "casa = hogar") and everything that is said of it.
#[derive(Debug, Clone, PartialEq)]
pub struct Card {
    pub name: String,
    pub says: Vec<String>,
}

impl Card {
    pub fn new(name: impl Into<String>, says: &[&str]) -> Card {
        Card {
            name: name.into(),
            says: says.iter().map(|s| s.to_string()).collect(),
        }
    }

    fn mark(&self) -> String {
        let parts: Vec<&str> = std::iter::once(self.name.as_str())
            .chain(self.says.iter().map(String::as_str))
            .collect();
        mark(&parts)
    }
}

#[derive(Default)]
pub struct Ledger {
    /// Mark → what is wrong, or "" for nothing.
    sentences: BTreeMap<String, String>,
    /// (Name, mark).
    cards: BTreeSet<(String, String)>,
}

const SENTENCES: &str = "\
# The example sentences that were read: the mark of each, and what is wrong
# with those that are not to be shown. Written by the pipeline (--read); what
# a mark is of, and how they are read, is in docs/WORD_CHECK.md.
";
const CARDS: &str = "\
# The words, set phrases and synonyms that were read and found right, and the
# mark of what was said of them then. Written by the pipeline (--read); how
# they are read is in docs/WORD_CHECK.md.
";

impl Ledger {
    pub fn parse(sentences: &str, cards: &str) -> Result<Ledger, String> {
        let rows = |text: &str| -> Vec<(String, String)> {
            text.lines()
                .filter(|l| !l.starts_with('#') && !l.is_empty())
                .map(|l| l.split_once('\t').unwrap_or((l, "")))
                .map(|(a, b)| (a.to_string(), b.to_string()))
                .collect()
        };
        let is_mark = |s: &str| s.len() == 12 && s.chars().all(|c| c.is_ascii_hexdigit());
        let sentences: BTreeMap<String, String> = rows(sentences).into_iter().collect();
        for (mark, wrong) in &sentences {
            if !is_mark(mark) || !wrong.is_empty() && !WRONG.iter().any(|(w, _)| w == wrong) {
                return Err(format!("read_sentences.tsv: {mark:?} {wrong:?}"));
            }
        }
        let cards: BTreeSet<(String, String)> = rows(cards).into_iter().collect();
        if let Some((name, mark)) = cards.iter().find(|(_, mark)| !is_mark(mark)) {
            return Err(format!("read_cards.tsv: {name:?} {mark:?}"));
        }
        Ok(Ledger { sentences, cards })
    }

    /// From `curation/`.
    pub fn load(curation: &Path) -> Result<Ledger, String> {
        let [sentences, cards] = files(curation).map(|path| {
            std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))
        });
        Ledger::parse(&sentences?, &cards?)
    }

    fn save(&self, curation: &Path) -> Result<(), String> {
        let mut sentences = SENTENCES.to_string();
        for (mark, wrong) in &self.sentences {
            sentences += mark;
            if !wrong.is_empty() {
                sentences += "\t";
                sentences += wrong;
            }
            sentences += "\n";
        }
        let mut cards = CARDS.to_string();
        for (name, mark) in &self.cards {
            cards += &format!("{name}\t{mark}\n");
        }
        for (path, text) in files(curation).iter().zip([sentences, cards]) {
            std::fs::write(path, text).map_err(|e| format!("write {}: {e}", path.display()))?;
        }
        Ok(())
    }

    pub fn sentence(&self, es: &str, en: &str) -> Reading {
        let found = [mark(&[es, en]), mark(&[es])].map(|m| self.sentences.get(&m));
        match found {
            [None, None] => Reading::Never,
            found if found.iter().flatten().any(|wrong| !wrong.is_empty()) => Reading::Wrong,
            _ => Reading::Right,
        }
    }

    pub fn has_card(&self, card: &Card) -> bool {
        self.cards.contains(&(card.name.clone(), card.mark()))
    }

    /// Takes in what readers wrote into the files of `unread` (see
    /// `to_read`): "ok" or what is wrong, in the last column. Gives back the
    /// rows that can't be taken in: cards with something wrong, which are to
    /// be mended in `curation/`, and rows without a word from a reader.
    fn take_in(&mut self, sentences: &str, cards: &str) -> (usize, Vec<String>) {
        let mut taken = 0;
        let mut left = Vec::new();
        let rows = |text: &str| -> Vec<Vec<String>> {
            text.lines()
                .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
                .map(|l| l.split('\t').map(|f| f.trim().to_string()).collect())
                .collect()
        };
        let mut sentences = rows(sentences);
        // what is right first: then a mistake in the Spanish that is found
        // here counts for its other translations too, and one that was found
        // before, and is none after all, doesn't
        sentences.sort_by_key(|row| row.last().is_none_or(|verdict| verdict != RIGHT));
        for row in sentences {
            let [es, en, verdict] = &row[..] else {
                left.push(row.join("\t"));
                continue;
            };
            let whole = mark(&[es, en]);
            match WRONG.iter().find(|(wrong, _)| wrong == verdict) {
                Some((wrong, whatever_the_english)) => {
                    self.sentences.insert(whole, wrong.to_string());
                    if *whatever_the_english {
                        self.sentences.insert(mark(&[es]), wrong.to_string());
                    }
                }
                None if verdict == RIGHT => {
                    self.sentences.insert(whole, String::new());
                    self.sentences.remove(&mark(&[es]));
                }
                None => {
                    left.push(row.join("\t"));
                    continue;
                }
            }
            taken += 1;
        }
        let cards = rows(cards);
        // a card that is read again is another one now: what was said of it
        // before is of no use. Two words can share two meanings
        let names: HashSet<&String> = (cards.iter())
            .filter_map(|row| row.first().filter(|name| !name.contains(" = ")))
            .collect();
        self.cards.retain(|(name, _)| !names.contains(name));
        for mut row in cards {
            if row.len() > 2 && row.last().is_some_and(|verdict| verdict == RIGHT) {
                row.pop();
                let card = Card {
                    name: row.remove(0),
                    says: row,
                };
                self.cards.insert((card.name.clone(), card.mark()));
                taken += 1;
            } else {
                left.push(row.join("\t"));
            }
        }
        (taken, left)
    }
}

fn files(curation: &Path) -> [PathBuf; 2] {
    ["read_sentences.tsv", "read_cards.tsv"].map(|name| curation.join(name))
}

/// The names of the files for readers.
const TO_READ: [&str; 2] = ["sentences.tsv", "cards.tsv"];

/// What `take_unread` took.
pub struct TakenOut {
    pub pairs: Vec<Pair>,
    pub wrong: usize,
    pub unread: usize,
}

/// Takes the sentences out of `pairs` that a reader found wrong, and those
/// that nobody has read, unless they are to be read now (`let_in`).
pub fn take_unread(pairs: &mut Vec<Pair>, ledger: &Ledger, let_in: bool) -> TakenOut {
    let mut out = TakenOut {
        pairs: Vec::new(),
        wrong: 0,
        unread: 0,
    };
    for pair in std::mem::take(pairs) {
        let reading = ledger.sentence(&pair.es, &pair.en);
        out.wrong += usize::from(reading == Reading::Wrong);
        out.unread += usize::from(reading == Reading::Never);
        match reading {
            Reading::Right => pairs.push(pair),
            Reading::Never if let_in => pairs.push(pair),
            _ => out.pairs.push(pair),
        }
    }
    out
}

/// Everything but the sentences that a player is taught: the words, the set
/// phrases and the synonyms, with all that is said of each. `ids[i]` is the id
/// of `words[i]`.
pub fn cards(
    words: &[Lemma],
    ids: &[i64],
    phrases: &[Kept],
    synonyms: &[(i64, Vec<Synonym>)],
) -> Vec<Card> {
    let name: HashMap<i64, &str> = (ids.iter().copied())
        .zip(words.iter().map(|w| w.lemma.as_str()))
        .collect();
    let mark = |rude: bool| if rude { "18+" } else { "-" };
    let words = words.iter().map(|w| {
        let marks = [w.register, w.region];
        let marks: Vec<&str> = marks.into_iter().flatten().collect();
        let marks = if marks.is_empty() {
            "-".into()
        } else {
            marks.join(" ")
        };
        let definition = w.gloss_es.as_deref().unwrap_or("-");
        let article = w.article.unwrap_or("-");
        Card::new(
            w.lemma.as_str(),
            &[article, &w.pos, &marks, &w.gloss, definition],
        )
    });
    let phrases = phrases.iter().map(|p| {
        let example = [p.example.es.as_str(), p.example.en.as_str()];
        Card::new(
            p.text.as_str(),
            &[mark(p.adult), &p.gloss, example[0], example[1]],
        )
    });
    let synonyms = synonyms.iter().flat_map(|(id, others)| {
        let name = &name;
        (others.iter()).map(move |other| (name[id], name[&other.id], other.meaning.as_str()))
    });
    let synonyms = synonyms.map(|(a, b, meaning)| Card::new(format!("{a} = {b}"), &[meaning]));
    words.chain(phrases).chain(synonyms).collect()
}

/// Writes what nobody has read into `dir`, for readers to fill in the last
/// column.
pub fn to_read<'a>(
    dir: &Path,
    ledger: &Ledger,
    sentences: impl Iterator<Item = (&'a str, &'a str)>,
    cards: &[Card],
) -> Result<(), String> {
    let kinds: Vec<&str> = WRONG.iter().map(|(wrong, _)| *wrong).collect();
    let mut texts = [
        format!(
            "# Spanish, English, and \"ok\" or one of: {}\n",
            kinds.join(" ")
        ),
        "# What it is, all that is said of it, and \"ok\". What is wrong is mended in curation/\n"
            .to_string(),
    ];
    let mut listed: HashSet<(&str, &str)> = HashSet::new();
    for (es, en) in sentences {
        if ledger.sentence(es, en) == Reading::Never && listed.insert((es, en)) {
            texts[0] += &format!("{es}\t{en}\t\n");
        }
    }
    let unread: Vec<&Card> = cards.iter().filter(|card| !ledger.has_card(card)).collect();
    for card in &unread {
        texts[1] += &format!("{}\t{}\t\n", card.name, card.says.join("\t"));
    }
    std::fs::create_dir_all(dir).map_err(|e| format!("write {}: {e}", dir.display()))?;
    for (name, text) in TO_READ.iter().zip(texts) {
        let path = dir.join(name);
        std::fs::write(&path, text).map_err(|e| format!("write {}: {e}", path.display()))?;
    }
    println!(
        "to be read: {} sentences and {} cards, in {}",
        listed.len(),
        unread.len(),
        dir.display()
    );
    Ok(())
}

/// `--read DIR`: takes in what was read, and says what wasn't.
pub fn record(dir: &Path, curation: &Path) -> Result<(), String> {
    let text = |name: &str| {
        let path = dir.join(name);
        std::fs::read_to_string(&path).map_err(|e| format!("read {}: {e}", path.display()))
    };
    let mut ledger = Ledger::load(curation)?;
    let (taken, left) = ledger.take_in(&text(TO_READ[0])?, &text(TO_READ[1])?);
    ledger.save(curation)?;
    println!("taken in: {taken}");
    if !left.is_empty() {
        println!("not taken in, for want of an \"ok\": {}", left.len());
        for row in left {
            println!("  {row}");
        }
    }
    Ok(())
}

/// An error that names the cards nobody has read.
pub fn all_read(ledger: &Ledger, cards: &[Card]) -> Result<(), String> {
    let unread: Vec<String> = cards
        .iter()
        .filter(|card| !ledger.has_card(card))
        .map(|card| format!("{}: {}", card.name, card.says.join(" | ")))
        .collect();
    if unread.is_empty() {
        return Ok(());
    }
    Err(format!(
        "nobody has read these {} words, phrases and synonyms as they are now (docs/WORD_CHECK.md \
         says how it is done; --unread writes them to a file):\n  {}",
        unread.len(),
        unread[..unread.len().min(40)].join("\n  ")
    ))
}

/// Our own English for sentences whose translation was wrong, or too polite
/// for what the Spanish says (`curation/english.tsv`): Spanish, tab, English.
/// Each pair with that Spanish gets it, and no longer names the translator.
/// An error for a sentence that no source has.
pub fn translate(
    pairs: &mut [Pair],
    ours: impl Iterator<Item = (&'static str, &'static str)>,
) -> Result<(), String> {
    let ours: HashMap<&str, &str> = ours.collect();
    let mut found: HashSet<&str> = HashSet::new();
    for pair in pairs {
        if let Some((es, en)) = ours.get_key_value(pair.es.as_str()) {
            found.insert(es);
            pair.en = en.to_string();
            pair.credit.en_reference.clear();
            pair.credit.en_author.clear();
        }
    }
    let mut missing: Vec<&&str> = ours.keys().filter(|es| !found.contains(*es)).collect();
    missing.sort();
    match missing.is_empty() {
        true => Ok(()),
        false => Err(format!("english.tsv: no source has {missing:?}")),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn pair(es: &str, en: &str) -> Pair {
        Pair {
            es: es.into(),
            en: en.into(),
            credit: Default::default(),
            adult: false,
        }
    }

    #[test]
    fn a_text_that_changed_is_one_that_nobody_read() {
        let mut ledger = Ledger::default();
        let cards = "casa\tla\thouse, home\tok\nsol\tel\tson\twrong: sun\nmar\tel\tsea\t\n";
        let sentences = "Hola, Ana.\tHello, Ana.\tok\n\
             Estoy en casa.\tI'm at work.\tenglish\n\
             Manejo mi carro.\tI drive my car.\tlatam\n\
             Sin leer.\tUnread.\t\n";
        let (taken, left) = ledger.take_in(sentences, cards);
        // what is wrong on a card is mended, and then read again
        assert_eq!(taken, 4);
        assert_eq!(left.len(), 3, "{left:?}");

        use Reading::{Never, Right, Wrong};
        for (es, en, reading) in [
            ("Hola, Ana.", "Hello, Ana.", Right),
            ("Hola, Ana.", "Hello, Anna.", Never),
            ("¡Hola, Ana!", "Hello, Ana.", Never),
            ("Estoy en casa.", "I'm at work.", Wrong),
            ("Estoy en casa.", "I'm at home.", Never),
            // the Spanish is not Spain's, whatever the English
            ("Manejo mi carro.", "I drive my car.", Wrong),
            ("Manejo mi carro.", "I'm driving my car.", Wrong),
            ("Sin leer.", "Unread.", Never),
        ] {
            assert_eq!(ledger.sentence(es, en), reading, "{es} {en}");
        }
        // read again, and right for a word that only America has
        let again = "Manejo mi carro.\tI drive my car.\tok\n\
             ¡Hola, Ana!\tHi, Ana!\tspanish\n¡Hola, Ana!\tHello, Ana!\tok\n";
        ledger.take_in(again, "");
        for (es, en, reading) in [
            ("Manejo mi carro.", "I drive my car.", Right),
            ("Manejo mi carro.", "I'm driving my car.", Never),
            ("¡Hola, Ana!", "Hello, Ana!", Wrong),
        ] {
            assert_eq!(ledger.sentence(es, en), reading, "{es} {en}");
        }

        let casa = Card::new("casa", &["la", "house, home"]);
        assert!(ledger.has_card(&casa));
        assert!(!ledger.has_card(&Card::new("casa", &["el", "house, home"])));
        assert!(!ledger.has_card(&Card::new("sol", &["el", "son"])));

        assert!(all_read(&ledger, std::slice::from_ref(&casa)).is_ok());
        let error = all_read(&ledger, &[casa, Card::new("sol", &["el", "sun"])]).unwrap_err();
        assert!(error.contains("these 1 ") && error.contains("sol: el | sun"));
    }

    #[test]
    fn what_was_read_is_there_again_after_it_was_saved() {
        let dir = std::env::temp_dir().join(format!("tilde-read-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let mut ledger = Ledger::default();
        ledger.take_in("A.\tA.\tok\nB.\tC.\tspanish\n", "a\tb\tok\nc\td\tok\n");
        ledger.save(&dir).unwrap();
        let again = Ledger::load(&dir).unwrap();
        assert_eq!(again.sentences, ledger.sentences);
        assert_eq!(again.cards, ledger.cards);

        // and through the files that the readers get
        let unread = dir.join("unread");
        let card = Card::new("ya", &["already"]);
        let sentences = [
            ("A.", "A."),
            ("Ya voy.", "I'm coming."),
            ("Ya voy.", "I'm coming."),
        ];
        to_read(
            &unread,
            &again,
            sentences.into_iter(),
            std::slice::from_ref(&card),
        )
        .unwrap();
        for name in TO_READ {
            let path = unread.join(name);
            let text = std::fs::read_to_string(&path).unwrap();
            assert_eq!(text.lines().count(), 2, "what was read, or twice: {text}");
            std::fs::write(&path, text.replace("\t\n", "\tok\n")).unwrap();
        }
        record(&unread, &dir).unwrap();
        let again = Ledger::load(&dir).unwrap();
        assert_eq!(again.sentence("Ya voy.", "I'm coming."), Reading::Right);
        assert!(again.has_card(&card));
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_ledger_with_a_mistake_in_it_is_an_error() {
        for (sentences, cards) in [("zz\n", ""), ("0123456789ab\tugly\n", ""), ("", "casa\n")] {
            assert!(Ledger::parse(sentences, cards).is_err());
        }
    }

    #[test]
    fn our_own_english_takes_the_place_of_the_translation() {
        let mut pairs = [pair("¡Joder!", "Gosh!"), pair("Ya.", "Yes.")];
        pairs[0].credit.en_author = "somebody".into();
        translate(&mut pairs, [("¡Joder!", "Fuck!")].into_iter()).unwrap();
        assert_eq!(pairs[0].en, "Fuck!");
        assert_eq!(pairs[0].credit.en_author, "");
        assert_eq!(pairs[1].en, "Yes.");
        assert!(translate(&mut pairs, [("Nada.", "Nothing.")].into_iter()).is_err());
    }
}
