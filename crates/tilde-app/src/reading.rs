//! Which example sentences a player can read: those made only of words they
//! have met, in tenses they have open.
//!
//! What a sentence asks of its reader doesn't depend on the player, so it is
//! worked out once for all of them (`ReadingIndex`, on first use) and then
//! held against what this one knows (`Reader`, one for each session). So it is
//! with the set phrases ("echar de menos") and the sentences that use them.

use crate::adults;
use crate::phrases::{self, Finder, Shape};
use crate::tenses::TenseSet;
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use std::ops::Range;
use tilde_core::srt::strip_accents;
use tilde_core::types::Phrase;

/// (byte offset, word) for each run of letters in `s`.
pub(crate) fn words_in(s: &str) -> Vec<(usize, &str)> {
    let mut out = Vec::new();
    let mut start = None;
    for (i, c) in s.char_indices() {
        if c.is_alphabetic() {
            start.get_or_insert(i);
        } else if let Some(st) = start.take() {
            out.push((st, &s[st..i]));
        }
    }
    if let Some(st) = start {
        out.push((st, &s[st..]));
    }
    out
}

/// One way to understand a token, and what it takes.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
struct Reading {
    /// Every one of these has been met: the word, and the pronouns that are
    /// written onto it ("dámelo").
    words: Vec<i64>,
    /// One of these is open, if there are any: "hablamos" is the present and
    /// the pretérito, "casa" is no tense at all.
    one_of: TenseSet,
    /// All of these are open: the perfecto, for "he" before a participle.
    all_of: TenseSet,
}

/// Lists of numbers, end to end: a `Vec` each would weigh more than what is
/// in them.
#[derive(Default)]
struct Lists {
    ends: Vec<u32>,
    items: Vec<u32>,
}

impl Lists {
    fn push(&mut self, list: impl IntoIterator<Item = u32>) {
        self.items.extend(list);
        self.ends.push(self.items.len() as u32);
    }

    fn get(&self, i: usize) -> &[u32] {
        let start = if i == 0 { 0 } else { self.ends[i - 1] as usize };
        &self.items[start..self.ends[i] as usize]
    }

    fn len(&self) -> usize {
        self.ends.len()
    }

    /// The same the other way round: for each of `n` numbers, the lists it is
    /// in.
    fn turned(&self, n: usize) -> Lists {
        let mut ends = vec![0u32; n];
        for item in &self.items {
            ends[*item as usize] += 1;
        }
        let mut sum = 0;
        for end in &mut ends {
            sum += *end;
            *end = sum;
        }
        let mut next: Vec<u32> = (0..n).map(|i| if i == 0 { 0 } else { ends[i - 1] }).collect();
        let mut items = vec![0u32; self.items.len()];
        for list in 0..self.len() {
            for item in self.get(list) {
                let at = &mut next[*item as usize];
                items[*at as usize] = list as u32;
                *at += 1;
            }
        }
        Lists { ends, items }
    }
}

/// An example sentence, as far as choosing one goes.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Candidate {
    pub sentence_id: i64,
    pub words: usize,
    pub chars: usize,
}

/// A set phrase, and where it is used.
pub struct SetPhrase {
    pub phrase: Phrase,
    /// The words it is about, commonest first.
    pub words: Vec<i64>,
    pub shape: Shape,
    /// "echar", for "echar de menos": it starts with this verb, in any form.
    pub verb: Option<String>,
    /// It is for adults only.
    pub adult: bool,
    /// Its own text, as a sentence: a player who can read that has met it.
    text: u32,
    /// The sentences that have it: its own example, then the dictionary's,
    /// easiest first.
    uses: Vec<Use>,
}

/// A sentence that has a set phrase.
#[derive(Debug, Clone, PartialEq, Eq)]
struct Use {
    row: u32,
    /// Where in it the phrase is, in bytes. Not known of an example that has
    /// it in another order, or with something in between.
    at: Option<Range<usize>>,
}

/// Who a sentence is for (see `crate::adults`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord)]
enum For {
    Everybody,
    Adults,
    /// It has a slur in it: nothing to practise with.
    Nobody,
}

/// What every example sentence asks of its reader.
pub struct ReadingIndex {
    /// The sentences, easiest first, as the dictionary numbers them. After
    /// them, with numbers below zero, what the set phrases bring: their own
    /// texts, and the examples that are in no other list.
    sentences: Vec<Candidate>,
    /// What each is made of, by number in `kinds`: a token that can be
    /// understood in the same ways as another is the same kind. Each kind
    /// once, and names left out: there is nothing to know about "Tom".
    made_of: Lists,
    found_in: Lists,
    whose: Vec<For>,
    /// The words that are only for adults.
    adult_words: HashSet<i64>,
    /// The ways to understand each kind. None at all for a token that nobody
    /// can explain (a misspelling, a word that isn't in the dictionary).
    kinds: Vec<Vec<Reading>>,
    kinds_of: HashMap<i64, Vec<u32>>,
    /// The sentences that are an example of a word, easiest first, those
    /// whose English shows the word's meaning apart from the others. A
    /// sentence of one word only is no example.
    examples_of: HashMap<i64, [Vec<u32>; 2]>,
    /// The set phrases that are asked about, commonest first.
    phrases: Vec<SetPhrase>,
    /// What the rows after the dictionary's sentences say, in Spanish and in
    /// English.
    brought: Vec<(String, String)>,
}

/// What `forms` says of one written form of a word.
#[derive(Debug, Clone, Default)]
struct Analysis {
    word: i64,
    /// It can be this word in no tense: the word itself, a plural, an
    /// infinitive, a gerund, a participle.
    plain: bool,
    tenses: TenseSet,
    /// "escucha", which is "listen!" and "they listen".
    command: bool,
    /// "hablamos", which is "we spoke" and "we speak".
    we_did: bool,
    participle: bool,
}

/// The pronouns that are written onto the end of a verb.
const ATTACHED: [&str; 11] = ["nos", "los", "las", "les", "me", "te", "se", "lo", "la", "le", "os"];

/// English verbs that start a question, and so say nothing about commands.
const AUXILIARIES: [&str; 4] = ["be", "do", "have", "let"];

struct Words {
    lemma: HashMap<i64, String>,
    by_lemma: HashMap<String, i64>,
    verbs: HashSet<i64>,
    /// The verbs the English glosses are written with: "to look at" → "look".
    english_verbs: HashSet<String>,
    /// Those for adults only.
    adult: HashSet<i64>,
}

