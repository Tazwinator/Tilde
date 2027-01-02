//! How a word is said in Spain, worked out from how it is written.
//!
//! Spanish is written as it is said, so this is right for every word that is
//! Spanish. Wiktionary has the same for most of them, and is wrong for some: it
//! gives "vídeo" as it is said in America, and has nothing for "tecnología". It
//! writes the c of "acción" as a voiced sound that no learner would look for
//! there. Only a borrowed word ("jazz") has to be looked up.

use std::collections::HashMap;
use std::sync::OnceLock;

/// `curation/ipa.tsv`: words that neither the rules nor Wiktionary get right.
fn curated() -> &'static HashMap<&'static str, &'static str> {
    static CURATED: OnceLock<HashMap<&'static str, &'static str>> = OnceLock::new();
    CURATED.get_or_init(|| {
        let rows = crate::curation::pairs(include_str!("../curation/ipa.tsv"), "ipa.tsv");
        rows.inspect(|(word, ipa)| {
            assert!(
                ipa.len() > 2 && ipa.starts_with('/') && ipa.ends_with('/'),
                "ipa.tsv: {word} needs a pronunciation between slashes"
            );
        })
        .collect()
    })
}

/// The words of `ipa.tsv`.
pub fn curated_words() -> Vec<&'static str> {
    curated().keys().copied().collect()
}

/// The pronunciation to show, from what Wiktionary says it is.
pub fn pronunciation(word: &str, wiktionary: Option<&str>) -> Option<String> {
    if let Some(ipa) = curated().get(word) {
        return Some(ipa.to_string());
    }
    let ruled = by_rule(word);
    let Some(theirs) = wiktionary else {
        return ruled.filter(|_| looks_spanish(word));
    };
    match ruled {
        // the same but for how it is noted: then all words are noted alike
        Some(ruled) if sounds(&ruled, word) == sounds(theirs, word) => {
            // "de" and "tan" lean on the next word
            let stressed = theirs.contains('ˈ');
            Some(if stressed {
                ruled
            } else {
                ruled.replace('ˈ', "")
            })
        }
        // another form of the word, or the stress of another country
        Some(ruled) if looks_spanish(word) && contradicts(theirs, &ruled, word) => Some(ruled),
        _ => Some(theirs.replace("w̝", "w").replace(['(', ')', '.'], "")),
    }
}

/// Whether a pronunciation that isn't the `ruled` one can't be this word's: an
/// accent is written to say how a word is said, and the "s" it ends in is heard.
fn contradicts(theirs: &str, ruled: &str, word: &str) -> bool {
    let last = |ipa: &str| ipa.trim_end_matches('/').chars().next_back();
    word.chars().any(|c| "áéíóú".contains(c))
        || "sd".contains(word.chars().next_back().unwrap_or(' ')) && last(theirs) != last(ruled)
}

/// Letters in an order that Spanish words have. Of a word that is written
/// like a foreign one, the rules can't say how it is said.
fn looks_spanish(word: &str) -> bool {
    let foreign = ["k", "w", "sh", "th", "ph", "ck", "oo", "ee", "gh", "y"];
    let doubled = ["bb", "dd", "ff", "gg", "mm", "pp", "ss", "tt", "zz"];
    let inner_y = word.strip_suffix('y').unwrap_or(word);
    let has = |s: &&str| match *s {
        // "yo" and "leyes", but not "nylon"
        "y" => inner_y
            .split('y')
            .skip(1)
            .any(|after| !after.starts_with(is_vowel)),
        s => word.contains(s),
    };
    !foreign.iter().chain(&doubled).any(has)
        && !(word.starts_with('s') && !word.chars().nth(1).is_some_and(|c| is_vowel(c) || c == 'u'))
        && word
            .chars()
            .next_back()
            .is_some_and(|c| is_vowel(c) || "nsrldzyxj".contains(c))
}

/// What has to be the same in two notations of one pronunciation.
fn sounds(ipa: &str, word: &str) -> String {
    let mut out = String::new();
    for c in ipa.chars() {
        match c {
            '.' | '(' | ')' | 'ˌ' | '̝' | '̯' | '/' => {}
            'ʎ' => out.push('ʝ'),
            'j' => out.push('i'),
            'w' => out.push('u'),
            'm' | 'ŋ' | 'ɱ' => out.push('n'),
            'ɡ' => out.push('k'),
            'b' => out.push('p'),
            'd' => out.push('t'),
            // "rápidamente" has two, and some say only where the last is
            'ˈ' if word.ends_with("mente") => {}
            c => out.push(c),
        }
    }
    match ipa.contains('ˈ') {
        true => out,
        false => format!("ˈ{out}"),
    }
}

