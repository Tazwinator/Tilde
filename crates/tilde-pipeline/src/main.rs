//! Builds the offline content database (src-tauri/resources/content.db) from
//! open data. See `sources.rs` for the datasets and their licenses.
//!
//! Usage: cargo run --release -p tilde-pipeline [--out path] [--data-dir dir]
//!        [--credits path] [--check | --refresh]
//! It builds from saved copies of the datasets, pinned in `sources.tsv` and
//! kept in the data dir (default: `data/` at the repo root), where any that is
//! missing is downloaded to.
//! `--check` only says whether the sites have anything newer. `--refresh`
//! downloads what they have today, some 3.5 GB, saves and pins new copies, and
//! builds from those.
//! `--credits` also writes how often each lemma's forms occur (lemma<TAB>count,
//! most frequent first), to judge curation by.
//!
//! A build to the default path also records the ids of new lemmas in
//! `curation/word_ids.tsv`; commit that file together with the database.
//! With `--out` (a trial build) the registry is read but left alone.

mod db;
mod definiciones;
mod evidence;
mod frequency;
mod ids;
mod lexicon;
mod phrases;
mod sentences;
mod sources;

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
CC BY 2.0 FR; the database names the author of each. \
Some glosses and definitions were written or reworded for Tilde. \
This word database is shared under CC BY-SA 4.0 \
(creativecommons.org/licenses/by-sa/4.0).";

struct Args {
    out: PathBuf,
    data: PathBuf,
    /// Building somewhere other than the committed database.
    trial: bool,
    credits: Option<PathBuf>,
    check: bool,
    refresh: bool,
}

fn parse_args() -> Args {
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../..");
    let mut out = root.join("src-tauri/resources/content.db");
    let mut data = root.join("data");
    let mut trial = false;
    let mut credits = None;
    let (mut check, mut refresh) = (false, false);
    let mut it = std::env::args().skip(1);
    while let Some(a) = it.next() {
        match a.as_str() {
            "--out" => {
                out = it.next().map(PathBuf::from).unwrap_or(out);
                trial = true;
            }
            "--data-dir" => data = it.next().map(PathBuf::from).unwrap_or(data),
            "--check" => check = true,
            "--refresh" => refresh = true,
            "--credits" => credits = it.next().map(PathBuf::from),
            other => eprintln!("unknown arg {other}"),
        }
    }
    Args {
        out,
        data,
        trial,
        credits,
        check,
        refresh,
    }
}

/// The value, or the error on the way out: nothing here is worth going on
/// without.
fn or_exit<T>(result: Result<T, String>) -> T {
    result.unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(1);
    })
}

/// "2026-12-30", in UTC.
fn today() -> String {
    // days since 1970 to a date, by Howard Hinnant's method
    let z = chrono_like_now().parse::<i64>().unwrap_or(0) / 86_400 + 719_468;
    let (era, doe) = (z / 146_097, z % 146_097);
    let yoe = (doe - doe / 1460 + doe / 36_524 - doe / 146_096) / 365;
    let doy = doe - (365 * yoe + yoe / 4 - yoe / 100);
    let mp = (5 * doy + 2) / 153;
    let (d, m) = (doy - (153 * mp + 2) / 5 + 1, (mp + 2) % 12 + 1);
    let y = yoe + era * 400 + i64::from(m <= 2);
    format!("{y}-{m:02}-{d:02}")
}

/// The lines of a hand-kept file in `curation/`, without its comments.
fn listed(text: &str) -> impl Iterator<Item = &str> {
    text.lines()
        .map(str::trim)
        .filter(|l| !l.is_empty() && !l.starts_with('#'))
}

