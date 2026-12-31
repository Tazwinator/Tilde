//! Spanish away from the screen: small missions, and party pieces to learn
//! by heart. Nothing in here has a date, a streak or a mark.
//!
//! What they say is in two text files in `life/`, built into the app. An
//! entry starts with its name in brackets, and the first character of a line
//! says what it is. Every Spanish text has its English on the line below it,
//! after `=`.
//!
//! ```text
//! [que-rico] mesa 0             a mission: its name, its place, and how many
//!                               words to have met before it
//! La comida está muy buena.     when to say it
//! = The food is very good.
//! > ¡Qué rico!                  what to say
//! = This is delicious!
//! < ¿Quieres más?               what they may answer
//! = Do you want some more?
//! + Sí, gracias.                and what one can say then
//! = Yes, thank you.
//!
//! [la-mosca] yours              a party piece; "yours" if it is about whoever
//!                               says it, and so to be changed first
//! La mosca en la sopa           its title
//! = The fly in the soup
//! ? Un chiste.                  what it is
//! = A joke.
//! > Hay una mosca.              a line to say
//! = There's a fly.
//! ~ Pon cara de enfado.         what to do while saying it
//! = Look angry.
//! ```

pub mod missions;
pub mod pieces;

use tilde_core::types::Bilingual;

/// An entry of one of the files, before anybody has asked what it means.
struct Entry<'a> {
    id: &'a str,
    /// What follows the name.
    args: Vec<&'a str>,
    /// The marks before the texts; a space for a text without one.
    lines: Vec<(char, Bilingual)>,
}

fn entries(file: &str) -> Result<Vec<Entry<'_>>, String> {
    let mut lines = file.lines().enumerate().map(|(i, l)| (i + 1, l.trim())).filter(|(_, l)| !l.is_empty() && !l.starts_with('#'));
    let mut entries: Vec<Entry> = Vec::new();
    while let Some((n, line)) = lines.next() {
        let at = |e: &str| format!("line {n}: {e}: {line}");
        if let Some((id, args)) = line.strip_prefix('[').and_then(|l| l.split_once(']')) {
            if entries.iter().any(|e| e.id == id) {
                return Err(at("there is one already"));
            }
            entries.push(Entry { id, args: args.split_whitespace().collect(), lines: Vec::new() });
            continue;
        }
        let entry = entries.last_mut().ok_or_else(|| at("before the first entry"))?;
        let (mark, es) = match line.split_once(' ') {
            Some((mark, es)) if matches!(mark, ">" | "<" | "+" | "?" | "~") => (mark.chars().next().unwrap_or(' '), es),
            _ => (' ', line),
        };
        let en = lines.next().and_then(|(_, next)| next.strip_prefix("= ")).ok_or_else(|| at("no English under it"))?;
        entry.lines.push((mark, Bilingual { es: es.trim().into(), en: en.trim().into() }));
    }
    Ok(entries)
}

/// The entries of a file as `read` makes them out. It is part of the app, so
/// a mistake in it is one in the app.
fn load<T>(name: &str, file: &'static str, read: impl Fn(Entry<'static>) -> Result<T, String>) -> Vec<T> {
    let all = entries(file).and_then(|entries| {
        let one = |e: Entry<'static>| {
            let id = e.id;
            read(e).map_err(|why| format!("[{id}] {why}"))
        };
        entries.into_iter().map(one).collect()
    });
    all.unwrap_or_else(|e| panic!("life/{name}: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    const SAMPLE: &str = "\
# a comment
[uno] mesa 0
Cuándo.
= When.
> ¡Qué rico!
= Tasty!

[dos]
¿Qué?
= What?
";

    #[test]
    fn a_file_is_read_entry_by_entry() {
        let read = entries(SAMPLE).unwrap();
        assert_eq!(read.iter().map(|e| (e.id, e.args.len(), e.lines.len())).collect::<Vec<_>>(), [("uno", 2, 2), ("dos", 0, 1)]);
        let (mark, text) = &read[0].lines[1];
        assert_eq!((*mark, text.es.as_str(), text.en.as_str()), ('>', "¡Qué rico!", "Tasty!"));
        assert_eq!(read[1].lines[0].0, ' ');
    }

    #[test]
    fn a_file_with_a_mistake_says_where() {
        let broken = |from: &str, to: &str| entries(&SAMPLE.replacen(from, to, 1)).err().unwrap_or_default();
        assert_eq!(broken("= Tasty!\n", ""), "line 5: no English under it: > ¡Qué rico!");
        assert!(broken("[dos]", "[uno]").contains("line 8: there is one already"));
        assert!(broken("[uno] mesa 0\n", "").contains("before the first entry"));
    }
}
