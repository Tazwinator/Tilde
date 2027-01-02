//! What the hand-kept files in `curation/` have in common.

use sha2::{Digest, Sha256};
use std::path::{Path, PathBuf};

/// The rows of a file: its lines without the comments and the blank ones.
pub fn rows(text: &'static str) -> impl Iterator<Item = &'static str> {
    text.lines()
        .filter(|l| !l.starts_with('#') && !l.trim().is_empty())
}

/// `one<TAB>other` rows. Anything else stops the build, naming the row: one
/// that is silently dropped is a correction that is silently lost.
pub fn pairs(
    text: &'static str,
    file: &'static str,
) -> impl Iterator<Item = (&'static str, &'static str)> {
    rows(text).map(move |line| {
        let fields: Vec<&str> = line.split('\t').map(str::trim).collect();
        match fields[..] {
            [one, other] if !one.is_empty() && !other.is_empty() => (one, other),
            _ => panic!("{file}: expected two words and a tab between them: {line:?}"),
        }
    })
}

/// One hash over every file in `curation/`: which corrections a database was
/// built with.
pub fn fingerprint() -> Result<String, String> {
    let dir = Path::new(env!("CARGO_MANIFEST_DIR")).join("curation");
    let wrong = |e: std::io::Error| format!("read {}: {e}", dir.display());
    let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
        .map_err(wrong)?
        .map(|entry| entry.map(|e| e.path()))
        .collect::<Result<_, _>>()
        .map_err(wrong)?;
    // the build itself adds new words to this one
    files.retain(|f| f.file_name().is_some_and(|name| name != "word_ids.tsv"));
    files.sort();
    let mut hash = Sha256::new();
    for file in files {
        hash.update(file.file_name().unwrap_or_default().as_encoded_bytes());
        hash.update(std::fs::read(&file).map_err(wrong)?);
    }
    Ok(format!("{:x}", hash.finalize()))
}
