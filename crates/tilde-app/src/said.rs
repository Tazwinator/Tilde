//! What was understood of a sentence said aloud, word by word: the sentence
//! on the screen against what the speech recogniser wrote down.
//!
//! The recogniser mishears, and more so with a learner. Everything here is
//! decided so that a word it got wrong isn't held against the player:
//!
//! - It listens more than once, and a word counts as understood if it was
//!   heard any of those times.
//! - Words are compared by how they sound, not by how they are spelt, and
//!   accents don't count.
//! - What was heard instead is only said when it was the same every time.
//!   Otherwise nobody knows what was said there.

use crate::ear;
use tilde_core::srt::nfc;
use tilde_core::types::SaidWord;

/// The words of `text` as they stand in it, each with whether it was
/// understood. `listens`: what the recogniser wrote down each time.
pub fn understood(text: &str, listens: &[String]) -> Vec<SaidWord> {
    let shown: Vec<&str> = text.split_whitespace().collect();
    let expected: Vec<(usize, Token)> =
        shown.iter().enumerate().flat_map(|(i, piece)| tokens(piece).into_iter().map(move |token| (i, token))).collect();
    let heard: Vec<Vec<Place>> = listens.iter().map(|listen| places(&expected, &tokens(listen))).collect();
    let word = |i: usize, piece: &str| {
        let own: Vec<usize> = (0..expected.len()).filter(|t| expected[*t].0 == i).collect();
        // a number can be written, and said, in more than one way
        let number = piece.chars().any(|c| c.is_ascii_digit());
        let understood = number || own.iter().all(|t| heard.iter().any(|places| places[*t] == Place::Understood));
        let instead = own
            .iter()
            .find(|t| !heard.iter().any(|places| places[**t] == Place::Understood))
            .filter(|_| !understood)
            .and_then(|t| same_every_time(heard.iter().map(|places| &places[*t])));
        SaidWord { text: piece.to_string(), understood, instead }
    };
    shown.iter().enumerate().map(|(i, piece)| word(i, piece)).collect()
}

/// A word of a text: how it is written, in lowercase, and how it sounds.
struct Token {
    written: String,
    sound: Sound,
}

#[derive(PartialEq)]
struct Sound {
    key: String,
    rolled: bool,
}

#[derive(Debug, Clone, PartialEq)]
enum Place {
    Understood,
    /// The words heard where this one was expected.
    Other(String),
    Nothing,
}

fn same_every_time<'a>(mut places: impl Iterator<Item = &'a Place>) -> Option<String> {
    let first = places.next()?;
    let Place::Other(words) = first else { return None };
    places.all(|other| other == first).then(|| words.clone())
}

fn tokens(text: &str) -> Vec<Token> {
    nfc(text)
        .to_lowercase()
        .split(|c: char| !c.is_alphanumeric())
        .filter(|word| !word.is_empty())
        .flat_map(|word| match word.parse::<u32>() {
            Ok(n) if n < 10_000 => number(n).split(' ').map(String::from).collect(),
            _ => vec![word.to_string()],
        })
        .map(|written| Token { sound: sound(&written), written })
        .collect()
}

/// How a word sounds, near enough. Unlike for a word that the player looks
/// up by ear, "pero" is not "perro".
fn sound(word: &str) -> Sound {
    Sound { key: ear::key(word), rolled: word.contains("rr") }
}