impl Words {
    fn read(conn: &Connection) -> rusqlite::Result<Words> {
        let mut words = Words {
            lemma: HashMap::new(),
            by_lemma: HashMap::new(),
            verbs: HashSet::new(),
            english_verbs: HashSet::new(),
            adult: HashSet::new(),
        };
        let mut stmt = conn.prepare("SELECT id, lemma, pos IS 'verb', gloss_en, register IS NOT NULL FROM words")?;
        let mut rows = stmt.query([])?;
        while let Some(r) = rows.next()? {
            let (id, lemma): (i64, String) = (r.get(0)?, r.get(1)?);
            if r.get(2)? {
                words.verbs.insert(id);
                let gloss: Option<String> = r.get(3)?;
                let heads = gloss.iter().flat_map(|g| g.split([';', ','])).filter_map(|part| part.trim().strip_prefix("to "));
                let heads = heads.filter_map(|part| part.split_whitespace().next()).filter(|head| !AUXILIARIES.contains(head));
                words.english_verbs.extend(heads.map(String::from));
            }
            if r.get(4)? {
                words.adult.insert(id);
            }
            words.by_lemma.insert(lemma.to_lowercase(), id);
            words.lemma.insert(id, lemma.to_lowercase());
        }
        Ok(words)
    }

    /// Whether the English tells somebody to do something: a verb with
    /// nobody before it, where a sentence or a part of one starts.
    fn is_command(&self, en: &str) -> bool {
        let mut starts = true;
        for (at, word) in words_in(en) {
            let word = word.to_lowercase();
            let before = en[..at].trim_end().chars().next_back();
            if (starts || before.is_none_or(|c| !c.is_alphanumeric() && c != '\'' && c != '’')) && self.english_verbs.contains(&word) {
                return true;
            }
            starts = matches!(word.as_str(), "and" | "please" | "just" | "then" | "always" | "never");
        }
        false
    }

    /// Whether what "we" do in the English is in the present: everything that
    /// it says of them, as the Spanish has one verb among those.
    fn we_do_now(&self, en: &str) -> bool {
        // what may come between "we" and what they do
        const BETWEEN: [&str; 21] = [
            "also", "always", "never", "often", "usually", "all", "both", "really", "still", "now", "just", "generally", "only",
            "sometimes", "normally", "rarely", "seldom", "hardly", "even", "already", "two",
        ];
        // "to found" and "to lay" are verbs, and "we found", "we lay" the past
        // of others
        const PASTS: [&str; 10] = ["found", "lay", "fell", "saw", "felt", "left", "wound", "ground", "bore", "bound"];
        // "we'll" too: what is arranged for tomorrow is in the present
        const PRESENT: [&str; 9] = ["are", "re", "do", "don", "have", "ve", "ll", "can", "will"];
        let words: Vec<String> = words_in(en).into_iter().map(|(_, w)| w.to_lowercase()).collect();
        let asks = |word: &str| matches!(word, "are" | "aren" | "do" | "don" | "shall" | "can" | "will");
        let mut said = words.iter().enumerate().filter_map(|(i, w)| {
            // "you and I", and not "I think we..."
            let is_we = w == "we" || (w == "i" && i > 1 && matches!(words[i - 1].as_str(), "and" | "or"));
            // "are we", "don't we"
            let asked = i > 0 && (asks(&words[i - 1]) || (i > 1 && words[i - 1] == "t" && asks(&words[i - 2])));
            let next = words[i + 1..].iter().map(String::as_str).find(|w| !BETWEEN.contains(w));
            let now = |w: &str| PRESENT.contains(&w) || (self.english_verbs.contains(w) && !PASTS.contains(&w));
            is_we.then(|| asked || next.is_some_and(now))
        });
        said.next().is_some_and(|first| first && said.all(|now| now))
    }
}

/// Every token of the sentences, once, with what `forms` says of it.
#[derive(Default)]
struct Vocabulary {
    number: HashMap<String, u32>,
    found: Vec<Vec<Analysis>>,
}

impl Vocabulary {
    fn add(&mut self, form: String) -> u32 {
        *self.number.entry(form).or_insert_with(|| {
            self.found.push(Vec::new());
            self.found.len() as u32 - 1
        })
    }
}

/// A token of a sentence: its number in the vocabulary, and where it starts.
struct Token {
    form: u32,
    offset: usize,
}

/// What the pipeline took a token of a sentence for.
struct Link {
    sentence: i64,
    word: i64,
    form: Option<u32>,
    /// 0 when the English shows the word's meaning.
    quality: i64,
}

impl ReadingIndex {
    /// Every set phrase that is asked about, commonest first.
    pub fn phrases(&self) -> &[SetPhrase] {
        &self.phrases
    }

    /// What a sentence says that is in no list of the dictionary's: an
    /// example that came with a set phrase.
    pub fn brought(&self, sentence_id: i64) -> Option<&(String, String)> {
        let of_words = self.sentences.len() - self.brought.len();
        self.brought.get(usize::try_from(-sentence_id).ok()?.checked_sub(of_words)?)
    }

