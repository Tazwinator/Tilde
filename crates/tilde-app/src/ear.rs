//! How Spanish sounds to somebody who is learning it, for finding a word they
//! heard and wrote down as best they could: "apetese", "aora", "kiero".

use tilde_core::srt::strip_accents;

/// What two spellings of one sound have in common. It takes together more
/// than a Spaniard would, who does tell "caza" from "casa" and "pero" from
/// "perro": the player may not, or may have heard it said in Seville.
pub fn key(heard: &str) -> String {
    let letters: Vec<char> = strip_accents(&heard.to_lowercase()).chars().filter(|c| c.is_alphabetic()).collect();
    let mut key = String::with_capacity(heard.len());
    let mut i = 0;
    while let Some(&c) = letters.get(i) {
        let next = letters.get(i + 1).copied();
        let soft = |c: Option<char>| matches!(c, Some('e' | 'i'));
        let (sound, long) = match c {
            // "ch" is a sound of its own, and "h" none
            'c' if next == Some('h') => ("C", 2),
            'h' => ("", 1),
            'c' if soft(next) => ("s", 1),
            'z' | 'x' => ("s", 1),
            'q' if next == Some('u') && soft(letters.get(i + 2).copied()) => ("k", 2),
            'c' | 'q' => ("k", 1),
            'g' if next == Some('u') && soft(letters.get(i + 2).copied()) => ("g", 2),
            'g' if soft(next) => ("j", 1),
            'v' => ("b", 1),
            'w' => ("u", 1),
            'l' if next == Some('l') => ("y", 2),
            // "hoy", "y"
            'y' if next.is_none() => ("i", 1),
            'm' if matches!(next, Some('b' | 'p' | 'v')) => ("n", 1),
            _ => {
                if !key.ends_with(c) {
                    key.push(c);
                }
                i += 1;
                continue;
            }
        };
        if !key.ends_with(sound) || sound.is_empty() {
            key.push_str(sound);
        }
        i += long;
    }
    key
}

/// How many letters off a word may be and still be worth proposing.
pub fn slips(key: &str) -> usize {
    match key.chars().count() {
        0..=3 => 0,
        4..=6 => 1,
        _ => 2,
    }
}

/// How many letters have to be changed, added or left out to get from one to
/// the other; none if it takes more than `most`.
pub fn distance(a: &str, b: &str, most: usize) -> Option<usize> {
    if a == b {
        return Some(0);
    }
    let (a, b): (Vec<char>, Vec<char>) = (a.chars().collect(), b.chars().collect());
    if a.len().abs_diff(b.len()) > most {
        return None;
    }
    let mut row: Vec<usize> = (0..=b.len()).collect();
    for (i, x) in a.iter().enumerate() {
        let mut corner = std::mem::replace(&mut row[0], i + 1);
        for (j, y) in b.iter().enumerate() {
            let change = corner + usize::from(x != y);
            corner = row[j + 1];
            row[j + 1] = change.min(corner + 1).min(row[j] + 1);
        }
        if row.iter().all(|so_far| *so_far > most) {
            return None;
        }
    }
    row.last().copied().filter(|distance| *distance <= most)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn what_sounds_alike_has_one_key() {
        for (heard, written) in [
            ("apetese", "apetece"),
            ("aora", "ahora"),
            ("kiero", "quiero"),
            ("bamos", "vamos"),
            ("llebar", "yevar"),
            ("jente", "gente"),
            ("sapato", "zapato"),
            ("inbierno", "invierno"),
            ("canpo", "campo"),
            ("oi", "hoy"),
            ("pero", "perro"),
            ("estranio", "extranio"),
        ] {
            assert_eq!(key(heard), key(written), "{heard}, {written}");
        }
        for (one, other) in [("año", "ano"), ("mucho", "muco"), ("casa", "cama"), ("reloj", "relo")] {
            assert_ne!(key(one), key(other));
        }
    }

    #[test]
    fn a_slip_or_two_is_near_and_more_is_not() {
        assert_eq!(distance("cocodilo", "cocodrilo", 2), Some(1));
        assert_eq!(distance("abc", "abc", 0), Some(0));
        assert_eq!(distance("casa", "cama", 0), None);
        assert_eq!(distance("casa", "cama", 1), Some(1));
        assert_eq!(distance("murcielago", "murselago", 2), Some(2));
        assert_eq!(distance("perro", "gato", 2), None);
        assert_eq!(distance("", "ab", 2), Some(2));
    }
}