/// Lines up what was expected with what was heard, so that as many words as
/// possible are the same, and says what became of each expected one.
fn places(expected: &[(usize, Token)], heard: &[Token]) -> Vec<Place> {
    let same = |e: usize, h: usize| expected[e].1.sound == heard[h].sound;
    // one word heard as two ("a ver" for "haber"), and two as one
    let both = |a: &Token, b: &Token| sound(&format!("{}{}", a.written, b.written));
    let split = |e: usize, h: usize| h + 1 < heard.len() && expected[e].1.sound == both(&heard[h], &heard[h + 1]);
    let joined = |e: usize, h: usize| e + 1 < expected.len() && both(&expected[e].1, &expected[e + 1].1) == heard[h].sound;

    // best[e][h]: how many expected words can be found from here on
    let mut best = vec![vec![0usize; heard.len() + 2]; expected.len() + 2];
    for e in (0..expected.len()).rev() {
        for h in (0..heard.len()).rev() {
            let mut most = best[e + 1][h].max(best[e][h + 1]);
            if same(e, h) {
                most = most.max(1 + best[e + 1][h + 1]);
            }
            if split(e, h) {
                most = most.max(1 + best[e + 1][h + 2]);
            }
            if joined(e, h) {
                most = most.max(2 + best[e + 2][h + 1]);
            }
            best[e][h] = most;
        }
    }

    let mut out = Vec::with_capacity(expected.len());
    // where the stretch that wasn't understood began
    let (mut e, mut h, mut gap_h) = (0, 0, 0);
    while e < expected.len() || h < heard.len() {
        let inside = e < expected.len() && h < heard.len();
        let found = if inside && same(e, h) && best[e][h] == 1 + best[e + 1][h + 1] {
            Some((1, 1))
        } else if inside && split(e, h) && best[e][h] == 1 + best[e + 1][h + 2] {
            Some((1, 2))
        } else if inside && joined(e, h) && best[e][h] == 2 + best[e + 2][h + 1] {
            Some((2, 1))
        } else {
            None
        };
        if let Some((words, sounds)) = found {
            fill(&mut out, e, &heard[gap_h..h]);
            out.extend(std::iter::repeat_n(Place::Understood, words));
            e += words;
            h += sounds;
            gap_h = h;
        } else if e < expected.len() && (h == heard.len() || best[e + 1][h] == best[e][h]) {
            e += 1;
        } else {
            h += 1;
        }
    }
    fill(&mut out, expected.len(), &heard[gap_h..]);
    out
}

/// The words up to `end` weren't understood; `heard` is what came in their
/// place. As many of one as of the other: each has its own. Otherwise they
/// all have all of it.
fn fill(out: &mut Vec<Place>, end: usize, heard: &[Token]) {
    let missing = end - out.len();
    let words: Vec<&str> = heard.iter().map(|token| token.written.as_str()).collect();
    for i in 0..missing {
        out.push(match () {
            _ if words.is_empty() => Place::Nothing,
            _ if words.len() == missing => Place::Other(words[i].to_string()),
            _ => Place::Other(words.join(" ")),
        });
    }
}