    /// Reads every sentence of the dictionary, with every form in it.
    pub fn build(conn: &Connection) -> rusqlite::Result<ReadingIndex> {
        let words = Words::read(conn)?;

        // The lengths an example may have are those of `sentences_for_word`.
        let mut texts: Vec<(i64, String, String)> = conn
            .prepare("SELECT id, es, COALESCE(en, '') FROM sentences WHERE LENGTH(es) BETWEEN 15 AND 140 ORDER BY id")?
            .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?)))?
            .collect::<rusqlite::Result<_>>()?;
        let of_words = texts.len();
        let mut phrases = read_phrases(conn, &mut texts)?;
        let mut vocabulary = Vocabulary::default();
        let tokens: Vec<Vec<Token>> = texts
            .iter()
            .map(|(_, es, _)| {
                let tokens = words_in(es).into_iter();
                tokens.map(|(offset, token)| Token { form: vocabulary.add(token.to_lowercase()), offset }).collect()
            })
            .collect();
        let commands = read_forms(conn, &words, &mut vocabulary)?;
        let is_name = names_in(&texts, &tokens, &vocabulary);

        // Read as they lie and sorted here: SQLite would look each one up.
        let mut links: Vec<Link> = Vec::new();
        {
            let mut stmt = conn.prepare("SELECT sentence_id, word_id, form, quality FROM sentence_links")?;
            let mut rows = stmt.query([])?;
            while let Some(r) = rows.next()? {
                let form = vocabulary.number.get(r.get_ref(2)?.as_str()?).copied();
                links.push(Link { sentence: r.get(0)?, word: r.get(1)?, form, quality: r.get(3)? });
            }
        }
        // the words of a phrase, in its text and in the example it brings
        for phrase in &phrases {
            let brought = phrase.uses.iter().map(|u| u.row).filter(|row| *row as usize >= of_words);
            for row in brought.chain([phrase.text]) {
                let link = |word: &i64| Link { sentence: texts[row as usize].0, word: *word, form: None, quality: 0 };
                links.extend(phrase.words.iter().map(link));
            }
        }
        links.sort_unstable_by_key(|link| (link.sentence, link.word));
        let mut for_adults = adults::sentences(conn)?;
        for phrase in phrases.iter().filter(|phrase| phrase.adult) {
            let rows = phrase.uses.iter().map(|u| u.row).chain([phrase.text]);
            for_adults.extend(rows.map(|row| texts[row as usize].0));
        }

        let mut index = ReadingIndex {
            sentences: Vec::with_capacity(texts.len()),
            made_of: Lists::default(),
            found_in: Lists::default(),
            whose: Vec::with_capacity(texts.len()),
            adult_words: words.adult.clone(),
            kinds: Vec::new(),
            kinds_of: HashMap::new(),
            examples_of: HashMap::new(),
            phrases: Vec::new(),
            brought: texts[of_words..].iter().map(|(_, es, en)| (es.clone(), en.clone())).collect(),
        };
        let mut numbered: HashMap<Vec<Reading>, u32> = HashMap::new();
        let forms = Forms { words: &words, vocabulary: &vocabulary, commands: &commands, haber: words.by_lemma.get("haber").copied() };
        for ((id, es, en), tokens) in texts.iter().zip(&tokens) {
            let linked = &links[links.partition_point(|link| link.sentence < *id)..];
            let linked = &linked[..linked.partition_point(|link| link.sentence == *id)];
            let at = index.sentences.len() as u32;
            let mut kinds: Vec<u32> = Vec::new();
            for (i, _) in tokens.iter().enumerate().filter(|(_, token)| !is_name[token.form as usize]) {
                let readings = forms.readings(&Sentence { es, en, tokens, linked }, i);
                let kind = *numbered.entry(readings).or_insert_with_key(|readings| {
                    index.kinds.push(readings.clone());
                    index.kinds.len() as u32 - 1
                });
                if !kinds.contains(&kind) {
                    kinds.push(kind);
                }
            }
            // "Vaya, vaya, vaya." shows nothing of how a word is used
            if kinds.len() > 1 && *id >= 0 {
                for link in linked {
                    index.examples_of.entry(link.word).or_default()[usize::from(link.quality != 0)].push(at);
                }
            }
            let only_so = |is_so: &dyn Fn(&i64) -> bool| {
                let so = |kind: &u32| {
                    let readings = &index.kinds[*kind as usize];
                    !readings.is_empty() && readings.iter().all(|r| r.words.iter().any(is_so))
                };
                kinds.iter().any(so) || linked.iter().any(|link| is_so(&link.word))
            };
            index.whose.push(if only_so(&|word| words.adult.contains(word) && adults::is_slur(&words.lemma[word])) {
                For::Nobody
            } else if for_adults.contains(id) || only_so(&|word| words.adult.contains(word)) {
                For::Adults
            } else {
                For::Everybody
            });
            index.sentences.push(Candidate { sentence_id: *id, words: tokens.len(), chars: es.chars().count() });
            index.made_of.push(kinds);
        }
        for phrase in &mut phrases {
            phrase.adult |= index.whose[phrase.text as usize] != For::Everybody;
        }
        find_uses(&mut phrases, &texts, &tokens, &words, &vocabulary);
        index.phrases = phrases;
        index.found_in = index.made_of.turned(index.kinds.len());
        for (kind, readings) in index.kinds.iter().enumerate() {
            for word in readings.iter().flat_map(|r| &r.words) {
                let kinds = index.kinds_of.entry(*word).or_default();
                if kinds.last() != Some(&(kind as u32)) {
                    kinds.push(kind as u32);
                }
            }
        }
        Ok(index)
    }

    /// Whether a player who has `met` these words, with these tenses `open`,
    /// can read this sentence. Nobody can read one that isn't here.
    pub fn can_read(&self, sentence_id: i64, met: &HashSet<i64>, open: TenseSet) -> bool {
        let Ok(at) = self.sentences.binary_search_by_key(&sentence_id, |s| s.sentence_id) else { return false };
        self.made_of.get(at).iter().all(|kind| understood(&self.kinds[*kind as usize], |word| met.contains(&word), open))
    }

    /// The words it takes to read this sentence with these tenses `open`. A
    /// token that can be more than one word counts as the one that the player
    /// is nearest to having, of those whose tense is open.
    pub fn words_of(&self, sentence_id: i64, met: &HashSet<i64>, open: TenseSet) -> Vec<i64> {
        let Ok(at) = self.sentences.binary_search_by_key(&sentence_id, |s| s.sentence_id) else { return Vec::new() };
        let mut words: Vec<i64> = Vec::new();
        for kind in self.made_of.get(at) {
            let fits = |r: &&Reading| understood(std::slice::from_ref(*r), |_| true, open);
            let missing = |r: &&Reading| r.words.iter().filter(|word| !met.contains(word)).count();
            let nearest = self.kinds[*kind as usize].iter().filter(fits).min_by_key(missing);
            for word in nearest.into_iter().flat_map(|r| &r.words) {
                if !words.contains(word) {
                    words.push(*word);
                }
            }
        }
        words
    }
}

/// Whether one of these readings takes only words that are `met` and tenses
/// that are `open`.
fn understood(readings: &[Reading], met: impl Fn(i64) -> bool, open: TenseSet) -> bool {
    readings
        .iter()
        .any(|r| r.words.iter().all(|word| met(*word)) && (r.one_of.is_empty() || r.one_of.meets(open)) && open.has_all(r.all_of))
}

