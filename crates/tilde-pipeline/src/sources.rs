//! Source datasets: where they come from, and the saved copies a build reads.
//!
//! The sites these come from replace their files in place, and drop some, so a
//! build never reads them directly. `refresh` downloads the current files and
//! boils them down to snapshots: one file per source, holding only what is
//! Spanish. `sources.tsv` pins each by SHA-256, the snapshots themselves are
//! kept on a release page (scripts/publish-sources.sh), and `fetch` gets from
//! there whatever isn't in the data folder. So any build can be repeated,
//! whatever has become of the sites.

use crate::frequency;
use serde::Deserialize;
use sha2::{Digest, Sha256};
use std::collections::HashMap;
use std::fs::File;
use std::io::{BufRead, BufReader, BufWriter, Read, Write};
use std::path::{Path, PathBuf};

/// Where the snapshots are published, one release per refresh.
const RELEASES: &str = "https://github.com/Tazwinator/Tilde/releases/download";

/// A dataset, and the snapshot a build reads it from.
pub struct Source {
    pub name: &'static str,
    /// The snapshot, in the data folder and on the release page.
    pub file: &'static str,
    /// What the snapshot is made from. The first is the one whose date tells
    /// whether there is anything newer.
    origins: &'static [&'static str],
    make: fn(&[PathBuf], &Path) -> Result<(), String>,
}

pub const WIKTIONARY: Source = Source {
    name: "English Wiktionary, its Spanish entries (kaikki.org)",
    file: "enwiktionary-es.jsonl.gz",
    // every language there is, 3 GB: the ready-made Spanish file is marked
    // for removal
    origins: &["https://kaikki.org/dictionary/raw-wiktextract-data.jsonl.gz"],
    make: |from, to| spanish_entries(&from[0], to),
};

pub const WIKCIONARIO: Source = Source {
    name: "Wikcionario, the Spanish Wiktionary (kaikki.org)",
    file: "eswiktionary-es.jsonl.gz",
    origins: &["https://kaikki.org/eswiktionary/raw-wiktextract-data.jsonl.gz"],
    make: |from, to| spanish_entries(&from[0], to),
};

pub const TATOEBA: Source = Source {
    name: "Tatoeba, Spanish sentences with their English",
    file: "tatoeba-es-en.tsv.gz",
    origins: &[
        "https://downloads.tatoeba.org/exports/per_language/spa/spa_sentences_detailed.tsv.bz2",
        "https://downloads.tatoeba.org/exports/per_language/eng/eng_sentences_detailed.tsv.bz2",
        "https://downloads.tatoeba.org/exports/per_language/spa/spa-eng_links.tsv.bz2",
        "https://downloads.tatoeba.org/exports/user_languages.tar.bz2",
        "https://downloads.tatoeba.org/exports/users_sentences.csv",
    ],
    make: |from, to| tatoeba_pairs(from, to),
};

pub const FILMS: Source = Source {
    name: "FrequencyWords, from film subtitles (OpenSubtitles 2018)",
    file: "frequencywords-es.tsv.gz",
    origins: &["https://raw.githubusercontent.com/hermitdave/FrequencyWords/master/content/2018/es/es_full.txt"],
    make: |from, to| {
        let text = BufReader::new(open(&from[0])?);
        frequency::snapshot(frequency::frequency_words(text)?, to)
    },
};

pub const YOUTUBE: Source = Source {
    name: "TUBELEX, from YouTube subtitles",
    file: "tubelex-es.tsv.gz",
    origins: &[
        "https://raw.githubusercontent.com/naist-nlp/tubelex/main/frequencies/tubelex-es.tsv.xz",
    ],
    make: |from, to| {
        let mut text = Vec::new();
        lzma_rs::xz_decompress(&mut BufReader::new(open(&from[0])?), &mut text)
            .map_err(|e| format!("{}: {e:?}", from[0].display()))?;
        frequency::snapshot(frequency::tubelex(text.as_slice())?, to)
    },
};

pub const ALL: [&Source; 5] = [&WIKTIONARY, &WIKCIONARIO, &TATOEBA, &FILMS, &YOUTUBE];

/// `sources.tsv`: the snapshots this version of the pipeline builds from.
#[derive(Debug, PartialEq, Default)]
pub struct Pins {
    /// The release they are published under: "sources-2026-12-30".
    pub tag: String,
    /// file → (SHA-256, the date of the file it was made from)
    pub files: HashMap<String, (String, String)>,
}