/// A number under ten thousand, in words. The recogniser writes some in digits.
fn number(n: u32) -> String {
    const SMALL: [&str; 30] = [
        "cero", "uno", "dos", "tres", "cuatro", "cinco", "seis", "siete", "ocho", "nueve", "diez", "once", "doce", "trece", "catorce",
        "quince", "dieciséis", "diecisiete", "dieciocho", "diecinueve", "veinte", "veintiuno", "veintidós", "veintitrés", "veinticuatro",
        "veinticinco", "veintiséis", "veintisiete", "veintiocho", "veintinueve",
    ];
    const TENS: [&str; 7] = ["treinta", "cuarenta", "cincuenta", "sesenta", "setenta", "ochenta", "noventa"];
    const HUNDREDS: [&str; 9] = [
        "ciento", "doscientos", "trescientos", "cuatrocientos", "quinientos", "seiscientos", "setecientos", "ochocientos", "novecientos",
    ];
    let and = |start: String, rest: u32, between: &str| if rest == 0 { start } else { format!("{start}{between}{}", number(rest)) };
    match n {
        0..30 => SMALL[n as usize].to_string(),
        30..100 => and(TENS[(n / 10 - 3) as usize].to_string(), n % 10, " y "),
        100 => "cien".to_string(),
        101..1000 => and(HUNDREDS[(n / 100 - 1) as usize].to_string(), n % 100, " "),
        1000..2000 => and("mil".to_string(), n % 1000, " "),
        _ => and(format!("{} mil", number(n / 1000)), n % 1000, " "),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// The words that weren't understood, with what was heard instead.
    fn missed(text: &str, listens: &[&str]) -> Vec<(String, Option<String>)> {
        let listens: Vec<String> = listens.iter().map(|s| s.to_string()).collect();
        let words = understood(text, &listens);
        assert_eq!(words.iter().map(|w| w.text.as_str()).collect::<Vec<_>>().join(" "), text);
        words.into_iter().filter(|w| !w.understood).map(|w| (w.text, w.instead)).collect()
    }

    fn all(text: &str, heard: &str) {
        assert_eq!(missed(text, &[heard]), [], "{heard}");
    }

    #[test]
    fn a_sentence_heard_as_it_is_written_is_understood() {
        all("¿Dónde está la estación de tren?", "Donde está la estación de tren");
        all("Hola, ¿cómo estás?", "hola como estas");
        // said twice, or with a false start
        all("Son las ocho y todavía tengo sueño.", "Son las ocho y todavía tengo sueño, sueño");
        all("Creo que esta noche va a llover.", "Creo que extra esta esta noche va a llover");
        // a dash of its own is nothing to say
        all("Sí — claro", "si claro");
    }

    #[test]
    fn what_sounds_alike_is_the_same_word() {
        all("Voy a ver si hay vacas en el valle.", "Boy haber si ay bacas en el baye");
        all("Cocer, zapato, quiero, gente, vergüenza", "coser sapato kiero jente berguensa");
        // but these are not
        assert_eq!(missed("año", &["ano"]), [("año".into(), Some("ano".into()))]);
        assert_eq!(missed("pero", &["perro"]), [("pero".into(), Some("perro".into()))]);
        assert_eq!(missed("este", &["esta"]), [("este".into(), Some("esta".into()))]);
    }

    #[test]
    fn a_word_that_was_not_understood_says_what_was_heard() {
        assert_eq!(missed("¿Cuánto cuesta este coche rojo?", &["Cuánto cuesta esta coche rojo"]), [("este".into(), Some("esta".into()))]);
        assert_eq!(missed("¿Puedes hablar más despacio?", &["Puedes hablar despacio"]), [("más".into(), None)]);
        // one for each, and all of it for both when they don't pair up
        assert_eq!(
            missed("Ayer comí con mi familia.", &["Ya come con mi familia"]),
            [("Ayer".into(), Some("ya".into())), ("comí".into(), Some("come".into()))]
        );
        assert_eq!(
            missed("Ayer comí con mi familia.", &["Yacome con mi familia"]),
            [("Ayer".into(), Some("yacome".into())), ("comí".into(), Some("yacome".into()))]
        );
        // the last ones too
        assert_eq!(missed("un vaso de agua, por favor", &["un vaso de agua poba"]).len(), 2);
    }

    #[test]
    fn one_good_listen_is_enough_and_two_different_ones_say_nothing() {
        assert_eq!(missed("Quiero viajar a España", &["quiero viaja a España", "quiero viajar a espada"]), []);
        // the same both times: worth telling
        assert_eq!(missed("la cocina", &["la cotina", "La cotina."]), [("cocina".into(), Some("cotina".into()))]);
        // not the same: nobody knows
        assert_eq!(missed("la cocina", &["la cotina", "la cochina"]), [("cocina".into(), None)]);
        assert_eq!(missed("la cocina", &["la cotina", "la"]), [("cocina".into(), None)]);
    }

    #[test]
    fn nothing_heard_is_nothing_understood() {
        assert_eq!(missed("Buenos días", &["", ""]), [("Buenos".into(), None), ("días".into(), None)]);
        assert_eq!(missed("Buenos días", &[]).len(), 2);
        assert!(understood("", &["hola".into()]).is_empty());
    }

    #[test]
    fn numbers_are_never_held_against_anybody() {
        all("Tengo 31 años", "tengo treinta y un años");
        all("Tengo 31 años", "tengo años");
        all("Tengo veinte años", "tengo 20 años");
        all("En mil novecientos noventa", "en 1990");
        assert_eq!(number(9999), "nueve mil novecientos noventa y nueve");
        assert_eq!((number(100), number(101), number(2000)), ("cien".into(), "ciento uno".into(), "dos mil".into()));
    }
}