/// The set phrases to ask about, each with the example it came with. Their
/// texts are added to `texts`, and so are the examples that aren't there yet.
fn read_phrases(conn: &Connection, texts: &mut Vec<(i64, String, String)>) -> rusqlite::Result<Vec<SetPhrase>> {
    let mut words_of: HashMap<i64, Vec<(String, i64, Option<String>)>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT p.phrase_id, w.lemma, w.id, w.pos FROM phrase_words p JOIN words w ON w.id = p.word_id ORDER BY w.rank")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        words_of.entry(r.get(0)?).or_default().push((r.get(1)?, r.get(2)?, r.get(3)?));
    }
    let mut stmt = conn.prepare("SELECT id, es, gloss_en, example_es, example_en FROM phrases ORDER BY id")?;
    let all = stmt.query_map([], |r| {
        Ok(Phrase { id: r.get(0)?, es: r.get(1)?, gloss_en: r.get(2)?, example_es: r.get(3)?, example_en: r.get(4)?, credit: None })
    })?;
    let for_adults = adults::phrases(conn)?;
    let mut sentences: HashMap<String, u32> = texts.iter().zip(0..).map(|((_, es, _), at)| (es.clone(), at)).collect();
    let mut found = Vec::new();
    for phrase in all {
        let phrase = phrase?;
        let mut add = |es: &str, en: &str| {
            texts.push((-(texts.len() as i64), es.to_string(), en.to_string()));
            texts.len() as u32 - 1
        };
        let text = add(&phrase.es, &phrase.gloss_en);
        let example = phrase.example_es.as_ref().map(|es| {
            let english = phrase.example_en.as_deref().unwrap_or_default();
            *sentences.entry(es.clone()).or_insert_with(|| add(es, english))
        });
        let words = words_of.remove(&phrase.id).unwrap_or_default();
        let is = |pos: &'static str| {
            let words = &words;
            move |text: &str| words.iter().any(|(lemma, _, p)| p.as_deref() == Some(pos) && lemma.strip_suffix("se").unwrap_or(lemma) == text)
        };
        let verb = phrases::verb_of(&phrase.es, is("verb"));
        let shape = phrases::shape_of(&phrase.es, verb, is("noun"));
        found.push(SetPhrase {
            verb: verb.map(String::from),
            adult: for_adults.contains(&phrase.id),
            shape,
            words: words.iter().map(|(_, id, _)| *id).collect(),
            text,
            uses: example.map(|row| Use { row, at: None }).into_iter().collect(),
            phrase,
        });
    }
    Ok(found)
}

/// Looks through the sentences for the ones that have a set phrase, and whose
/// English says so.
fn find_uses(phrases: &mut [SetPhrase], texts: &[(i64, String, String)], tokens: &[Vec<Token>], words: &Words, vocabulary: &Vocabulary) {
    let mut finder = Finder::default();
    let mut forms_of: HashMap<i64, Vec<u32>> = HashMap::new();
    for (form, found) in vocabulary.found.iter().enumerate() {
        for analysis in found.iter().filter(|a| words.verbs.contains(&a.word)) {
            forms_of.entry(analysis.word).or_default().push(form as u32);
        }
    }
    for (i, phrase) in phrases.iter().enumerate() {
        let its: Vec<u32> = tokens[phrase.text as usize].iter().map(|token| token.form).collect();
        let [first, rest @ ..] = its.as_slice() else { continue };
        let verb = phrase.verb.as_ref().and_then(|verb| words.by_lemma.get(verb));
        let forms = verb.and_then(|verb| forms_of.get(verb)).into_iter().flatten().copied();
        finder.add(i, forms.filter(|form| form != first).chain([*first]), rest);
    }
    // "quiero decir" is a phrase, and no sentence with "querer decir" in it
    let own_texts: HashSet<u32> = phrases.iter().map(|p| p.text).collect();
    for (row, ((_, es, en), tokens)) in texts.iter().zip(tokens).enumerate() {
        if own_texts.contains(&(row as u32)) {
            continue;
        }
        let forms: Vec<u32> = tokens.iter().map(|token| token.form).collect();
        for (i, from, to) in finder.find(&forms) {
            let SetPhrase { phrase, verb, uses, .. } = &mut phrases[i];
            let last = tokens[to - 1].offset;
            let at = tokens[from].offset..last + words_in(&es[last..]).first().map_or(0, |(_, word)| word.len());
            if es[at.clone()].contains(|c: char| !c.is_alphabetic() && c != ' ') {
                continue;
            }
            if let Some(example) = uses.iter_mut().find(|u| u.row == row as u32) {
                example.at.get_or_insert(at);
            } else if phrases::shows(&phrase.gloss_en, verb.is_some(), en) {
                uses.push(Use { row: row as u32, at: Some(at) });
            }
        }
    }
}

/// Fills in what `forms` says of each token. Returns the commands of each
/// verb, without accents: the forms to look for under pronouns.
fn read_forms(conn: &Connection, words: &Words, vocabulary: &mut Vocabulary) -> rusqlite::Result<HashMap<i64, HashSet<String>>> {
    let mut commands: HashMap<i64, HashSet<String>> = HashMap::new();
    let mut stmt = conn.prepare("SELECT form, word_id, tag FROM forms ORDER BY form, word_id")?;
    let mut rows = stmt.query([])?;
    while let Some(r) = rows.next()? {
        let form = r.get_ref(0)?.as_str()?;
        let word: i64 = r.get(1)?;
        let tag = r.get_ref(2)?.as_str()?;
        let table = tag.split('|').next().unwrap_or_default();
        if table == "imperativo" {
            commands.entry(word).or_default().insert(strip_accents(form));
        }
        let Some(number) = vocabulary.number.get(form) else { continue };
        let found = &mut vocabulary.found[*number as usize];
        if found.last().map(|a| a.word) != Some(word) {
            found.push(Analysis { word, ..Default::default() });
        }
        let analysis = found.last_mut().expect("just pushed");
        let tense = TenseSet::of_table(table);
        analysis.tenses = analysis.tenses.with(tense);
        match tag {
            // of a verb, only its lemma: what else it lists so is looked at
            // when it turns up (see `Forms::untagged`)
            "" => analysis.plain |= !words.verbs.contains(&word) || form == words.lemma[&word],
            "imperativo|tú" => analysis.command = true,
            "pretérito|nosotros" => analysis.we_did = true,
            _ => {
                analysis.participle |= table == "participio";
                analysis.plain |= tense.is_empty();
            }
        }
    }
    Ok(commands)
}