fn main() {
    let args = parse_args();
    println!("== Tilde content pipeline ==");
    let pins_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("sources.tsv");
    if args.check {
        return sources::check(&or_exit(sources::Pins::load(&pins_path)));
    }
    std::fs::create_dir_all(&args.data).expect("create data dir");
    if let Some(parent) = args.out.parent() {
        std::fs::create_dir_all(parent).expect("create output dir");
    }

    // read first: without the registry every word would get a new id
    let registry_path = Path::new(env!("CARGO_MANIFEST_DIR")).join("curation/word_ids.tsv");
    let mut registry = ids::Registry::load(&registry_path).unwrap_or_else(|e| {
        eprintln!("error: {e}");
        std::process::exit(1);
    });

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
    // sentences judged wrong or misleading, never to be an example
    let blocked = sentences::blocklist(include_str!("../curation/bad_sentences.txt"));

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
    let index = lexicon::Index::build(sources::read_gz(&wiktionary_path));

    println!("[3/5] lemmatizing and ranking the frequency lists");
    let rank = |path: &Path| index.rank(&frequency::read(sources::read_gz(path)));
    let ranked = frequency::blend(rank(&films_path), rank(&youtube_path));
    if let Some(path) = &args.credits {
        let lines: String = ranked
            .iter()
            .map(|(w, c)| format!("{w}\t{c:.3}\n"))
            .collect();
        std::fs::write(path, lines).unwrap_or_else(|e| panic!("write {}: {e}", path.display()));
    }
    let shortlist: HashSet<String> = ranked
        .iter()
        .enumerate()
        .filter(|(i, (w, _))| *i < MAX_WORDS + 2_000 || registry.knows(w))
        .map(|(_, (w, _))| w.clone())
        .collect();

    println!("[4/5] glosses, inflections and conjugation tables");
    let tatoeba = sentences::load_tatoeba(sources::read_gz(&tatoeba_path));
    let mut details = lexicon::details(
        sources::read_gz(&wiktionary_path),
        &shortlist,
        &index,
        &overrides,
        &evidence::Evidence::new(&tatoeba, &english),
    );
    let mut words: Vec<lexicon::Lemma> = ranked
        .iter()
        .filter_map(|(w, _)| details.lemmas.remove(w))
        .enumerate()
        .filter(|(i, w)| *i < MAX_WORDS || registry.knows(&w.lemma))
        .map(|(_, w)| w)
        .collect();
    // needs the final list: a counterpart is a form until it is a word itself
    let counterparts = lexicon::drop_counterparts(&mut words);
    let wanted: HashMap<String, String> = words
        .iter()
        .map(|w| (w.lemma.clone(), w.pos.clone()))
        .collect();
    let curated = definiciones::curated(include_str!("../curation/definiciones.tsv"));
    let mut definitions =
        definiciones::spanish_definitions(sources::read_gz(&wikcionario_path), &wanted, &curated);
    for w in &mut words {
        w.gloss_es = definitions.remove(&w.lemma);
    }
    let defined = words.iter().filter(|w| w.gloss_es.is_some()).count();
    // rows for words that have left the list
    let unused = definiciones::unused(&curated, &wanted);
    let verbs = words.iter().filter(|w| !w.conjugations.is_empty()).count();
    let latam: Vec<&str> = words
        .iter()
        .filter(|w| w.region.is_some())
        .map(|w| w.lemma.as_str())
        .collect();
    let vulgar: Vec<&str> = words
        .iter()
        .filter(|w| w.register.is_some())
        .map(|w| w.lemma.as_str())
        .collect();
    println!(
        "  words: {}  verbs with tables: {verbs}  Spanish definitions: {defined}",
        words.len()
    );
    println!("  counterpart forms dropped: {counterparts}");
    println!("  unused curated definitions: {}", unused.len());
    // every one of them: each is a row to take out of the file
    for row in unused.chunks(10) {
        println!("    {}", row.join(" "));
    }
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
    println!(
        "  vulgar ({}): {}",
        vulgar.len(),
        vulgar
            .iter()
            .take(30)
            .copied()
            .collect::<Vec<_>>()
            .join(" ")
    );

    println!("[5/5] example sentences and phrases");
    let mut pairs: Vec<sentences::Pair> = std::mem::take(&mut details.examples)
        .into_iter()
        .map(|(word, es, en)| sentences::Pair {
            es,
            en,
            credit: sentences::Credit {
                source: "wiktionary",
                reference: word,
                author: String::new(),
            },
        })
        .collect();
    pairs.extend(tatoeba);
    let word_ids = registry.assign(words.iter().map(|w| w.lemma.as_str()));
    let linker = sentences::Linker::new(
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
                untaught: w.register.is_some() || w.region.is_some(),
            }),
        english,
    );
    let picked = sentences::pick(&pairs, &linker, &blocked);
    let with_examples: HashSet<i64> = picked
        .iter()
        .flat_map(|p| p.links.iter().map(|l| l.word_id))
        .collect();
    println!(
        "  {} of {} pairs picked; {} words have examples",
        picked.len(),
        pairs.len(),
        with_examples.len()
    );
    let stale = sentences::not_found(&blocked, &pairs);
    println!(
        "  blocklisted sentences found: {} of {}",
        blocked.len() - stale.len(),
        blocked.len()
    );
    // each is a line to take out of the file
    for line in &stale {
        println!("    in no source (curation/bad_sentences.txt): {line}");
    }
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
            .filter(|(_, id)| !with_examples.contains(id))
            .map(|(w, _)| w.lemma.as_str())
            .collect()
    };
    let (top_2000, top_5000) = (without(2_000), without(5_000));
    println!(
        "  without a usable example: {} of the top 2,000, {} of the top 5,000",
        top_2000.len(),
        top_5000.len()
    );
    for row in top_2000.chunks(10) {
        println!("    {}", row.join(" "));
    }

    let not_synonyms: HashSet<(&str, &str)> = listed(include_str!("../curation/bad_synonyms.tsv"))
        .map(|l| {
            l.split_once('\t')
                .unwrap_or_else(|| panic!("bad_synonyms.tsv: expected two words: {l:?}"))
        })
        .collect();
    let synonyms = lexicon::synonyms_of(&words, &word_ids, &not_synonyms);
    let kept_phrases = phrases::pick(
        &details.phrases,
        &pairs,
        &words,
        &word_ids,
        &linker,
        &listed(include_str!("../curation/bad_phrases.txt")).collect(),
    );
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
        "  phrases: {} of {}",
        kept_phrases.len(),
        details.phrases.len()
    );

    let sha = |s: &sources::Source| pins.files[s.file].0.clone();
    let meta = [
        ("built_at", chrono_like_now()),
        ("word_count", words.len().to_string()),
        ("verb_count", verbs.to_string()),
        ("sentence_count", picked.len().to_string()),
        ("sources", ATTRIBUTION.to_string()),
        ("phrase_count", kept_phrases.len().to_string()),
        ("source_release", pins.tag.clone()),
        ("sha256_films", sha(&sources::FILMS)),
        ("sha256_youtube", sha(&sources::YOUTUBE)),
        ("sha256_wiktionary", sha(&sources::WIKTIONARY)),
        ("sha256_wikcionario", sha(&sources::WIKCIONARIO)),
        ("sha256_tatoeba", sha(&sources::TATOEBA)),
    ];
    // what the pinned database had, to report what this build changes
    let committed =
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../src-tauri/resources/content.db");
    if !committed.exists() {
        eprintln!(
            "note: no src-tauri/resources/content.db to compare with, so there will be no \
             report of what changed; run ./scripts/fetch-content-db.sh first to get one"
        );
    }
    let before = db::read_words(&committed).unwrap_or_default();
    let content = db::Content {
        words: &words,
        ids: &word_ids,
        sentences: &picked,
        synonyms: &synonyms,
        phrases: &kept_phrases,
        meta: &meta,
    };
    or_exit(db::write(&args.out, &content));
    println!("wrote {}", args.out.display());

    let after: Vec<ids::Listed> = words
        .iter()
        .zip(&word_ids)
        .enumerate()
        .map(|(i, (w, id))| ids::Listed {
            lemma: w.lemma.clone(),
            id: *id,
            rank: i as i64 + 1,
            gloss: w.gloss.clone(),
        })
        .collect();
    print!("{}", ids::report(&before, &after));
    if args.trial {
        println!("trial build: curation/word_ids.tsv left as it was");
    } else {
        registry.save(&registry_path).unwrap_or_else(|e| {
            eprintln!("error: {e}");
            std::process::exit(1);
        });
        println!(
            "updated {}; commit it with the database",
            registry_path.display()
        );
    }
}

/// Seconds since the Unix epoch (avoids a date-time dependency for one field).
fn chrono_like_now() -> String {
    std::time::SystemTime::now()
        .duration_since(std::time::UNIX_EPOCH)
        .map(|d| d.as_secs().to_string())
        .unwrap_or_default()
}
