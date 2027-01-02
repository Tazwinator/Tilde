//! Builds the offline content database (src-tauri/resources/content.db) from
//! open data. See `sources.rs` for the datasets and their licenses.
//!
//! Usage: cargo run --release -p tilde-pipeline -- [--out path]
//!        [--data-dir dir] [--credits path] [--check | --refresh]
//! It builds from saved copies of the datasets, pinned in `sources.tsv` and
//! kept in the data dir (default: `data/` at the repo root), where any that is
//! missing is downloaded to.
//! `--check` only says whether the sites have anything newer. `--refresh`
//! downloads what they have today, some 3.5 GB, saves and pins new copies, and
//! builds from those.
//! `--unread DIR`, for a trial build, lets in what nobody has read yet and
//! writes it to DIR; `--read DIR` takes in what readers made of it. Any other
//! build leaves sentences that nobody read out, and stops at a word, a phrase
//! or a synonym that nobody read: see `read`.
//! `--credits` also writes how often each lemma's forms occur, as the films and
//! YouTube have it together (lemma<TAB>per million words, most frequent first; see
//! `frequency::blend`), to judge curation by.
//!
//! A build to the default path also records the ids of new lemmas in
//! `curation/word_ids.tsv`; commit that file together with the database.
//! With `--out` (a trial build) the registry is read but left alone.
//! Either stops before it writes anything when a published word would get
//! another id.

mod audit;
mod backing;
mod curation;
mod db;
mod definiciones;
mod evidence;
mod frequency;
mod ids;
mod lexicon;
mod phrases;
mod quoted;
mod read;
mod say;
mod sentences;
mod sources;
mod unfit;

use std::collections::{HashMap, HashSet};
use std::path::{Path, PathBuf};

/// How many of the commonest words are taught. The list is longer: a word that
/// was ever in it stays, however rare the frequency lists now find it, so that
/// nobody's card loses its word.
const MAX_WORDS: usize = 12_000;

/// Shown in the app's settings; every source requires attribution.
const ATTRIBUTION: &str = "Word frequencies: FrequencyWords by Hermit Dave \
(github.com/hermitdave/FrequencyWords), from OpenSubtitles 2018, CC BY-SA 4.0, and TUBELEX by \
Adam Nohejl and others (github.com/naist-nlp/tubelex), from YouTube subtitles, BSD 3-Clause. \
Lemmas, glosses, inflections, conjugations, genders, pronunciations, synonyms, set phrases and \
some example sentences: Wiktionary contributors (en.wiktionary.org) \
via kaikki.org, CC BY-SA 4.0. Spanish definitions: Wikcionario contributors (es.wiktionary.org) \
via kaikki.org, CC BY-SA 4.0. Example sentences: Tatoeba contributors (tatoeba.org), \
CC BY 2.0 FR (creativecommons.org/licenses/by/2.0/fr); the database names the authors of each. \
Some glosses and definitions were written or reworded for Tilde. \
This word database is shared under CC BY-SA 4.0 \
(creativecommons.org/licenses/by-sa/4.0).";

const USAGE: &str = "\
usage: cargo run --release -p tilde-pipeline -- [options]

Builds src-tauri/resources/content.db and records the ids of new words in
curation/word_ids.tsv.

  --out PATH       a trial build: write the database to PATH, and nothing else
  --unread DIR     with --out: let in what nobody has read yet, and write all of
                   it to DIR, to be read (docs/WORD_CHECK.md)
  --read DIR       take in what was read in DIR, and build nothing
  --data-dir DIR   where the saved copies of the sources are (default: data/)
  --credits PATH   also write how often each word occurs
  --check          only say whether the sites have anything newer
  --refresh        download what the sites have today (3.5 GB), pin it, build
  --help           show this";

#[derive(Debug, PartialEq)]
struct Args {
    out: PathBuf,
    data: PathBuf,
    /// Building somewhere other than the real database.
    trial: bool,
    credits: Option<PathBuf>,
    /// Where to write what nobody has read.
    unread: Option<PathBuf>,
    /// Where readers have written what they make of it.
    read: Option<PathBuf>,
    check: bool,
    refresh: bool,
    help: bool,
}