/// Which tokens are names: those the dictionary doesn't have that are mostly
/// written with a capital. At the start of a sentence a capital says nothing,
/// as "Anímelo" is no name, unless the English has the same word there or
/// anywhere: "Kyoto". And one joke about "una maría" doesn't make a word of
/// every "María".
fn names_in(texts: &[(i64, String, String)], tokens: &[Vec<Token>], vocabulary: &Vocabulary) -> Vec<bool> {
    let mut capital = vec![0usize; vocabulary.found.len()];
    let mut small = capital.clone();
    for ((_, es, en), tokens) in texts.iter().zip(tokens) {
        for token in tokens.iter().filter(|token| vocabulary.found[token.form as usize].is_empty()) {
            let (before, from) = es.split_at(token.offset);
            let word = words_in(from).first().map_or("", |(_, word)| word);
            if !word.starts_with(char::is_uppercase) {
                small[token.form as usize] += 1;
            } else if before.trim_end().ends_with(|c: char| c.is_alphanumeric() || c == ',') || words_in(en).iter().any(|(_, w)| *w == word) {
                capital[token.form as usize] += 1;
            }
        }
    }
    capital.iter().zip(&small).map(|(capital, small)| capital > small).collect()
}

struct Sentence<'a> {
    es: &'a str,
    en: &'a str,
    tokens: &'a [Token],
    linked: &'a [Link],
}

impl Sentence<'_> {
    fn text(&self, token: usize) -> &str {
        words_in(&self.es[self.tokens[token].offset..]).first().map_or("", |(_, word)| word)
    }

    /// Nothing comes before the token that could be who does it: it starts
    /// the sentence, or a part of it. Not of a question, which no command is.
    fn starts_with(&self, token: usize) -> bool {
        match self.es[..self.tokens[token].offset].trim_end().chars().next_back() {
            None => true,
            Some('¿') => false,
            Some(c) if c.is_alphanumeric() => token > 0 && matches!(self.text(token - 1), "y" | "e" | "o" | "pero"),
            Some(_) => true,
        }
    }
}

struct Forms<'a> {
    words: &'a Words,
    vocabulary: &'a Vocabulary,
    commands: &'a HashMap<i64, HashSet<String>>,
    haber: Option<i64>,
}

impl Forms<'_> {
    /// The ways to understand a token of a sentence. The pipeline chose
    /// between the words a form could be by the translation ("vino" is
    /// "venir" where the English has "came"), so where it did, only those
    /// count.
    fn readings(&self, sentence: &Sentence, token: usize) -> Vec<Reading> {
        let form = sentence.tokens[token].form;
        let found = &self.vocabulary.found[form as usize];
        let as_this = || sentence.linked.iter().filter(|link| link.form == Some(form));
        let best = as_this().map(|link| link.quality).min();
        let chosen = |word: i64| match best {
            Some(best) => as_this().any(|link| link.word == word && link.quality == best),
            // A word is linked to a sentence once, by one of its tokens: the
            // others ("Soy un ser humano") are the same word again.
            None => sentence.linked.iter().any(|link| link.word == word),
        };
        let any_chosen = found.iter().any(|a| chosen(a.word));
        let mut readings: Vec<Reading> = found
            .iter()
            .filter(|a| !any_chosen || chosen(a.word))
            .filter_map(|a| self.reading(a, sentence, token))
            .collect();
        readings.sort();
        readings.dedup();
        readings
    }

    fn reading(&self, a: &Analysis, sentence: &Sentence, token: usize) -> Option<Reading> {
        let mut words = vec![a.word];
        let one_of = if a.plain {
            TenseSet::NONE
        } else if a.tenses.is_empty() {
            let (pronouns, tenses) = self.untagged(a.word, &sentence.text(token).to_lowercase())?;
            words.extend(pronouns);
            tenses
        } else if a.command && sentence.starts_with(token) && self.words.is_command(sentence.en) {
            TenseSet::of("imperativo")
        } else if a.we_did && !self.words.we_do_now(sentence.en) {
            TenseSet::of("pretérito")
        } else {
            a.tenses
        };
        let participle_next = || {
            let next = sentence.tokens.get(token + 1)?;
            let found = &self.vocabulary.found[next.form as usize];
            (found.iter().any(|a| a.participle) && sentence.text(token + 1).ends_with('o')).then_some(())
        };
        let perfecto = Some(a.word) == self.haber && participle_next().is_some();
        let all_of = if perfecto { TenseSet::of("perfecto") } else { TenseSet::NONE };
        Some(Reading { words, one_of, all_of })
    }

    /// What a form is that a verb lists without saying which one, if it can
    /// be told: pronouns written onto an infinitive, a gerund or a command,
    /// or the subjunctive in -se. The pronouns, and its tense if it has one.
    /// `None` for the rest, which are misspellings and forms that Spain
    /// doesn't use ("contame").
    fn untagged(&self, word: i64, form: &str) -> Option<(Vec<i64>, TenseSet)> {
        if form == "hay" {
            return Some((vec![], TenseSet::of("presente")));
        }
        let bare = strip_accents(form);
        let infinitive = strip_accents(&self.words.lemma[&word]);
        let infinitive = infinitive.strip_suffix("se").unwrap_or(&infinitive);
        let command = |form: &str| self.commands.get(&word).is_some_and(|commands| commands.contains(form));
        // (what is left of the form, the pronouns taken off it)
        let mut rests = vec![(bare.clone(), Vec::new())];
        for _ in 0..2 {
            let mut shorter = Vec::new();
            for (rest, pronouns) in &rests {
                for pronoun in &ATTACHED {
                    let (Some(rest), Some(id)) = (rest.strip_suffix(pronoun), self.words.by_lemma.get(*pronoun)) else { continue };
                    let pronouns: Vec<i64> = pronouns.iter().copied().chain([*id]).collect();
                    if rest == infinitive || rest.ends_with("ndo") {
                        return Some((pronouns, TenseSet::NONE));
                    }
                    // "vámonos" and "sentaos" lose a letter, and no other
                    // pronoun takes one: "contame" is not said in Spain
                    let whole = match *pronoun {
                        "nos" | "se" => format!("{rest}s"),
                        "os" => format!("{rest}d"),
                        _ => rest.to_string(),
                    };
                    if command(rest) || command(&whole) {
                        return Some((pronouns, TenseSet::of("imperativo")));
                    }
                    shorter.push((rest.to_string(), pronouns));
                }
            }
            rests = shorter;
        }
        let in_se = ["se", "ses", "semos", "seis", "sen"].iter().any(|end| bare.ends_with(end));
        in_se.then(|| (vec![], TenseSet::of("subjuntivo")))
    }
}