const HEADER: &str = "\
# The snapshots of the source datasets that content.db is built from: file,
# SHA-256, and the date of the upstream file it was made from. Written by
# `tilde-pipeline --refresh`. The files are on the release page named here;
# docs/WORD_DATABASE.md says how to look for newer ones and publish them.
";

impl Pins {
    pub fn parse(text: &str) -> Result<Pins, String> {
        let mut pins = Pins::default();
        for (n, line) in text.lines().enumerate() {
            if line.starts_with('#') || line.trim().is_empty() {
                continue;
            }
            match line.split('\t').collect::<Vec<_>>()[..] {
                ["release", tag] => pins.tag = tag.to_string(),
                [file, sha, date] if sha.len() == 64 => {
                    let pin = (sha.to_string(), date.to_string());
                    pins.files.insert(file.to_string(), pin);
                }
                _ => return Err(format!("sources.tsv line {}: {line:?}", n + 1)),
            }
        }
        match pins.tag.is_empty() {
            true => Err("sources.tsv names no release".into()),
            false => Ok(pins),
        }
    }

    fn to_tsv(&self) -> String {
        let mut out = format!("{HEADER}release\t{}\n", self.tag);
        for source in ALL {
            if let Some((sha, date)) = self.files.get(source.file) {
                out.push_str(&format!("{}\t{sha}\t{date}\n", source.file));
            }
        }
        out
    }

    pub fn load(path: &Path) -> Result<Pins, String> {
        let text =
            std::fs::read_to_string(path).map_err(|e| format!("read {}: {e}", path.display()))?;
        Pins::parse(&text)
    }
}

/// The path of a source's snapshot, downloaded into `data` if it isn't there.
/// One that doesn't match its pin is an error.
pub fn fetch(source: &Source, pins: &Pins, data: &Path) -> Result<PathBuf, String> {
    let (expected, _) = pins
        .files
        .get(source.file)
        .ok_or_else(|| format!("{} is not in sources.tsv", source.file))?;
    let path = data.join(source.file);
    if path.exists() {
        println!("  {}: {}", source.name, path.display());
    } else {
        let url = format!("{RELEASES}/{}/{}", pins.tag, source.file);
        println!("  {}: GET {url}", source.name);
        download(&url, &path)?;
    }
    let hash = sha256_file(&path)?;
    if hash != *expected {
        return Err(format!(
            "{} has SHA-256 {hash}, but sources.tsv has {expected}; delete it to download it again",
            path.display()
        ));
    }
    Ok(path)
}

/// The word database that `pin` (src-tauri/resources/content.db.pin) names:
/// the one players have, whose word ids a build must keep. `local` is it until
/// the first build replaces it; from then on it is downloaded into `data`, so
/// that no build is ever compared with an earlier try of its own.
pub fn published_database(pin: &Path, local: &Path, data: &Path) -> Result<PathBuf, String> {
    let text = std::fs::read_to_string(pin).map_err(|e| format!("read {}: {e}", pin.display()))?;
    let value = |key: &str| {
        text.lines()
            .find_map(|l| l.strip_prefix(key)?.strip_prefix('='))
            .ok_or_else(|| format!("{} has no {key}", pin.display()))
    };
    let (release, sha) = (value("CONTENT_DB_RELEASE")?, value("CONTENT_DB_SHA256")?);
    if local.exists() && sha256_file(local)? == sha {
        return Ok(local.to_path_buf());
    }
    let path = data.join(format!("{release}.db"));
    if !path.exists() {
        let url = format!("{RELEASES}/{release}/content.db");
        println!("  the published database, to compare with: GET {url}");
        download(&url, &path)?;
    }
    match sha256_file(&path)? == sha {
        true => Ok(path),
        false => Err(format!(
            "{} is not the database that {} names; delete it to download it again",
            path.display(),
            pin.display()
        )),
    }
}

