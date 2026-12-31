//! What a new level brings: an expression that people really use in Spain, to
//! keep. They are in `gifts.txt`, one for each level, the first for level 1.
//! A gift is worth something outside Tilde too, and nothing is lost by not
//! having it yet.
//!
//! ```text
//! ## tirar la toalla            the expression
//! = to throw in the towel       what it means
//! ~ to throw the towel          word for word, if that says something else
//! Es dejar de intentar algo.    when it is said
//! = It is to stop trying something.
//! ? No tires la toalla.         an example from the word database
//! = Don't throw in the towel.
//! @ 1272433 marcelostockle      its number on Tatoeba, and who wrote it
//! ```
//!
//! An example without a number came with a set phrase of the database.

use std::sync::LazyLock;
use tilde_core::types::{Bilingual, Gift};

/// The gifts of every level that has one, from level 1 on.
pub fn all() -> &'static [Gift] {
    static GIFTS: LazyLock<Vec<Gift>> =
        LazyLock::new(|| parse(include_str!("../gifts.txt")).unwrap_or_else(|e| panic!("gifts.txt: {e}")));
    &GIFTS
}

/// What this level brings. Nothing for level 0, where everybody starts, nor
/// for a level beyond the last gift.
pub fn of_level(level: i32) -> Option<&'static Gift> {
    all().get(usize::try_from(level).ok()?.checked_sub(1)?)
}

/// The gifts of a player who has reached this level.
pub fn up_to(level: i32) -> &'static [Gift] {
    let all = all();
    &all[..usize::try_from(level).unwrap_or(0).min(all.len())]
}

fn parse(text: &str) -> Result<Vec<Gift>, String> {
    let mut gifts: Vec<Gift> = Vec::new();
    let mut lines = text
        .lines()
        .enumerate()
        .map(|(i, line)| (i + 1, line.trim()))
        .filter(|(_, line)| !line.is_empty() && !line.starts_with("# "))
        .peekable();
    while let Some((at, line)) = lines.next() {
        let Some(es) = line.strip_prefix("## ") else { return Err(format!("line {at}: \"{line}\" is not where a gift starts")) };
        let mut next = |mark: &str| lines.next_if(|(_, line)| line.starts_with(mark)).map(|(_, line)| line[mark.len()..].trim().to_string());
        let missing = |what: &str| format!("line {at}: \"{es}\" has no {what}");
        let en = next("= ").ok_or_else(|| missing("English"))?;
        let literal = next("~ ");
        let when = Bilingual { es: next("").ok_or_else(|| missing("text"))?, en: next("= ").ok_or_else(|| missing("English of its text"))? };
        let example = Bilingual { es: next("? ").ok_or_else(|| missing("example"))?, en: next("= ").ok_or_else(|| missing("English of its example"))? };
        let author = next("@ ").and_then(|from| from.split_once(' ').map(|(_, author)| author.to_string()));
        gifts.push(Gift { level: gifts.len() as i32 + 1, es: es.trim().into(), en, literal, when, example, author });
    }
    Ok(gifts)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_level_brings_one_gift_and_the_first_none() {
        assert!(of_level(0).is_none() && up_to(0).is_empty() && up_to(-1).is_empty());
        assert_eq!(of_level(1).unwrap().es, all()[0].es);
        let last = all().len() as i32;
        assert!(of_level(last).is_some() && of_level(last + 1).is_none());
        assert_eq!((up_to(3).len(), up_to(last + 5).len()), (3, all().len()));
        assert!(all().iter().zip(1..).all(|(gift, level)| gift.level == level));
    }

    #[test]
    fn a_gift_that_is_not_whole_is_told_by_its_line() {
        let whole = "# about\n\n## uno\n= one\n~ a one\nSí.\n= Yes.\n? Un uno.\n= A one.\n@ 7 ana\n";
        let gift = parse(whole).unwrap().remove(0);
        assert_eq!((gift.literal.as_deref(), gift.when.en.as_str(), gift.author.as_deref()), (Some("a one"), "Yes.", Some("ana")));
        for (from, to, error) in [
            ("## uno\n", "", "line 3"),
            ("= one\n", "", "has no English"),
            ("Sí.\n= Yes.\n", "Sí.\n", "English of its text"),
            ("? Un uno.\n", "", "has no example"),
        ] {
            let said = parse(&whole.replace(from, to)).unwrap_err();
            assert!(said.contains(error), "{from:?}: {said}");
        }
        assert_eq!(parse(&whole.replace("~ a one\n", "").replace("@ 7 ana\n", "")).unwrap()[0].literal, None);
    }
}