fn is_vowel(c: char) -> bool {
    "aeiouáéíóúü".contains(c)
}

fn is_weak(c: char) -> bool {
    "iuüy".contains(c)
}

enum Sound {
    Consonant(&'static str),
    /// The vowels said as one, as they are written.
    Vowels(Vec<char>),
}

/// The pronunciation of a word by the rules of Castilian spelling. None for
/// what has no vowel.
pub fn by_rule(word: &str) -> Option<String> {
    // "claramente" is "clara" and "mente", and both are heard
    const ONE_WORD: [&str; 7] = [
        "demente",
        "clemente",
        "inclemente",
        "vehemente",
        "deprimente",
        "semente",
        "simiente",
    ];
    if let Some(start) = (word.strip_suffix("mente")).filter(|_| !ONE_WORD.contains(&word)) {
        let start = by_rule(start)?.replace('ˈ', "ˌ");
        return Some(format!("{}ˈmente/", start.trim_end_matches('/')));
    }
    let sounds = sounds_of(word);
    let nuclei: Vec<usize> = (0..sounds.len())
        .filter(|i| matches!(sounds[*i], Sound::Vowels(_)))
        .collect();
    let mut starts = vec![0];
    for pair in nuclei.windows(2) {
        starts.push(match pair[1] - pair[0] - 1 {
            0 | 1 => pair[0] + 1,
            _ => {
                let (Sound::Consonant(a), Sound::Consonant(b)) =
                    (&sounds[pair[1] - 2], &sounds[pair[1] - 1])
                else {
                    unreachable!("consonants are all there is between two vowels")
                };
                // "a-tlas" is "at-las" in Spain
                let together = ["p", "b", "k", "ɡ", "f"].contains(a) && ["l", "ɾ"].contains(b)
                    || ["t", "d"].contains(a) && *b == "ɾ";
                pair[1] - if together { 2 } else { 1 }
            }
        });
    }
    let accented = nuclei.iter().position(|i| match &sounds[*i] {
        Sound::Vowels(vowels) => vowels.iter().any(|c| "áéíóú".contains(*c)),
        Sound::Consonant(_) => false,
    });
    let second_last = word.ends_with(|c: char| "aeiouns".contains(c));
    let stressed = accented
        .unwrap_or(nuclei.len().checked_sub(1)? - usize::from(second_last && nuclei.len() > 1));
    let mut out = String::from("/");
    for (i, sound) in sounds.iter().enumerate() {
        if i == starts[stressed] {
            out.push('ˈ');
        }
        match sound {
            Sound::Consonant("n") => {
                let next = match sounds.get(i + 1) {
                    Some(Sound::Consonant(next)) => next,
                    _ => "",
                };
                out.push_str(if ["b", "p"].contains(&next) { "m" } else { "n" });
            }
            Sound::Consonant(c) => out.push_str(c),
            Sound::Vowels(vowels) => say_vowels(vowels, &mut out),
        }
    }
    out.push('/');
    Some(out)
}

/// "ie" is "je", "ai" is "ai".
fn say_vowels(vowels: &[char], out: &mut String) {
    let main = (vowels.iter())
        .position(|c| !is_weak(*c))
        .unwrap_or(vowels.len() - 1);
    for (i, c) in vowels.iter().enumerate() {
        out.push(match c {
            'i' | 'y' if i < main => 'j',
            'u' | 'ü' if i < main => 'w',
            'á' => 'a',
            'é' => 'e',
            'í' | 'y' => 'i',
            'ó' => 'o',
            'ú' | 'ü' => 'u',
            c => *c,
        });
    }
}

fn sounds_of(word: &str) -> Vec<Sound> {
    use Sound::{Consonant, Vowels};
    let letters: Vec<char> = word.chars().collect();
    let at = |i: usize| letters.get(i).copied().unwrap_or(' ');
    let front = |c: char| "eiéí".contains(c);
    let mut out: Vec<Sound> = Vec::new();
    let mut i = 0;
    // "hierba" and "hielo" begin with the sound of "yo"; the p of "psicólogo"
    // isn't said
    if at(0) == 'h' && at(1) == 'i' && "aeoáéó".contains(at(2)) {
        out.push(Consonant("ʝ"));
        i = 2;
    } else if at(0) == 'p' && at(1) == 's' {
        i = 1;
    }
    while i < letters.len() {
        let (c, next) = (at(i), at(i + 1));
        let mut used = 1;
        let sound = match c {
            'c' if next == 'h' => {
                used = 2;
                "t͡ʃ"
            }
            'l' if next == 'l' => {
                used = 2;
                "ʝ"
            }
            'r' if next == 'r' => {
                used = 2;
                "r"
            }
            'q' if next == 'u' => {
                used = 2;
                "k"
            }
            'g' if next == 'u' && front(at(i + 2)) => {
                used = 2;
                "ɡ"
            }
            // "lingüística", and "vergüenza": one syllable
            'g' if next == 'ü' && front(at(i + 2)) => {
                used = 2;
                "ɡw"
            }
            'g' if front(next) => "x",
            'c' if front(next) => "θ",
            'h' => {
                i += 1;
                continue;
            }
            'y' if i + 1 < letters.len() => "ʝ",
            c if is_vowel(c) || c == 'y' => {
                match out.last_mut() {
                    Some(Vowels(before))
                        if i > 0 && is_vowel(at(i - 1)) && one_syllable(before, c) =>
                    {
                        before.push(c);
                    }
                    _ => out.push(Vowels(vec![c])),
                }
                i += 1;
                continue;
            }
            'r' if i == 0 || "nls".contains(at(i - 1)) => "r",
            'r' => "ɾ",
            'x' if i == 0 => "s",
            'x' => {
                out.push(Consonant("k"));
                "s"
            }
            'b' | 'v' => "b",
            'c' | 'k' | 'q' => "k",
            'd' => "d",
            'f' => "f",
            'g' => "ɡ",
            'j' => "x",
            'l' => "l",
            'm' => "m",
            'n' => "n",
            'ñ' => "ɲ",
            'p' => "p",
            's' => "s",
            't' => "t",
            'w' => "w",
            'z' => "θ",
            _ => "",
        };
        out.push(Consonant(sound));
        i += used;
    }
    out
}

/// Whether a vowel is said in one syllable with those before it: "ie" and
/// "ai" are, "ea" and "aí" aren't.
fn one_syllable(before: &[char], c: char) -> bool {
    match before {
        [a] if is_weak(*a) => *a != c && !"íú".contains(c),
        [a] => is_weak(c) && !"íú".contains(*a),
        [a, b] => is_weak(*a) && !is_weak(*b) && is_weak(c) && !"íú".contains(*b),
        _ => false,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_word_is_said_as_it_is_written() {
        for (word, said) in [
            ("casa", "/ˈkasa/"),
            ("zapato", "/θaˈpato/"),
            ("guerra", "/ˈɡera/"),
            ("vergüenza", "/beɾˈɡwenθa/"),
            ("lingüística", "/linˈɡwistika/"),
            ("deprimente", "/depɾiˈmente/"),
            ("gente", "/ˈxente/"),
            ("hierba", "/ˈʝeɾba/"),
            ("huevo", "/ˈwebo/"),
            ("ciudad", "/θjuˈdad/"),
            ("país", "/paˈis/"),
            ("baile", "/ˈbaile/"),
            ("acción", "/akˈθjon/"),
            ("éxito", "/ˈeksito/"),
            ("alrededor", "/alredeˈdoɾ/"),
            ("atleta", "/atˈleta/"),
            ("hablar", "/aˈblaɾ/"),
            ("enviar", "/emˈbjaɾ/"),
            ("psicólogo", "/siˈkoloɡo/"),
            ("rápidamente", "/ˌrapidaˈmente/"),
            ("y", "/ˈi/"),
            ("rey", "/ˈrei/"),
            ("buey", "/ˈbwei/"),
            ("leía", "/leˈia/"),
            ("búho", "/ˈbuo/"),
        ] {
            assert_eq!(by_rule(word).as_deref(), Some(said), "{word}");
        }
    }

    #[test]
    fn what_wiktionary_says_is_kept_where_the_rules_dont_know() {
        // noted alike, whatever Wiktionary does
        let said = |word: &str, theirs: &str| pronunciation(word, Some(theirs)).unwrap();
        assert_eq!(said("opción", "/obˈθjon/"), "/opˈθjon/");
        assert_eq!(said("hueso", "/ˈw̝eso/"), "/ˈweso/");
        // "de" has no stress of its own
        assert_eq!(said("de", "/de/"), "/de/");
        // a borrowed word
        assert_eq!(said("jazz", "/ˈʝas/"), "/ˈʝas/");
        assert_eq!(said("show", "/ˈʃow/"), "/ˈʃow/");
        // America's, and another form of the word
        assert_eq!(said("vídeo", "/biˈdeo/"), "/ˈbideo/");
        assert_eq!(said("vacaciones", "/bakaˈθjon/"), "/bakaˈθjones/");
        // nothing at all
        assert_eq!(
            pronunciation("navidad", None).as_deref(),
            Some("/nabiˈdad/")
        );
        assert_eq!(pronunciation("gaming", None), None);
    }
}