/// Downloads every dataset as it is today, makes the snapshots and pins them.
/// The downloads stay in `data/upstream`: a file already there is not fetched
/// again, so a refresh that failed half-way can go on, and deleting the folder
/// is what makes the next one start afresh.
pub fn refresh(data: &Path, pins_path: &Path, today: &str) -> Result<Pins, String> {
    let upstream = data.join("upstream");
    std::fs::create_dir_all(&upstream)
        .map_err(|e| format!("create {}: {e}", upstream.display()))?;
    let mut pins = Pins {
        tag: format!("sources-{today}"),
        ..Pins::default()
    };
    for source in ALL {
        println!("  {}", source.name);
        let mut from = Vec::new();
        for (i, url) in source.origins.iter().enumerate() {
            // two origins share a file name
            let name = url.rsplit('/').next().unwrap_or("");
            let path = upstream.join(format!("{}.{i}.{name}", source.file));
            if !path.exists() {
                println!("    GET {url}");
                download(url, &path)?;
            }
            from.push(path);
        }
        let to = data.join(source.file);
        (source.make)(&from, &to)?;
        let date = upstream_date(source).unwrap_or_else(|| today.to_string());
        let pin = (sha256_file(&to)?, date);
        pins.files.insert(source.file.to_string(), pin);
    }
    let tmp = pins_path.with_extension("tsv.tmp");
    std::fs::write(&tmp, pins.to_tsv())
        .and_then(|()| std::fs::rename(&tmp, pins_path))
        .map_err(|e| format!("write {}: {e}", pins_path.display()))?;
    Ok(pins)
}

/// Says, for each dataset, whether its site has a newer file than the one the
/// snapshot was made from. Downloads none of them.
pub fn check(pins: &Pins) {
    for source in ALL {
        let ours = pins.files.get(source.file).map_or("none", |(_, d)| d);
        let verdict = match upstream_date(source) {
            // these two are files in git, which come without a date
            None if source.origins[0].contains("githubusercontent") => {
                "in git; it has not changed in years, look by hand".to_string()
            }
            None => "the site did not say; look by hand".to_string(),
            Some(theirs) if theirs == ours => "no change".to_string(),
            Some(theirs) => format!("NEWER: {theirs}"),
        };
        println!("  {}\n    ours: {ours}; {verdict}", source.name);
    }
}

fn upstream_date(source: &Source) -> Option<String> {
    let response = agent()
        .head(source.origins[0])
        .header("user-agent", AGENT)
        .call()
        .ok()?;
    let date = response.headers().get("last-modified")?.to_str().ok()?;
    Some(date.to_string())
}

const AGENT: &str = "tilde-pipeline/0.3";

/// Trusts the certificates this machine trusts, as curl does.
fn agent() -> ureq::Agent {
    let tls = ureq::tls::TlsConfig::builder()
        .root_certs(ureq::tls::RootCerts::PlatformVerifier)
        .build();
    ureq::Agent::config_builder()
        .tls_config(tls)
        // `get` follows them
        .max_redirects(0)
        .max_redirects_will_error(false)
        .build()
        .into()
}

/// Release files are a redirect away. ureq reads the redirect's own body
/// before it follows it, and fails on an empty one sent in chunks.
fn get(url: &str) -> Result<ureq::http::Response<ureq::Body>, String> {
    let mut at = url.to_string();
    for _ in 0..5 {
        let response = agent()
            .get(&at)
            .header("user-agent", AGENT)
            .call()
            .map_err(|e| format!("{url}: {e}"))?;
        if !response.status().is_redirection() {
            return Ok(response);
        }
        at = response
            .headers()
            .get("location")
            .and_then(|to| to.to_str().ok())
            .ok_or_else(|| format!("{url}: a redirect to nowhere"))?
            .to_string();
    }
    Err(format!("{url}: too many redirects"))
}

/// Straight to disk: the largest of these is 3 GB.
fn download(url: &str, to: &Path) -> Result<(), String> {
    let response = get(url)?;
    let part = PathBuf::from(format!("{}.part", to.display()));
    let mut file = File::create(&part).map_err(|e| format!("create {}: {e}", part.display()))?;
    std::io::copy(&mut response.into_body().into_reader(), &mut file)
        .map_err(|e| format!("download {url}: {e}"))?;
    std::fs::rename(&part, to).map_err(|e| format!("rename {}: {e}", to.display()))
}

fn open(path: &Path) -> Result<File, String> {
    File::open(path).map_err(|e| format!("open {}: {e}", path.display()))
}

fn sha256_file(path: &Path) -> Result<String, String> {
    let mut hasher = Sha256::new();
    std::io::copy(&mut open(path)?, &mut hasher)
        .map_err(|e| format!("hash {}: {e}", path.display()))?;
    Ok(format!("{:x}", hasher.finalize()))
}