/// An argument it doesn't know is an error: a mistyped `--out` must not start
/// the real build.
fn parse_args(args: impl IntoIterator<Item = String>) -> Result<Args, String> {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut parsed = Args {
        out: root.join("src-tauri/resources/content.db"),
        data: root.join("data"),
        trial: false,
        credits: None,
        unread: None,
        read: None,
        check: false,
        refresh: false,
        help: false,
    };
    let mut args = args.into_iter();
    while let Some(arg) = args.next() {
        let mut path = || match args.next() {
            Some(path) if !path.is_empty() && !path.starts_with('-') => Ok(PathBuf::from(path)),
            _ => Err(format!("{arg} needs a path")),
        };
        match arg.as_str() {
            "--out" => {
                parsed.out = path()?;
                parsed.trial = true;
            }
            "--data-dir" => parsed.data = path()?,
            "--credits" => parsed.credits = Some(path()?),
            "--unread" => parsed.unread = Some(path()?),
            "--read" => parsed.read = Some(path()?),
            "--check" => parsed.check = true,
            "--refresh" => parsed.refresh = true,
            "--help" | "-h" => parsed.help = true,
            _ => return Err(format!("unknown argument {arg:?}")),
        }
    }
    if parsed.unread.is_some() && !parsed.trial {
        return Err("--unread is for a trial build: it needs --out too".into());
    }
    Ok(parsed)
}

/// The value, or the error on the way out: nothing here is worth going on
/// without.
fn or_exit<T>(result: Result<T, String>) -> T {
    result.unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(1);
    })
}

fn written(path: &Path, result: std::io::Result<()>) -> Result<(), String> {
    result.map_err(|e| format!("write {}: {e}", path.display()))
}

/// "2026-12-30", in UTC.
fn today() -> String {
    // days since 1970 to a date, by Howard Hinnant's method
    let since_1970 = std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .unwrap_or_default();
    let z = since_1970.as_secs() as i64 / 86_400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, (mp + 2) % 12 + 1);
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y}-{m:02}-{d:02}")
}

