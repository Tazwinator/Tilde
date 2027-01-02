//! The sentences that Tilde's own texts quote: the questions of the grammar
//! lessons, the situations on the progress screen, the examples of the
//! expressions that come with a level. Each of those files names its
//! sentences by their numbers on Tatoeba ("@ 576768 Shishir"). A rebuild that
//! dropped one, for a dozen others that show its words as well, would leave a
//! lesson with a hole in it.

use std::collections::HashSet;
use std::path::Path;

/// Where the texts are, in `crates/tilde-app`: files, and folders of them.
const TEXTS: [&str; 3] = ["situations.txt", "gifts.txt", "lessons"];

/// The numbers on Tatoeba of every sentence that the texts in `app` quote.
pub fn numbers(app: &Path) -> Result<HashSet<String>, String> {
    let mut found = HashSet::new();
    for name in TEXTS {
        let path = app.join(name);
        let cannot = |e| format!("{}: {e}", path.display());
        if path.is_dir() {
            for file in std::fs::read_dir(&path).map_err(cannot)? {
                let text = std::fs::read_to_string(file.map_err(cannot)?.path()).map_err(cannot)?;
                found.extend(numbers_in(&text));
            }
        } else {
            found.extend(numbers_in(&std::fs::read_to_string(&path).map_err(cannot)?));
        }
    }
    if found.is_empty() {
        return Err(format!("no text in {} quotes a sentence", app.display()));
    }
    Ok(found)
}

fn numbers_in(text: &str) -> impl Iterator<Item = String> + '_ {
    text.lines()
        .filter_map(|line| line.strip_prefix("@ ")?.split(' ').next())
        .filter(|number| number.chars().all(|c| c.is_ascii_digit()))
        .map(String::from)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_sentences_of_the_apps_texts_are_found() {
        assert_eq!(
            numbers_in("? Tom [es] mi amigo.\n= Tom is my friend.\n@ 576768 Shishir\n@nobody\n")
                .collect::<Vec<_>>(),
            ["576768"]
        );
        let app = Path::new(env!("CARGO_MANIFEST_DIR")).join("../tilde-app");
        let found = numbers(&app).unwrap();
        // one of a situation, one of a gift, one of a lesson
        for number in ["762940", "10263671", "576768"] {
            assert!(found.contains(number), "{number}");
        }
        assert!(numbers(&app.join("nowhere")).is_err());
    }
}