/// What one player can read. Kept up to date as they meet more words.
pub struct Reader<'a> {
    index: &'a ReadingIndex,
    /// Whether that goes for what is only for adults too.
    adults: bool,
    open: TenseSet,
    met: HashSet<i64>,
    /// Whether they understand each kind of token.
    understood: Vec<bool>,
    /// How many kinds of token in each sentence they don't.
    in_the_way: Vec<u16>,
}

impl<'a> Reader<'a> {
    /// For everything but the sessions for adults: whatever is only for
    /// those, words that the player has met there among it, is as if it
    /// weren't in the dictionary.
    pub fn new(index: &'a ReadingIndex, mut met: HashSet<i64>, open: TenseSet) -> Reader<'a> {
        met.retain(|word| !index.adult_words.contains(word));
        Reader::reading(index, met, open, false)
    }

    /// For the sessions for adults, who read everything but slurs.
    pub fn for_adults(index: &'a ReadingIndex, met: HashSet<i64>, open: TenseSet) -> Reader<'a> {
        Reader::reading(index, met, open, true)
    }

    fn reading(index: &'a ReadingIndex, met: HashSet<i64>, open: TenseSet, adults: bool) -> Reader<'a> {
        let mut reader = Reader { index, adults, open, met, understood: Vec::new(), in_the_way: Vec::new() };
        reader.understood = index.kinds.iter().map(|readings| reader.understands(readings, None)).collect();
        // one more that nothing takes away, for a sentence that isn't for them
        let count = |i: usize| {
            let strange = index.made_of.get(i).iter().filter(|kind| !reader.understood[**kind as usize]).count();
            (strange + usize::from(!reader.is_for_them(i))) as u16
        };
        reader.in_the_way = (0..index.sentences.len()).map(count).collect();
        reader
    }

    pub fn index(&self) -> &'a ReadingIndex {
        self.index
    }

    fn is_for_them(&self, row: usize) -> bool {
        self.index.whose[row] <= if self.adults { For::Adults } else { For::Everybody }
    }

    /// The tenses the player has open.
    pub fn open(&self) -> TenseSet {
        self.open
    }

    /// How many words the player has met.
    pub fn met(&self) -> usize {
        self.met.len()
    }

    pub fn all_met(&self) -> &HashSet<i64> {
        &self.met
    }

    pub fn has_met(&self, word: i64) -> bool {
        self.met.contains(&word)
    }

    /// The player has met another word.
    pub fn meet(&mut self, word: i64) {
        if !self.met.insert(word) {
            return;
        }
        let index = self.index;
        for kind in index.kinds_of.get(&word).into_iter().flatten() {
            let kind = *kind as usize;
            if !self.understood[kind] && self.understands(&index.kinds[kind], None) {
                self.understood[kind] = true;
                for sentence in index.found_in.get(kind) {
                    self.in_the_way[*sentence as usize] -= 1;
                }
            }
        }
    }

    fn understands(&self, readings: &[Reading], with: Option<i64>) -> bool {
        understood(readings, |word| Some(word) == with || self.met.contains(&word), self.open)
    }

    /// The examples of a word that the player can read, easiest first: those
    /// whose English shows its meaning, or if there are none, the others.
    pub fn examples(&self, word: i64) -> Vec<Candidate> {
        let Some(examples) = self.index.examples_of.get(&word) else { return Vec::new() };
        let readable = |list: &Vec<u32>| -> Vec<Candidate> {
            list.iter().map(|i| *i as usize).filter(|i| self.in_the_way[*i] == 0).map(|i| self.index.sentences[i]).collect()
        };
        let shown = readable(&examples[0]);
        if shown.is_empty() {
            readable(&examples[1])
        } else {
            shown
        }
    }

    /// The dictionary's sentences that are only for adults. Each comes with
    /// how much in it the player doesn't understand: the least first, and the
    /// shorter.
    pub fn rude_sentences(&self) -> Vec<(Candidate, usize)> {
        self.rude((0..self.index.sentences.len()).filter(|row| self.index.sentences[*row].sentence_id >= 0))
    }

    /// Those of them that are examples of a word, as above: first the ones
    /// whose English shows what the word means, then the others.
    pub fn rude_examples(&self, word: i64) -> [Vec<(Candidate, usize)>; 2] {
        let none = [Vec::new(), Vec::new()];
        let rows = self.index.examples_of.get(&word).unwrap_or(&none);
        [0, 1].map(|n| self.rude(rows[n].iter().map(|row| *row as usize)))
    }

    fn rude(&self, rows: impl Iterator<Item = usize>) -> Vec<(Candidate, usize)> {
        let rude = rows.filter(|row| self.index.whose[*row] == For::Adults);
        let mut found: Vec<_> = rude.map(|row| (self.index.sentences[row], usize::from(self.in_the_way[row]))).collect();
        found.sort_by_key(|(sentence, strange)| (*strange, sentence.words));
        found
    }

    /// The set phrases that the player can read, and at least one sentence
    /// that has them, commonest first.
    pub fn phrases(&self) -> impl Iterator<Item = &'a SetPhrase> + '_ {
        self.index.phrases.iter().filter(|p| self.reads_phrase(p) && p.uses.iter().any(|u| self.reads(u.row)))
    }

    /// The sentences with a set phrase that the player can read, and where in
    /// each it is.
    pub fn uses<'p>(&'p self, phrase: &'p SetPhrase) -> impl Iterator<Item = (Candidate, Option<Range<usize>>)> + 'p {
        phrase.uses.iter().filter(|u| self.reads(u.row)).map(|u| (self.index.sentences[u.row as usize], u.at.clone()))
    }

    /// Whether the player has met every word of a phrase.
    pub fn reads_phrase(&self, phrase: &SetPhrase) -> bool {
        self.reads(phrase.text)
    }

    fn reads(&self, row: u32) -> bool {
        self.in_the_way[row as usize] == 0
    }

    /// Whether a word that is new to the player could be introduced now: it
    /// has an example whose English shows its meaning, and that they would
    /// understand but for the word itself.
    pub fn could_meet(&self, word: i64) -> bool {
        let Some([shown, _]) = self.index.examples_of.get(&word) else { return false };
        shown.iter().filter(|sentence| self.is_for_them(**sentence as usize)).any(|sentence| {
            self.index.made_of.get(*sentence as usize).iter().all(|kind| {
                let kind = *kind as usize;
                self.understood[kind] || self.understands(&self.index.kinds[kind], Some(word))
            })
        })
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentDb;

    fn content() -> ContentDb {
        ContentDb::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db"))).unwrap()
    }

    struct Bench {
        content: ContentDb,
        index: std::sync::Arc<ReadingIndex>,
    }

    impl Bench {
        /// The ids of the sentences that read exactly like this.
        fn sentences(&self, es: &str) -> Vec<i64> {
            let mut stmt = self.content.conn.prepare("SELECT id FROM sentences WHERE es = ?1").unwrap();
            let ids = stmt.query_map([es], |r| r.get(0)).unwrap().map(|id| id.unwrap()).collect();
            ids
        }

        /// Whether a player who has met `words` and has `tenses` open can
        /// read this sentence of the dictionary.
        fn reads(&self, es: &str, words: &[&str], tenses: &[&str]) -> bool {
            let ids = self.sentences(es);
            assert!(!ids.is_empty(), "the dictionary doesn't have \"{es}\"");
            let open = tenses.iter().fold(TenseSet::NONE, |set, key| set.with(TenseSet::of(key)));
            let met = words.iter().flat_map(|w| self.content.word_ids_by_lemma(w)).collect();
            let reader = Reader::new(&self.index, met, open);
            let readable = |id: &i64| {
                let at = self.index.sentences.iter().position(|s| s.sentence_id == *id).unwrap();
                reader.in_the_way[at] == 0
            };
            ids.iter().any(readable)
        }
    }

    fn bench() -> Bench {
        let content = content();
        let index = content.reading();
        Bench { content, index }
    }

    #[test]
    fn a_phrase_opens_with_its_words_and_a_sentence() {
        let bench = bench();
        let presente = TenseSet::of("presente");
        let open = |words: &[&str], tenses: TenseSet| -> Vec<String> {
            let met = words.iter().flat_map(|w| bench.content.word_ids_by_lemma(w)).collect();
            Reader::new(&bench.index, met, tenses).phrases().map(|p| p.phrase.es.clone()).collect()
        };
        // "Tú tienes razón." and "Tienes razón.", which is too short
        assert_eq!(open(&["tener", "razón", "tú"], presente), ["tener razón"]);
        assert!(open(&["tener", "tú"], presente).is_empty());
        // every sentence with it has a form of "tener"
        assert!(open(&["tener", "razón", "tú"], TenseSet::NONE).is_empty());
    }

    #[test]
    fn a_phrase_is_found_in_the_sentences_that_mean_it() {
        let bench = bench();
        let uses = |es: &str| -> Vec<(String, Option<String>)> {
            let phrase = bench.index.phrases().iter().find(|p| p.phrase.es == es).unwrap();
            let text = |u: &Use| {
                let id = bench.index.sentences[u.row as usize].sentence_id;
                bench.index.brought(id).map(|(es, _)| es.clone()).unwrap_or_else(|| bench.content.sentence(id).unwrap().0)
            };
            phrase.uses.iter().map(|u| (text(u), u.at.clone().map(|at| text(u)[at].to_string()))).collect()
        };
        let has = |es: &str, sentence: &str, as_: &str| {
            let uses = uses(es);
            assert!(uses.contains(&(sentence.to_string(), Some(as_.to_string()))), "{es}: {uses:?}");
        };
        has("tener sueño", "¿Todavía tienes sueño?", "tienes sueño");
        has("hacer daño", "¿Alguien se hizo daño?", "hizo daño");
        has("por favor", "Ayúdame, por favor.", "por favor");
        // another phrase is no sentence with it, though "I mean" says "to mean"
        assert!(bench.index.phrases().iter().any(|p| p.phrase.es == "quiero decir"));
        assert!(uses("querer decir").iter().all(|(text, _)| text != "quiero decir"));
        // nearly every phrase can be taken out of a sentence
        let phrases = bench.index.phrases();
        let with = phrases.iter().filter(|p| p.uses.iter().any(|u| u.at.is_some())).count();
        assert!(phrases.len() > 1000 && with * 100 >= phrases.len() * 98, "{with} of {}", phrases.len());
        // and none that is left out is here
    }

    /// (a sentence, the words it takes, the tenses it takes)
    const EXAMPLES: &[(&str, &[&str], &[&str])] = &[
        ("Hay otra forma.", &["haber", "otro", "forma"], &["presente"]),
        // a name takes nothing, and "tus" is "tu"
        ("Tom es pequeño.", &["ser", "pequeño"], &["presente"]),
        ("Tus pies están sucios.", &["tu", "pie", "estar", "sucio"], &["presente"]),
        // "vino" is what somebody did, or what is in the glass
        ("Ella vino sola.", &["ella", "venir", "solo"], &["pretérito"]),
        ("Ella tiene vino.", &["ella", "tener", "vino"], &["presente"]),
        // "hablamos" is the present and the pretérito
        ("Hablamos de música.", &["hablar", "de", "música"], &["pretérito"]),
        ("Nunca hablamos de ello.", &["nunca", "hablar", "de", "ello"], &["presente"]),
        // the perfecto takes a tense of its own, and the present of "haber"
        ("He visto cosas.", &["haber", "ver", "cosa"], &["presente", "perfecto"]),
        // a gerund is no tense
        ("No estoy comiendo.", &["no", "estar", "comer"], &["presente"]),
        ("Podría ver eso.", &["poder", "ver", "eso"], &["condicional"]),
        ("Comeré la carne.", &["comer", "la", "carne"], &["futuro"]),
        ("No era difícil.", &["no", "ser", "difícil"], &["imperfecto"]),
        ("Si yo fuera tú.", &["si", "yo", "ser", "tú"], &["subjuntivo"]),
        ("Quiero que sea sorpresa.", &["querer", "que", "ser", "sorpresa"], &["presente", "subjuntivo"]),
        // a command that is written like the present, and one that isn't
        ("Escucha la radio.", &["escuchar", "la", "radio"], &["imperativo"]),
        ("Dame un minuto.", &["dar", "me", "un", "minuto"], &["imperativo"]),
        ("Vámonos a la cama.", &["ir", "nos", "a", "la", "cama"], &["imperativo"]),
        ("No puedo hacerlo.", &["no", "poder", "hacer", "lo"], &["presente"]),
    ];

    #[test]
    fn a_sentence_is_read_with_its_words_and_its_tense() {
        let b = bench();
        for (es, words, tenses) in EXAMPLES {
            assert!(b.reads(es, words, tenses), "{es}: can't be read with {words:?} and {tenses:?}");
            for missing in 0..words.len() {
                let mut fewer = words.to_vec();
                let without = fewer.remove(missing);
                assert!(!b.reads(es, &fewer, tenses), "{es}: is read without \"{without}\"");
            }
            for missing in 0..tenses.len() {
                let mut fewer = tenses.to_vec();
                let without = fewer.remove(missing);
                assert!(!b.reads(es, words, &fewer), "{es}: is read without the {without}");
            }
        }
    }

    #[test]
    fn a_reader_who_meets_a_word_is_one_who_has_met_it() {
        let b = bench();
        let order: Vec<i64> = b.content.new_candidates(400, &HashSet::new()).iter().map(|w| w.word_id).collect();
        let open = TenseSet::of("presente").with(TenseSet::of("pretérito"));
        let mut grown = Reader::new(&b.index, order[..100].iter().copied().collect(), open);
        for word in &order[100..] {
            // what is promised of a word holds once it is met
            let promised = grown.could_meet(*word);
            grown.meet(*word);
            grown.meet(*word);
            assert!(!promised || !grown.examples(*word).is_empty(), "word {word}");
        }
        let made = Reader::new(&b.index, order.iter().copied().collect(), open);
        assert_eq!((grown.met(), &grown.in_the_way), (400, &made.in_the_way));
    }

    #[test]
    fn examples_are_sentences_of_the_word_that_show_its_meaning() {
        let b = bench();
        let everything: HashSet<i64> = b.content.word_ids().clone();
        let reader = Reader::new(&b.index, everything, TenseSet::ALL);
        for w in b.content.new_candidates(300, &HashSet::new()) {
            let listed = b.content.sentences_for_word(w.word_id, usize::MAX);
            let place = |id: i64| listed.iter().position(|s| s.id == id).expect("a sentence of the word");
            let places: Vec<usize> = reader.examples(w.word_id).iter().map(|s| place(s.sentence_id)).collect();
            assert!(places.windows(2).all(|p| p[0] < p[1]), "{}: not in the dictionary's order", w.lemma);
            for s in reader.examples(w.word_id).iter().take(3) {
                let es = &listed[place(s.sentence_id)].es;
                assert_eq!((s.words, s.chars), (words_in(es).len(), es.chars().count()), "{es}");
            }
        }
        // nearly every sentence can be read by whoever knows every word
        let readable = reader.in_the_way.iter().filter(|n| **n == 0).count();
        assert!(readable * 100 >= b.index.sentences.len() * 90, "{readable} of {}", b.index.sentences.len());
        // a word the dictionary doesn't have has no sentences
        assert!(reader.examples(-1).is_empty() && !reader.could_meet(-1));
    }

    fn a_bench_of(sentences: &[(&str, &str)]) -> Vec<(i64, String, String)> {
        sentences.iter().zip(1..).map(|((es, en), id)| (id, es.to_string(), en.to_string())).collect()
    }

    #[test]
    fn a_name_is_what_is_mostly_written_as_one() {
        let texts = a_bench_of(&[
            ("Ayer vi a María.", "I saw Mary yesterday."),
            ("Es la hermana de María.", "She is Mary's sister."),
            ("Esta maría es la hostia.", "This weed is the bomb."),
            ("Kioto es bonito.", "Kioto is pretty."),
            ("Anímelo usted.", "Cheer him up."),
            ("Un zzyzx y Zzyzx.", "A thing."),
        ]);
        let mut vocabulary = Vocabulary::default();
        let tokens: Vec<Vec<Token>> = texts
            .iter()
            .map(|(_, es, _)| words_in(es).into_iter().map(|(offset, w)| Token { form: vocabulary.add(w.to_lowercase()), offset }).collect())
            .collect();
        let names = names_in(&texts, &tokens, &vocabulary);
        let is_name = |word: &str| names[vocabulary.number[word] as usize];
        // one joke doesn't make a word of every "María"; a name may stand at
        // the start only; and what is as often small is no name
        assert!(is_name("maría") && is_name("kioto"));
        assert!(!is_name("anímelo") && !is_name("zzyzx"));
    }

    #[test]
    fn what_we_do_now_is_told_from_what_we_did() {
        let words = Words::read(&content().conn).unwrap();
        for now in [
            "We always talk about it.", "We now work here.", "Are we fighting?", "Don't we talk every day?", "We'll talk tomorrow.",
            "Tom and I live here.", "We generally eat at two.", "We've got to go, and we have no money.",
        ] {
            assert!(words.we_do_now(now), "{now}");
        }
        for then in ["We found a house.", "We talked about it.", "We lay on the beach.", "I think we ate too much.", "They live here.", "We saw that we are late."] {
            assert!(!words.we_do_now(then), "{then}");
        }
    }

    #[test]
    fn a_pronoun_takes_a_letter_only_where_spain_writes_it_so() {
        let b = bench();
        let words = Words::read(&b.content.conn).unwrap();
        let mut vocabulary = Vocabulary::default();
        let commands = read_forms(&b.content.conn, &words, &mut vocabulary).unwrap();
        let forms = Forms { words: &words, vocabulary: &vocabulary, commands: &commands, haber: None };
        let id = |lemma: &str| words.by_lemma[lemma];
        let command = Some((vec![id("os")], TenseSet::of("imperativo")));
        assert_eq!(forms.untagged(id("sentar"), "sentaos"), command);
        assert_eq!(forms.untagged(id("ir"), "vámonos"), Some((vec![id("nos")], TenseSet::of("imperativo"))));
        assert_eq!(forms.untagged(id("contar"), "cuéntame"), Some((vec![id("me")], TenseSet::of("imperativo"))));
        // Argentina's, without its "d"
        assert_eq!(forms.untagged(id("contar"), "contame"), None);
    }
}