fn main() {
    let args = parse_args(std::env::args().skip(1)).unwrap_or_else(|e| {
        eprintln!("error: {e}\n\n{USAGE}");
        std::process::exit(2);
    });
    if args.help {
        return println!("{USAGE}");
    }
    println!("== Tilde content pipeline ==");
    let pins_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("sources.tsv");
    if args.check {
        return or_exit(sources::check(&or_exit(sources::Pins::load(&pins_path))));
    }
    let curation = Path::new(env!("CARGO_MANIFEST_DIR")).join("curation");
    if let Some(dir) = &args.read {
        return or_exit(read::record(dir, &curation));
    }
    let ledger = or_exit(read::Ledger::load(&curation));
    for folder in [Some(args.data.as_path()), args.out.parent()] {
        let Some(folder) = folder else { continue };
        or_exit(written(folder, std::fs::create_dir_all(folder)));
    }
    if let Some(path) = &args.credits {
        // now, and not after everything else was done
        or_exit(written(path, std::fs::write(path, "")));
    }

    // read first: without the registry every word would get a new id
    let registry_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("curation/word_ids.tsv");
    let mut registry = or_exit(ids::Registry::load(&registry_path));
    // and held against the database players have, before anything is written
    let resources = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources");
    let published = or_exit(sources::published_database(
        &resources.join("content.db.pin"),
        &resources.join("content.db"),
        &args.data,
    ));
    let before = or_exit(
        db::read_words(&published).map_err(|e| format!("read {}: {e}", published.display())),
    );
    or_exit(registry.keeps_ids_of(&before));
    let had_sentences = or_exit(
        db::read_sentences(&published).map_err(|e| format!("read {}: {e}", published.display())),
    );

    // hand-written glosses for words whose Wiktionary glosses read badly
    let overrides = lexicon::parse_overrides(include_str!("../curation/glosses.tsv"))
        .unwrap_or_else(|e| {
            eprintln!("error: curation/glosses.tsv: {e}");
            std::process::exit(1);
        });

    // irregular English forms, to tell which reading a translation shows
    let english = sentences::English::parse(include_str!("../curation/english_forms.tsv"))
        .unwrap_or_else(|e| {
            eprintln!("error: curation/english_forms.tsv: {e}");
            std::process::exit(1);
        });
    // sentences judged wrong or misleading, never to be an example, and the
    // words that no example may have
    let blocked = sentences::blocklist(include_str!("../curation/bad_sentences.txt"));
    let unfit = unfit::listed();
    let not_synonyms = or_exit(lexicon::not_synonyms(include_str!(
        "../curation/bad_synonyms.tsv"
    )));

    println!("[1/5] sources");
    let pins = match args.refresh {
        true => or_exit(sources::refresh(&args.data, &pins_path, &today())),
        false => or_exit(sources::Pins::load(&pins_path)),
    };
    let fetch = |s: &sources::Source| or_exit(sources::fetch(s, &pins, &args.data));
    let films_path = fetch(&sources::FILMS);
    let youtube_path = fetch(&sources::YOUTUBE);
    let wiktionary_path = fetch(&sources::WIKTIONARY);
    let wikcionario_path = fetch(&sources::WIKCIONARIO);
    let tatoeba_path = fetch(&sources::TATOEBA);

    println!("[2/5] indexing Wiktionary");
    let index = lexicon::Index::build(or_exit(sources::read_gz(&wiktionary_path)));

    println!("[3/5] lemmatizing and ranking the frequency lists");
    let rank = |path: &Path| {
        let counts = frequency::read(or_exit(sources::read_gz(path)));
        or_exit(audit::at_least(
            50_000,
            "forms in a frequency list",
            counts.len(),
        ));
        index.rank(&counts)
    };
    let ranked = frequency::blend(rank(&films_path), rank(&youtube_path));
    if let Some(path) = &args.credits {
        let lines: String = ranked
            .iter()
            .map(|(w, c)| format!("{w}\t{c:.3}\n"))
            .collect();
        or_exit(written(path, std::fs::write(path, lines)));
    }
    // a word that was ever in the list, or that we want in it whatever its rank
    let stays = |w: &str| registry.knows(w) || lexicon::wanted(w);
    let shortlist: HashSet<String> = ranked
        .iter()
        .enumerate()
        .filter(|(i, (w, _))| *i < MAX_WORDS + 2_000 || stays(w))
        .map(|(_, (w, _))| w.clone())
        .collect();

    println!("[4/5] glosses, inflections and conjugation tables");
    let tatoeba = sentences::load_tatoeba(or_exit(sources::read_gz(&tatoeba_path)));
    or_exit(audit::at_least(
        100_000,
        "pairs of sentences from Tatoeba",
        tatoeba.len(),
    ));
    let evidence = evidence::Evidence::new(&tatoeba, &english);
    let mut details = lexicon::details(
        or_exit(sources::read_gz(&wiktionary_path)),
        &shortlist,
        &index,
        &overrides,
        &evidence,
    );
    let mut words: Vec<lexicon::Lemma> = ranked
        .iter()
        .filter_map(|(w, _)| details.lemmas.remove(w))
        .enumerate()
        .filter(|(i, w)| *i < MAX_WORDS || stays(&w.lemma))
        .map(|(_, w)| w)
        .collect();
    or_exit(lexicon::none_missing(&words));
    or_exit(audit::not_shrunk("words", before.len(), words.len()));
    // "tv" has no entry that says what it means, and nobody would miss it
    let named: HashSet<&str> = words.iter().map(|w| w.lemma.as_str()).collect();
    let without_meaning: Vec<&str> = (ranked.iter().take(MAX_WORDS))
        .map(|(w, _)| w.as_str())
        .filter(|w| !named.contains(w))
        .collect();
    // needs the final list: a counterpart is a form until it is a word itself
    let counterparts = lexicon::drop_counterparts(&mut words);
    let wanted: HashMap<String, String> = words
        .iter()
        .map(|w| (w.lemma.clone(), w.pos.clone()))
        .collect();
    let curated = definiciones::curated(include_str!("../curation/definiciones.tsv"));
    // "line, stripe; parting": two meanings, the first in two wordings
    let meanings: HashMap<&str, Vec<Vec<Vec<String>>>> = words
        .iter()
        .map(|w| {
            let parts = w.gloss.split(';').map(sentences::gloss_senses);
            (w.lemma.as_str(), parts.collect())
        })
        .collect();
    let says = |word: &str, translation: &str| {
        let said = sentences::english_tokens(translation);
        meanings[word].iter().position(|wordings| {
            english.supports(wordings, &said)
                // "roll" says "bread roll" too
                || (wordings.iter()).any(|w| english.supports(std::slice::from_ref(&said), w))
        })
    };
    let (definitions, translations) = definiciones::spanish_definitions(
        or_exit(sources::read_gz(&wikcionario_path)),
        &wanted,
        &curated,
        &says,
    );
    drop(meanings);
    for w in &mut words {
        w.gloss_es = definitions.get(&w.lemma).map(|d| d.text.clone());
    }
    let defined = words.iter().filter(|w| w.gloss_es.is_some()).count();
    let had_definitions = before.iter().filter(|w| w.definition.is_some()).count();
    or_exit(audit::not_shrunk(
        "Spanish definitions",
        had_definitions,
        defined,
    ));
    let (tally, unbacked) = or_exit(backing::check(
        &words,
        &overrides.keys().map(String::as_str).collect(),
        &backing::Dictionaries {
            english: &details.senses,
            spanish: &translations,
        },
        &evidence,
        &english,
        include_str!("../curation/backing.tsv"),
    ));
    drop(evidence);
    println!("  English meanings written by hand, and who else has them:");
    for (who, n) in &tally {
        println!("    {who}: {n}");
    }
    match &args.unread {
        Some(dir) => or_exit(backing::to_look_up(dir, &unbacked)),
        None => or_exit(backing::all_backed(&unbacked)),
    }
    let verbs = words.iter().filter(|w| !w.conjugations.is_empty()).count();
    let latam: Vec<&str> = words
        .iter()
        .filter(|w| w.region.is_some())
        .map(|w| w.lemma.as_str())
        .collect();
    let of_register = |register: &str| -> Vec<&str> {
        (words.iter())
            .filter(|w| w.register == Some(register))
            .map(|w| w.lemma.as_str())
            .collect()
    };
    println!(
        "  words: {}  verbs with tables: {verbs}  Spanish definitions: {defined}",
        words.len()
    );
    println!("  counterpart forms dropped: {counterparts}");
    println!(
        "  common, but without a meaning: {} {}",
        without_meaning.len(),
        without_meaning.join(" ")
    );
    println!(
        "  top 40: {}",
        words
            .iter()
            .take(40)
            .map(|w| w.lemma.as_str())
            .collect::<Vec<_>>()
            .join(" ")
    );
    println!(
        "  latam-only ({}): {}",
        latam.len(),
        latam.iter().take(30).copied().collect::<Vec<_>>().join(" ")
    );
    // all of them: they are only taught in the 18+ sessions
    for register in ["vulgar", "slur"] {
        let marked = of_register(register);
        println!("  {register} ({}): {}", marked.len(), marked.join(" "));
    }

    println!("[5/5] example sentences and phrases");
    let bad_phrases: HashSet<&str> =
        curation::rows(include_str!("../curation/bad_phrases.txt")).collect();
    for phrase in &bad_phrases {
        if !details.phrases.iter().any(|p| p.text == *phrase) {
            println!("    not in the dictionary (curation/bad_phrases.txt): {phrase}");
        }
    }
    or_exit(phrases::correct(
        &mut details.phrases,
        include_str!("../curation/phrases.tsv"),
        &bad_phrases,
    ));
    let mut pairs: Vec<sentences::Pair> = std::mem::take(&mut details.examples)
        .into_iter()
        .map(|(word, es, en)| sentences::Pair {
            es,
            en,
            credit: sentences::Credit {
                source: "wiktionary",
                reference: word,
                ..Default::default()
            },
            adult: false,
        })
        .collect();
    pairs.extend(tatoeba);
    or_exit(read::translate(
        &mut pairs,
        curation::pairs(include_str!("../curation/english.tsv"), "english.tsv"),
    ));
    let stale = sentences::not_found(&blocked, &pairs);
    let spanish = pairs.iter().map(|p| p.es.as_str());
    let idle = unfit.not_found(spanish.chain(details.phrases.iter().map(|p| p.text.as_str())));
    println!(
        "  blocklisted sentences found: {} of {}",
        blocked.len() - stale.len(),
        blocked.len()
    );
    // each is a line to take out of the file
    for line in &stale {
        println!("    in no source (curation/bad_sentences.txt): {line}");
    }
    for line in &idle {
        println!("    in no source (curation/unfit.tsv, keep): {line}");
    }
    let word_ids = registry.assign(words.iter().map(|w| w.lemma.as_str()));
    let mut linker = sentences::Linker::new(
        words
            .iter()
            .zip(&word_ids)
            .map(|(w, id)| sentences::LinkWord {
                id: *id,
                lemma: &w.lemma,
                gloss: &w.gloss,
                forms: &w.forms,
                voseo: &w.voseo,
                verb: w.pos == "verb",
                noun: w.pos == "noun",
                untaught: w.register.is_some() || w.region.is_some(),
                rude: w.register.is_some(),
                minor: lexicon::mostly_another(&w.lemma),
            }),
        english,
    );
    linker.read(&pairs);
    let linker = linker;
    let taken_out = sentences::take_unfit(&mut pairs, &blocked, unfit, &linker);
    let cost = &taken_out.cost;
    let mut flaws: Vec<_> = taken_out.flaws.iter().collect();
    flaws.sort_by_key(|(flaw, n)| (std::cmp::Reverse(**n), **flaw));
    println!("  pairs left out for a mistake:");
    for (flaw, n) in flaws {
        println!("    {n}: {flaw}");
    }
    let mut terms: Vec<(&String, &usize)> = cost.iter().collect();
    terms.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    println!(
        "  pairs left out for a word in curation/unfit.tsv: {}",
        cost.values().sum::<usize>()
    );
    for row in terms.chunks(10) {
        let row: Vec<String> = row.iter().map(|(term, n)| format!("{term} {n}")).collect();
        println!("    {}", row.join(", "));
    }
    details.phrases.retain_mut(|p| {
        let en = sentences::english_tokens(&p.gloss);
        let rude = linker.rude(&sentences::tokens(&p.text), &en);
        let verdict = unfit.judge(&p.text, &p.gloss, rude);
        p.adult = verdict == unfit::Verdict::Adult || p.adult && !unfit.is_plain(&p.text);
        !matches!(verdict, unfit::Verdict::Out(_))
    });
    // and nothing that nobody has read, or that a reader found wrong
    let fit = pairs.len();
    let mut judged = read::take_unread(&mut pairs, &ledger, args.unread.is_some());
    println!(
        "  of {fit} pairs that are fit to show, readers found {} wrong, and nobody has read {}",
        judged.wrong, judged.unread
    );
    let mut left_out = taken_out.pairs;
    left_out.append(&mut judged.pairs);
    let left_out = &left_out;
    let quoted = or_exit(quoted::numbers(
        &Path::new(env!("CARGO_MANIFEST_DIR")).join("../tilde-app"),
    ));
    let picked = sentences::pick(&pairs, &linker, &quoted);
    let numbers: HashSet<&str> = picked.iter().map(|p| p.credit.reference.as_str()).collect();
    let mut lost: Vec<&String> = quoted
        .iter()
        .filter(|n| !numbers.contains(n.as_str()))
        .collect();
    lost.sort();
    if !lost.is_empty() {
        or_exit::<()>(Err(format!(
            "the texts of crates/tilde-app quote sentences of Tatoeba that were left out, as \
             unfit or as wrong: {lost:?}. Quote others there, or take them off the lists in curation/."
        )));
    }
    // those that were taken out on purpose are no loss
    let found_wrong = |es: &str, en: &str| {
        blocked.contains(&sentences::sentence_key(es))
            || ledger.sentence(es, en) == read::Reading::Wrong
    };
    let had_sentences = (had_sentences.iter())
        .filter(|(es, en)| !found_wrong(es, en))
        .count();
    or_exit(audit::not_shrunk("sentences", had_sentences, picked.len()));
    // word → how many examples it has, how many of them show its meaning, and
    // the first, which is what the app shows. A sentence for the 18+ sessions
    // is none of an ordinary word's
    let rude_ids: HashSet<i64> = (words.iter().zip(&word_ids))
        .filter(|(w, _)| w.register.is_some())
        .map(|(_, id)| *id)
        .collect();
    let mut examples: HashMap<i64, (u32, u32, &str)> = HashMap::new();
    for (p, l) in picked
        .iter()
        .flat_map(|p| p.links.iter().map(move |l| (p, l)))
    {
        if p.adult && !rude_ids.contains(&l.word_id) {
            continue;
        }
        let (all, good, first) = examples.entry(l.word_id).or_insert((0, 0, &p.es));
        *all += 1;
        if l.quality == 0 {
            if *good == 0 {
                *first = &p.es;
            }
            *good += 1;
        }
    }
    println!(
        "  {} of {} pairs picked, {} of them for the 18+ sessions; {} words have examples",
        picked.len(),
        pairs.len(),
        picked.iter().filter(|p| p.adult).count(),
        examples.len()
    );
    let mut voseo: HashMap<String, usize> = HashMap::new();
    for pair in &pairs {
        if let Some(token) = linker.voseo(&sentences::tokens(&pair.es)) {
            *voseo.entry(token.to_string()).or_default() += 1;
        }
    }
    println!(
        "  pairs written with vos forms, never picked: {}",
        voseo.values().sum::<usize>()
    );
    // a name among these ("tomás") belongs in curation/exclude.txt
    let mut tokens: Vec<(&String, &usize)> = voseo.iter().collect();
    tokens.sort_by(|a, b| b.1.cmp(a.1).then(a.0.cmp(b.0)));
    let commonest: Vec<String> = tokens
        .iter()
        .take(8)
        .map(|(token, n)| format!("{token} {n}"))
        .collect();
    println!("    most often for: {}", commonest.join(", "));
    let (links, confirmed) = picked
        .iter()
        .flat_map(|p| &p.links)
        .fold((0, 0), |(n, c), l| (n + 1, c + usize::from(l.quality == 0)));
    println!("  links: {links}; the English shows the word's gloss in {confirmed}");
    let without = |top: usize| -> Vec<&str> {
        words
            .iter()
            .zip(&word_ids)
            .take(top)
            .filter(|(_, id)| !examples.contains_key(id))
            .map(|(w, _)| w.lemma.as_str())
            .collect()
    };
    let (top_2000, top_5000) = (without(2_000), without(5_000));
    println!(
        "  without a usable example: {} of the top 2,000, {} of the top 5,000",
        top_2000.len(),
        top_5000.len()
    );
    if !top_2000.is_empty() {
        or_exit::<()>(Err(format!(
            "every one of the 2,000 commonest words is taught with an example, and these have \
             none: {}. Is each a word of its own? See curation/merged.tsv and homographs.tsv.",
            top_2000.join(", ")
        )));
    }

    let synonyms = lexicon::synonyms_of(&words, &word_ids, &not_synonyms);
    let kept_phrases = phrases::pick(
        &details.phrases,
        &pairs,
        left_out,
        &words,
        &word_ids,
        &linker,
        &bad_phrases,
    );
    or_exit(phrases::none_missing(&details.phrases, &kept_phrases));
    let cards = read::cards(&words, &word_ids, &kept_phrases, &synonyms);
    match &args.unread {
        Some(dir) => {
            let examples = kept_phrases
                .iter()
                .map(|p| (&*p.example.es, &*p.example.en));
            let shown = picked.iter().map(|p| (&*p.es, &*p.en)).chain(examples);
            or_exit(read::to_read(dir, &ledger, shown, &cards));
        }
        None => or_exit(read::all_read(&ledger, &cards)),
    }
    let of_noun = |test: fn(&lexicon::Lemma) -> bool| {
        words.iter().filter(|w| w.pos == "noun" && test(w)).count()
    };
    println!(
        "  nouns without a gender: {}; words with a pronunciation: {}, with synonyms: {}",
        of_noun(|w| w.gender.is_none()),
        words.iter().filter(|w| w.ipa.is_some()).count(),
        synonyms.len()
    );
    println!(
        "  phrases: {} of {}; for the 18+ sessions: {}",
        kept_phrases.len(),
        details.phrases.len(),
        (kept_phrases.iter().filter(|p| p.adult))
            .map(|p| p.text.as_str())
            .collect::<Vec<_>>()
            .join(", ")
    );

    let after: Vec<ids::Listed> = words
        .iter()
        .zip(&word_ids)
        .enumerate()
        .map(|(i, (w, id))| ids::Listed {
            lemma: w.lemma.clone(),
            id: *id,
            rank: i as i64 + 1,
            gloss: w.gloss.clone(),
            article: w.article.map(String::from),
            definition: w.gloss_es.clone(),
            example: examples.get(id).map(|(_, _, first)| first.to_string()),
        })
        .collect();
    or_exit(audit::keeps_promises(
        include_str!("../curation/promises.tsv"),
        &after,
    ));
    // the commonest word that has a form is the first to claim it
    let mut owners: HashMap<&str, i64> = HashMap::new();
    for (w, id) in words.iter().zip(&word_ids).rev() {
        owners.extend(w.forms.iter().map(|(form, _)| (form.as_str(), *id)));
    }
    owners.extend((after.iter()).map(|w| (w.lemma.as_str(), w.id)));
    let merged = registry.merged(&word_ids, |old| {
        let whole = lexicon::merged_into(old).unwrap_or(old);
        (!lexicon::excluded(old)).then(|| owners.get(whole).copied())?
    });
    println!("  words that are part of another one now: {}", merged.len());
    or_exit(ids::none_lost(&before, &after, &merged, lexicon::excluded));

    let sha = |s: &sources::Source| pins.files[s.file].0.clone();
    let meta = [
        ("word_count", words.len().to_string()),
        ("verb_count", verbs.to_string()),
        ("sentence_count", picked.len().to_string()),
        ("sources", ATTRIBUTION.to_string()),
        ("phrase_count", kept_phrases.len().to_string()),
        ("source_release", pins.tag.clone()),
        ("sha256_curation", or_exit(curation::fingerprint())),
        ("sha256_films", sha(&sources::FILMS)),
        ("sha256_youtube", sha(&sources::YOUTUBE)),
        ("sha256_wiktionary", sha(&sources::WIKTIONARY)),
        ("sha256_wikcionario", sha(&sources::WIKCIONARIO)),
        ("sha256_tatoeba", sha(&sources::TATOEBA)),
    ];
    let content = db::Content {
        words: &words,
        ids: &word_ids,
        sentences: &picked,
        synonyms: &synonyms,
        phrases: &kept_phrases,
        merged: &merged,
        meta: &meta,
    };
    // the registry first: a line for a word that no database has does no harm,
    // a database with an id that isn't registered would
    if args.trial {
        println!("trial build: curation/word_ids.tsv left as it was");
    } else {
        or_exit(registry.save(&registry_path));
        println!(
            "updated {}; commit it with the database",
            registry_path.display()
        );
    }
    or_exit(db::write(&args.out, &content));
    println!("wrote {}", args.out.display());
    if !args.trial {
        // scripts/fetch-content-db.sh leaves what it finds named here alone:
        // the checks are to be run on this database, not on the pinned one
        let note = args.out.with_extension("db.rebuilt");
        let sha = or_exit(sources::sha256_file(&args.out));
        or_exit(std::fs::write(&note, sha).map_err(|e| format!("write {}: {e}", note.display())));
    }

    print!("{}", ids::report(&before, &after));

    println!("to look at before this is published:");
    let shown: Vec<(u32, u32)> = word_ids
        .iter()
        .map(|id| {
            examples
                .get(id)
                .map_or((0, 0), |(all, good, _)| (*all, *good))
        })
        .collect();
    for (what, rows) in audit::to_look_at(&words, &definitions, &shown) {
        println!("  {what}: {}", rows.len());
        for row in rows {
            println!("    {row}");
        }
    }
    let mut files = lexicon::curated_words();
    files.push(("ipa.tsv", say::curated_words()));
    files.push((
        "definiciones.tsv",
        curated.keys().map(String::as_str).collect(),
    ));
    for (file, rows) in audit::idle_rows(&words, files) {
        println!(
            "  rows of {file} for words that are not in the list: {}",
            rows.join(" ")
        );
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn parse(args: &[&str]) -> Result<Args, String> {
        parse_args(args.iter().map(|a| a.to_string()))
    }

    #[test]
    fn only_a_command_without_mistakes_starts_a_build() {
        let real = parse(&[]).unwrap();
        assert!(!real.trial && real.out.ends_with("src-tauri/resources/content.db"));
        let trial = parse(&["--out", "/tmp/c.db", "--data-dir", "/tmp/d", "--refresh"]).unwrap();
        assert!(trial.trial && trial.refresh && !trial.check);
        assert_eq!(trial.out, Path::new("/tmp/c.db"));
        assert_eq!(trial.data, Path::new("/tmp/d"));
        assert!(parse(&["--help"]).unwrap().help);
        let trial = parse(&["--unread", "/tmp/u", "--out", "/tmp/c.db"]).unwrap();
        assert_eq!(trial.unread, Some(PathBuf::from("/tmp/u")));
        let read = parse(&["--read", "/tmp/u"]).unwrap().read;
        assert_eq!(read, Some(PathBuf::from("/tmp/u")));
        // each of these once built over the real database
        for bad in [
            &["--output", "/tmp/c.db"][..],
            &["--out=/tmp/c.db"],
            &["/tmp/c.db"],
            &["--out"],
            &["--out", "--refresh"],
            &["--credits", ""],
            // what nobody has read is not for players
            &["--unread", "/tmp/u"],
        ] {
            assert!(parse(bad).is_err(), "accepted {bad:?}");
        }
    }

    /// A correction that no build has taken in is no correction: the files of
    /// `curation/` and the database go together. After a change to one of them
    /// build the database again, and publish it (docs/WORD_DATABASE.md).
    #[test]
    fn the_database_was_built_with_the_corrections_as_they_are() {
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/content.db");
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
        let conn = rusqlite::Connection::open_with_flags(path, flags).unwrap();
        let built_with: String = conn
            .query_row(
                "SELECT value FROM meta WHERE key = 'sha256_curation'",
                [],
                |r| r.get(0),
            )
            .unwrap();
        assert_eq!(
            built_with,
            curation::fingerprint().unwrap(),
            "content.db was built before the last change in curation/"
        );
    }

    /// Nothing is pinned that nobody has read, as a trial build may have it
    /// (`--unread`).
    #[test]
    fn everything_in_the_database_was_read() {
        let root = Path::new(env!("CARGO_MANIFEST_DIR"));
        let ledger = read::Ledger::load(&root.join("curation")).unwrap();
        let path = root.join("../../src-tauri/resources/content.db");
        let sentences = db::read_sentences(&path).unwrap();
        let unread: Vec<_> = (sentences.iter())
            .filter(|(es, en)| ledger.sentence(es, en) != read::Reading::Right)
            .collect();
        let some = &unread[..unread.len().min(20)];
        assert!(unread.is_empty(), "{} sentences: {some:#?}", unread.len());

        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
        let conn = rusqlite::Connection::open_with_flags(path, flags).unwrap();
        // name, and what is said of it: see `read::cards`
        let cards = |sql: &str| -> Vec<read::Card> {
            let mut query = conn.prepare(sql).unwrap();
            let columns = query.column_count();
            let rows = query.query_map([], |r| {
                let says: Result<Vec<String>, _> = (1..columns).map(|n| r.get(n)).collect();
                Ok(read::Card {
                    name: r.get(0)?,
                    says: says?,
                })
            });
            rows.unwrap().collect::<Result<_, _>>().unwrap()
        };
        for sql in [
            "SELECT lemma, IFNULL(article, '-'), pos,
                    IFNULL(NULLIF(TRIM(IFNULL(register, '') || ' ' || IFNULL(region, '')), ''), '-'),
                    gloss_en, IFNULL(gloss_es, '-')
             FROM words",
            "SELECT es, IIF(register IS NULL, '-', '18+'), gloss_en, example_es, example_en
             FROM phrases",
            "SELECT a.lemma || ' = ' || b.lemma, meaning
             FROM synonyms JOIN words a ON a.id = word_id JOIN words b ON b.id = synonym_id",
        ] {
            let cards = cards(sql);
            assert!(cards.len() > 1000);
            read::all_read(&ledger, &cards).unwrap();
        }
    }

    /// Holds the database itself against the lists: one built before a line
    /// was added to them, or by a pipeline that no longer heeds them, isn't
    /// fit to be pinned. This test and the one above need
    /// scripts/fetch-content-db.sh.
    #[test]
    fn the_database_keeps_to_the_lists_of_what_is_fit_to_show() {
        use unfit::Verdict;
        let blocked = sentences::blocklist(include_str!("../curation/bad_sentences.txt"));
        let blocked = |es: &str| blocked.contains(&sentences::sentence_key(es));
        let unfit = unfit::listed();
        let path =
            Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/content.db");
        let flags = rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY;
        let conn = rusqlite::Connection::open_with_flags(path, flags).unwrap();
        type Row = (String, String, Option<String>, bool);
        let rows = |sql: &str| -> Vec<Row> {
            let mut query = conn.prepare(sql).unwrap();
            let rows = query
                .query_map([], |r| Ok((r.get(0)?, r.get(1)?, r.get(2)?, r.get(3)?)))
                .unwrap();
            rows.collect::<Result<_, _>>().unwrap()
        };
        let mut wrong: Vec<String> = Vec::new();

        // a word is for the 18+ sessions when registers.tsv says so, and none
        // that isn't has a rude meaning, unless it was judged plain
        let registers = lexicon::curated_registers();
        for (word, gloss, register, _) in
            rows("SELECT lemma, IFNULL(gloss_en, ''), register, 0 FROM words")
        {
            let fine = match registers.get(word.as_str()) {
                Some(curated) => register.as_deref() == *curated,
                None => register.is_some() || !unfit::is_rude(&gloss),
            };
            if !fine {
                wrong.push(format!("word: {word} = {gloss} ({register:?})"));
            }
        }

        // a sentence is for them when its words say so, those of either language
        let sentences = rows(
            "SELECT es, en, register, EXISTS(
               SELECT 1 FROM sentence_links JOIN words ON words.id = word_id
               WHERE sentence_id = sentences.id AND words.register IS NOT NULL)
             FROM sentences",
        );
        assert!(sentences.len() > 50_000, "only {}", sentences.len());
        for (es, en, register, rude) in &sentences {
            let fine = match unfit.judge(es, en, *rude) {
                Verdict::Plain => register.is_none(),
                Verdict::Adult => register.as_deref() == Some("vulgar"),
                Verdict::Out(_) => false,
            };
            if !fine || blocked(es) {
                wrong.push(format!("sentence: {es} = {en} ({register:?})"));
            }
        }

        // and so is a phrase, or when Wiktionary says so. One that isn't has
        // nothing about it that is
        for (text, texts) in [
            ("es", "es, gloss_en"),
            ("example_es", "example_es, example_en"),
        ] {
            for (es, en, register, rude) in rows(&format!(
                "SELECT {texts}, register, EXISTS(
                   SELECT 1 FROM phrase_words JOIN words ON words.id = word_id
                   WHERE phrase_id = phrases.id AND words.register IS NOT NULL)
                 FROM phrases"
            )) {
                let verdict = unfit.judge(&es, &en, rude);
                let fine = verdict == Verdict::Plain
                    || verdict == Verdict::Adult && register.as_deref() == Some("vulgar");
                if !fine || blocked(&es) {
                    wrong.push(format!("phrase, {text}: {es} = {en} ({register:?})"));
                }
            }
        }
        assert!(
            wrong.is_empty(),
            "{} to mend and rebuild: {wrong:#?}",
            wrong.len()
        );
    }
}