/// A gzip file written under a temporary name and renamed once it is whole.
/// It holds no date, so the same content always has the same hash.
pub fn write_gz(
    to: &Path,
    fill: impl FnOnce(&mut dyn Write) -> std::io::Result<()>,
) -> Result<(), String> {
    let part = PathBuf::from(format!("{}.part", to.display()));
    let write = || -> std::io::Result<()> {
        let file = BufWriter::new(File::create(&part)?);
        let mut gz = flate2::write::GzEncoder::new(file, flate2::Compression::new(6));
        fill(&mut gz)?;
        gz.finish()?.flush()?;
        std::fs::rename(&part, to)
    };
    write().map_err(|e| format!("write {}: {e}", to.display()))
}

/// Copies the Spanish entries of a dictionary dump, line by line as they are.
fn spanish_entries(from: &Path, to: &Path) -> Result<(), String> {
    #[derive(Deserialize)]
    struct Language {
        #[serde(default)]
        lang_code: String,
    }
    // Buffers of a megabyte: the dump unpacks to tens of gigabytes.
    let gz = flate2::read::MultiGzDecoder::new(BufReader::with_capacity(1 << 20, open(from)?));
    let mut lines = BufReader::with_capacity(1 << 20, gz);
    let mut kept = 0usize;
    write_gz(to, |out| {
        let mut line = Vec::new();
        while lines.read_until(b'\n', &mut line)? > 0 {
            // Most lines are other languages'. Only those that mention the
            // code are worth parsing: English entries do, in translations.
            let mentions = memchr::memmem::find(&line, br#""lang_code": "es""#).is_some();
            if mentions
                && serde_json::from_slice::<Language>(&line).is_ok_and(|l| l.lang_code == "es")
            {
                out.write_all(&line)?;
                kept += 1;
            }
            line.clear();
        }
        Ok(())
    })?;
    println!("    {kept} Spanish entries");
    match kept {
        0 => Err(format!("{}: no Spanish entries", from.display())),
        _ => Ok(()),
    }
}

/// How well its author says they speak a language, 0 to 5 (native).
type Skills = HashMap<String, u8>;

/// Joins Tatoeba's exports into one line per Spanish sentence that has an
/// English translation: id, text, author, translation's id, translation, its
/// author. Left out are sentences the site's reviewers marked as wrong, and
/// those by someone who says they speak the language poorly.
fn tatoeba_pairs(from: &[PathBuf], to: &Path) -> Result<(), String> {
    let [spa, eng, links, skills, reviews] = from else {
        return Err("Tatoeba is made of five files".into());
    };
    let bz = |path: &Path| -> Result<BufReader<bzip2::read::MultiBzDecoder<File>>, String> {
        let bz = bzip2::read::MultiBzDecoder::new(open(path)?);
        Ok(BufReader::with_capacity(1 << 20, bz))
    };
    let read = |what: &Path, e: std::io::Error| format!("read {}: {e}", what.display());

    // user_languages.tar.bz2: language, level, user, remarks
    let mut spanish: Skills = HashMap::new();
    let mut english: Skills = HashMap::new();
    let mut tar = tar::Archive::new(bz(skills)?);
    for file in tar.entries().map_err(|e| read(skills, e))? {
        let file = BufReader::new(file.map_err(|e| read(skills, e))?);
        for line in file.split(b'\n') {
            let line = line.map_err(|e| read(skills, e))?;
            let line = String::from_utf8_lossy(&line);
            let mut fields = line.split('\t');
            let (Some(lang), Some(level), Some(user)) =
                (fields.next(), fields.next(), fields.next())
            else {
                continue;
            };
            let list = match lang {
                "spa" => &mut spanish,
                "eng" => &mut english,
                _ => continue,
            };
            if let Ok(level) = level.parse() {
                list.insert(user.to_string(), level);
            }
        }
    }

    // users_sentences.csv: user, sentence, -1 (wrong), 0 (unsure) or 1 (fine)
    let mut score: HashMap<u64, i32> = HashMap::new();
    for line in BufReader::new(open(reviews)?).split(b'\n') {
        let line = line.map_err(|e| read(reviews, e))?;
        let line = String::from_utf8_lossy(&line);
        let mut fields = line.split('\t').skip(1);
        if let (Some(Ok(id)), Some(Ok(vote))) = (
            fields.next().map(str::parse::<u64>),
            fields.next().map(str::parse::<i32>),
        ) {
            *score.entry(id).or_default() += vote;
        }
    }

    // *_sentences_detailed: id, language, text, user, dates
    type Sentences = HashMap<u64, (String, String)>;
    let sentences = |path: &Path, skills: &Skills| -> Result<Sentences, String> {
        let mut out = HashMap::new();
        for line in bz(path)?.lines() {
            let line = line.map_err(|e| read(path, e))?;
            let mut fields = line.split('\t');
            let (Some(Ok(id)), Some(_), Some(text), Some(user)) = (
                fields.next().map(str::parse::<u64>),
                fields.next(),
                fields.next(),
                fields.next(),
            ) else {
                continue;
            };
            let weak = skills.get(user).is_some_and(|level| *level < 3);
            if !weak && score.get(&id).copied().unwrap_or(0) >= 0 {
                let text = text.split_whitespace().collect::<Vec<_>>().join(" ");
                out.insert(id, (text, user.to_string()));
            }
        }
        Ok(out)
    };
    let es = sentences(spa, &spanish)?;
    let en = sentences(eng, &english)?;

    // the translation to show: one by a native speaker, else the oldest
    let mut best: HashMap<u64, (bool, u64)> = HashMap::new();
    for line in bz(links)?.lines() {
        let line = line.map_err(|e| read(links, e))?;
        let Some((a, b)) = line.split_once('\t') else {
            continue;
        };
        let (Ok(a), Ok(b)) = (a.parse::<u64>(), b.trim().parse::<u64>()) else {
            continue;
        };
        let (true, Some((_, user))) = (es.contains_key(&a), en.get(&b)) else {
            continue;
        };
        let rank = (english.get(user) != Some(&5), b);
        let held = best.entry(a).or_insert(rank);
        *held = rank.min(*held);
    }
    let mut pairs: Vec<(u64, u64)> = best.into_iter().map(|(a, (_, b))| (a, b)).collect();
    pairs.sort_unstable();
    println!("    {} Spanish sentences with English", pairs.len());
    write_gz(to, |out| {
        for (a, b) in &pairs {
            let ((es, by), (en, en_by)) = (&es[a], &en[b]);
            writeln!(out, "{a}\t{es}\t{by}\t{b}\t{en}\t{en_by}")?;
        }
        Ok(())
    })
}

/// A snapshot, unpacked.
pub fn read_gz(path: &Path) -> BufReader<impl Read> {
    let file = File::open(path).unwrap_or_else(|e| panic!("open {}: {e}", path.display()));
    BufReader::with_capacity(1 << 20, flate2::read::GzDecoder::new(BufReader::new(file)))
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A folder of a test's own.
    fn folder(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tilde_src_{}_{name}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn unpacked(path: &Path) -> String {
        let mut text = String::new();
        read_gz(path).read_to_string(&mut text).unwrap();
        text
    }

    #[test]
    fn every_source_is_pinned() {
        let pins = Pins::parse(include_str!("../sources.tsv")).unwrap();
        for source in ALL {
            assert!(pins.files.contains_key(source.file), "{}", source.file);
        }
        assert_eq!(pins.files.len(), ALL.len());
        // and what a refresh writes is what it reads
        assert_eq!(Pins::parse(&pins.to_tsv()).unwrap(), pins);
    }

    #[test]
    fn a_build_is_compared_with_the_published_database_only() {
        let dir = folder("published");
        let (pin, local, data) = (dir.join("pin"), dir.join("content.db"), dir.join("data"));
        std::fs::create_dir_all(&data).unwrap();
        std::fs::write(&local, "published").unwrap();
        let sha = sha256_file(&local).unwrap();
        let lines = format!("# a remark\nCONTENT_DB_RELEASE=v1\nCONTENT_DB_SHA256={sha}\n");
        std::fs::write(&pin, lines).unwrap();
        assert_eq!(published_database(&pin, &local, &data), Ok(local.clone()));

        // once a build has replaced it, the copy in the data folder is used
        std::fs::write(&local, "a build").unwrap();
        let copy = data.join("v1.db");
        std::fs::write(&copy, "published").unwrap();
        assert_eq!(published_database(&pin, &local, &data), Ok(copy.clone()));
        std::fs::remove_file(&local).unwrap();
        assert_eq!(published_database(&pin, &local, &data), Ok(copy.clone()));

        // a damaged copy, or a pin that names none, is an error
        std::fs::write(&copy, "half of it").unwrap();
        assert!(published_database(&pin, &local, &data).is_err());
        std::fs::write(&pin, "CONTENT_DB_RELEASE=v1\n").unwrap();
        assert!(published_database(&pin, &local, &data).is_err());
        std::fs::remove_dir_all(&dir).unwrap();
    }

    #[test]
    fn a_damaged_pin_file_is_an_error() {
        assert!(Pins::parse("films.gz\tnot-a-hash\tdate\n").is_err());
        let err = Pins::parse("# only a remark\n").unwrap_err();
        assert!(err.contains("no release"), "{err}");
    }

    #[test]
    fn a_snapshot_that_is_not_the_pinned_one_is_refused() {
        let data = folder("fetch");
        let path = data.join(FILMS.file);
        write_gz(&path, |out| out.write_all(b"casa 1\n")).unwrap();
        let pin = |sha: String| Pins {
            tag: "sources-test".into(),
            files: [(FILMS.file.to_string(), (sha, String::new()))].into(),
        };
        let sha = sha256_file(&path).unwrap();
        assert_eq!(fetch(&FILMS, &pin(sha.clone()), &data).unwrap(), path);
        let err = fetch(&FILMS, &pin("0".repeat(64)), &data).unwrap_err();
        assert!(err.contains("sources.tsv has 000"), "{err}");
        // the same content is the same file, whenever it is written
        write_gz(&path, |out| out.write_all(b"casa 1\n")).unwrap();
        assert_eq!(sha256_file(&path).unwrap(), sha);
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn only_the_spanish_entries_of_a_dump_are_kept() {
        let data = folder("dump");
        let (from, to) = (data.join("raw.gz"), data.join("es.gz"));
        let casa = r#"{"word": "casa", "lang_code": "es"}"#;
        // an English entry names the code too, in its translations
        let house =
            r#"{"word": "house", "translations": [{"lang_code": "es"}], "lang_code": "en"}"#;
        let maison = r#"{"word": "maison", "lang_code": "fr"}"#;
        write_gz(&from, |out| writeln!(out, "{house}\n{casa}\n{maison}")).unwrap();
        spanish_entries(&from, &to).unwrap();
        assert_eq!(unpacked(&to), format!("{casa}\n"));
        // a dump without any is a dump that has changed its layout
        write_gz(&from, |out| writeln!(out, "{maison}")).unwrap();
        assert!(spanish_entries(&from, &to).is_err());
        std::fs::remove_dir_all(&data).unwrap();
    }

    #[test]
    fn tatoeba_sentences_come_with_their_best_translation() {
        let data = folder("tatoeba");
        let bz = |name: &str, content: &[u8]| {
            let path = data.join(name);
            let file = File::create(&path).unwrap();
            let mut bz = bzip2::write::BzEncoder::new(file, bzip2::Compression::fast());
            bz.write_all(content).unwrap();
            bz.finish().unwrap();
            path
        };
        let spa = "1\tspa\tHola,  Tom.\tana\td\td\n2\tspa\tMal dicho.\tana\td\td\n\
                   3\tspa\tYo hablar.\tnovice\td\td\n4\tspa\tSin inglés.\tana\td\td\n";
        let eng = "10\teng\tHi, Tom.\tbob\td\td\n11\teng\tHello, Tom.\tnative\td\td\n\
                   12\teng\tBadly said.\tnative\td\td\n13\teng\tMe speak.\tnative\td\td\n";
        let mut tar = tar::Builder::new(Vec::new());
        let levels = b"spa\t5\tana\t\nspa\t1\tnovice\t\neng\t5\tnative\t\neng\t4\tbob\t\n";
        let mut header = tar::Header::new_gnu();
        header.set_size(levels.len() as u64);
        tar.append_data(&mut header, "user_languages.csv", &levels[..])
            .unwrap();
        let reviews = data.join("users_sentences.csv");
        std::fs::write(&reviews, "bob\t2\t-1\td\td\nbob\t1\t1\td\td\n").unwrap();
        let from = [
            bz("spa", spa.as_bytes()),
            bz("eng", eng.as_bytes()),
            bz("links", b"1\t10\n1\t11\n2\t12\n3\t13\n4\t99\n"),
            bz("skills", &tar.into_inner().unwrap()),
            reviews,
        ];
        let to = data.join("pairs.gz");
        tatoeba_pairs(&from, &to).unwrap();
        // the native speaker's English, though it is the later one; and not
        // the sentence a reviewer marked wrong, a beginner's, or one without
        // a translation
        assert_eq!(
            unpacked(&to),
            "1\tHola, Tom.\tana\t11\tHello, Tom.\tnative\n"
        );
        std::fs::remove_dir_all(&data).unwrap();
    }
}
