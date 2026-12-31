//! Set phrases ("echar de menos", "de repente"): which of the dictionary's
//! are really used, an example of each, and the words each is shown with.

use crate::lexicon::{Lemma, Phrase};
use crate::sentences::{english_tokens, gloss_senses, tokens, Linker, Pair, SHOWN};
use std::collections::{HashMap, HashSet};

/// A phrase is kept when this many sentences have it...
const MIN_USES: usize = 3;
/// ...and in this share of them the English says what its gloss says. "La
/// vida" is all over the sentences, but hardly ever "the game (prostitution)".
///
/// Neither goes for a rude one. They are few, and what is said with them is
/// translated freely: one good example is enough.
const MIN_SHOWN: f32 = 0.15;

pub struct Kept {
    pub text: String,
    pub gloss: String,
    pub example: (String, String),
    pub uses: usize,
    /// Ids of the words whose card lists it.
    pub word_ids: Vec<i64>,
    /// Only for the 18+ sessions.
    pub adult: bool,
}

/// Parts of speech that say nothing about a phrase: "de repente" is no phrase
/// about "de".
const FUNCTION: [&str; 7] = [
    "det",
    "article",
    "prep",
    "conj",
    "contraction",
    "pron",
    "particle",
];

/// Orders examples by length: the shortest that is a real sentence, or else
/// the longest of those that say hardly more than the phrase ("¡Al fin!").
fn length(pair: &Pair) -> usize {
    const ENOUGH: usize = 22;
    match pair.es.chars().count() {
        n if n >= ENOUGH => n,
        n => 1000 - n,
    }
}

/// The phrases of `all` worth showing, commonest first. `ids[i]` is the id of
/// `words[i]`. The pairs `left_out` of the database (see
/// `sentences::take_unfit`) say how a phrase is used like any other, but none
/// of them is an example.
pub fn pick(
    all: &[Phrase],
    pairs: &[Pair],
    left_out: &[Pair],
    words: &[Lemma],
    ids: &[i64],
    linker: &Linker,
    blocked: &HashSet<&str>,
) -> Vec<Kept> {
    // every way to write a phrase, as its words: a verb phrase in each form
    // of its verb
    let verbs: HashMap<&str, &Lemma> = words
        .iter()
        .filter(|w| w.pos == "verb")
        .map(|w| (w.lemma.as_str(), w))
        .collect();
    let mut written: HashMap<Vec<String>, Vec<usize>> = HashMap::new();
    for (i, phrase) in all.iter().enumerate() {
        if blocked.contains(phrase.text.as_str()) {
            continue;
        }
        let parts = tokens(&phrase.text);
        let Some((first, rest)) = parts.split_first() else {
            continue;
        };
        let mut firsts = vec![first.clone()];
        if phrase.pos == "verb" {
            // "darse cuenta" is "me doy cuenta" in a sentence
            let verb = first.strip_suffix("se").filter(|v| v.ends_with('r'));
            if let Some(verb) = verbs.get(verb.unwrap_or(first)) {
                firsts.extend(verb.forms.iter().map(|(form, _)| form.to_lowercase()));
                firsts.sort();
                firsts.dedup();
            }
        }
        for first in firsts {
            let mut key = vec![first];
            key.extend(rest.iter().cloned());
            written.entry(key).or_default().push(i);
        }
    }
    let longest = written.keys().map(Vec::len).max().unwrap_or(0);

    struct Found<'a> {
        uses: usize,
        shown: usize,
        /// The best sentence whose English says it, and whether it has the
        /// phrase only as a part of another: one that hasn't is better, and
        /// then see `length`.
        example: Option<(bool, &'a Pair)>,
    }
    let senses: Vec<_> = all.iter().map(|p| gloss_senses(&p.gloss)).collect();
    let mut found: HashMap<usize, Found> = HashMap::new();
    let fit = pairs.iter().map(|pair| (pair, true));
    for (pair, fit) in fit.chain(left_out.iter().map(|pair| (pair, false))) {
        let toks = tokens(&pair.es);
        let mut spans: Vec<(usize, usize, &Vec<usize>)> = Vec::new();
        for start in 0..toks.len() {
            for end in start + 2..=toks.len().min(start + longest) {
                if let Some(phrases) = written.get(&toks[start..end]) {
                    spans.push((start, end, phrases));
                }
            }
        }
        // whether a phrase here is only a part of a longer one: "vete de una
        // vez" has "una vez" in it, but doesn't show what that means
        let mut here: HashMap<usize, bool> = HashMap::new();
        for (start, end, phrases) in &spans {
            let part = spans
                .iter()
                .any(|(s, e, _)| s <= start && end <= e && e - s > end - start);
            for i in phrases.iter() {
                *here.entry(*i).or_insert(true) &= part;
            }
        }
        if here.is_empty() {
            continue;
        }
        let en = english_tokens(&pair.en);
        for (i, part) in here {
            let f = found.entry(i).or_insert(Found {
                uses: 0,
                shown: 0,
                example: None,
            });
            f.uses += 1;
            if !linker.shows(&senses[i], &en) {
                continue;
            }
            f.shown += 1;
            let adult = all[i].adult;
            if fit
                && (adult || !pair.adult)
                && SHOWN.contains(&pair.es.chars().count())
                && (adult || !linker.unsuitable(&toks))
                && linker.voseo(&toks).is_none()
                && f.example.is_none_or(|(held_part, held)| {
                    (part, length(pair)) < (held_part, length(held))
                })
            {
                f.example = Some((part, pair));
            }
        }
    }

    let by_id: HashMap<i64, &Lemma> = ids.iter().copied().zip(words).collect();
    let mut kept: Vec<Kept> = found
        .into_iter()
        .filter(|(i, f)| {
            all[*i].adult || f.uses >= MIN_USES && f.shown as f32 >= MIN_SHOWN * f.uses as f32
        })
        .filter_map(|(i, f)| {
            let phrase = &all[i];
            let (_, example) = f.example?;
            let mut word_ids: Vec<i64> = tokens(&phrase.text)
                .iter()
                .enumerate()
                .flat_map(|(n, t)| {
                    let verb = t.strip_suffix("se").filter(|v| v.ends_with('r'));
                    linker.link(verb.filter(|_| n == 0).unwrap_or(t), &[])
                })
                .filter(|id| {
                    by_id.get(id).is_some_and(|w| {
                        !FUNCTION.contains(&w.pos.as_str())
                            && w.region.is_none()
                            && (w.register.is_none() || phrase.adult)
                    })
                })
                .collect();
            word_ids.sort_unstable();
            word_ids.dedup();
            (!word_ids.is_empty()).then(|| Kept {
                text: phrase.text.clone(),
                gloss: phrase.gloss.clone(),
                example: (example.es.clone(), example.en.clone()),
                uses: f.uses,
                word_ids,
                adult: phrase.adult,
            })
        })
        .collect();
    kept.sort_by(|a, b| b.uses.cmp(&a.uses).then_with(|| a.text.cmp(&b.text)));
    kept
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::sentences::{English, LinkWord};

    fn lemma(word: &str, pos: &str, gloss: &str, forms: &[&str]) -> Lemma {
        let mut all = vec![(word.to_string(), String::new())];
        all.extend(forms.iter().map(|f| (f.to_string(), "form".to_string())));
        Lemma {
            lemma: word.to_string(),
            pos: pos.to_string(),
            gloss: gloss.to_string(),
            gloss_es: None,
            gender: None,
            article: None,
            ipa: None,
            synonyms: Vec::new(),
            region: None,
            register: None,
            forms: all,
            conjugations: Vec::new(),
            voseo: Vec::new(),
        }
    }

    fn picked(
        phrases: &[(&str, &str, &str)],
        sentences: &[(&str, &str)],
        left_out: &[(&str, &str)],
        blocked: &[&str],
    ) -> Vec<Kept> {
        let mut rude = lemma("cojones", "noun", "balls", &[]);
        rude.register = Some("vulgar");
        let words = [
            rude,
            lemma("echar", "verb", "to throw", &["echo", "echa"]),
            lemma("menos", "adv", "less", &[]),
            lemma("vez", "noun", "time, occasion", &["veces"]),
            lemma("de", "prep", "of", &[]),
            lemma("una", "article", "a", &[]),
        ];
        let ids = [6, 1, 2, 3, 4, 5];
        let linker = Linker::new(
            words.iter().zip(ids).map(|(w, id)| LinkWord {
                id,
                lemma: &w.lemma,
                gloss: &w.gloss,
                forms: &w.forms,
                voseo: &w.voseo,
                verb: w.pos == "verb",
                untaught: w.register.is_some(),
                rude: w.register.is_some(),
            }),
            English::parse("miss\tmissed").unwrap(),
        );
        let all: Vec<Phrase> = phrases
            .iter()
            .map(|(text, pos, gloss)| Phrase {
                text: text.to_string(),
                pos: pos.to_string(),
                gloss: gloss.to_string(),
                adult: text.contains("cojones"),
            })
            .collect();
        let pairs = |sentences: &[(&str, &str)]| -> Vec<Pair> {
            let pair = |(es, en): &(&str, &str)| Pair {
                es: es.to_string(),
                en: en.to_string(),
                adult: es.contains("cojones") || en.contains("naked"),
                ..Pair::default()
            };
            sentences.iter().map(pair).collect()
        };
        pick(
            &all,
            &pairs(sentences),
            &pairs(left_out),
            &words,
            &ids,
            &linker,
            &blocked.iter().copied().collect(),
        )
    }

    const MISS: [(&str, &str); 3] = [
        ("Echo de menos a mi hermana mayor.", "I miss my big sister."),
        ("Te echa de menos cada día.", "She misses you every day."),
        (
            "Echar de menos es normal en un viaje.",
            "Missing home is normal on a trip.",
        ),
    ];

    #[test]
    fn a_verb_phrase_is_found_in_any_form_of_its_verb() {
        let phrase = [("echar de menos", "verb", "to miss (someone)")];
        let kept = picked(&phrase, &MISS, &[], &[]);
        assert_eq!(kept.len(), 1);
        assert_eq!((kept[0].text.as_str(), kept[0].uses), ("echar de menos", 3));
        // the shortest whose English says it
        assert_eq!(kept[0].example.0, "Te echa de menos cada día.");
        // on the cards of the words it is about, not on that of "de"
        assert_eq!(kept[0].word_ids, [1, 2]);

        // too few sentences, a gloss none of them says, or a listed one
        assert!(picked(&phrase, &MISS[..2], &[], &[]).is_empty());
        assert!(picked(&[("echar de menos", "verb", "to juggle")], &MISS, &[], &[]).is_empty());
        assert!(picked(&phrase, &MISS, &[], &["echar de menos"]).is_empty());
    }

    #[test]
    fn a_sentence_left_out_counts_but_is_no_example() {
        let phrase = [("echar de menos", "verb", "to miss (someone)")];
        // the second is the one that would be shown
        let kept = picked(&phrase, &[MISS[0], MISS[2]], &[MISS[1]], &[]);
        assert_eq!((kept[0].example.0.as_str(), kept[0].uses), (MISS[0].0, 3));
        // nothing left to show it with
        assert!(picked(&phrase, &[], &MISS, &[]).is_empty());
    }

    #[test]
    fn a_plain_phrase_has_no_example_from_the_adult_sessions() {
        let phrase = [("echar de menos", "verb", "to miss (someone)")];
        let naked = ("Echo de menos a mi ex.", "I miss my ex naked.");
        let kept = picked(&phrase, &[naked, MISS[0], MISS[2]], &[], &[]);
        assert_eq!((kept[0].example.0.as_str(), kept[0].uses), (MISS[0].0, 3));
        assert!(!kept[0].adult);
        assert!(picked(&phrase, &[naked; 3], &[], &[]).is_empty());
    }

    #[test]
    fn one_good_example_is_enough_for_a_rude_phrase() {
        let phrase = [("de cojones", "adv", "fucking great")];
        let great = ("Es un tío de cojones.", "He's a fucking great guy.");
        let kept = picked(&phrase, &[great], &[], &[]);
        assert_eq!(kept.len(), 1);
        assert!(kept[0].adult);
        // on the card of the rude word too
        assert_eq!(kept[0].word_ids, [6]);
        // whose English has to say it all the same
        let not_said = [("Es un tío de cojones.", "He's all right.")];
        assert!(picked(&phrase, &not_said, &[], &[]).is_empty());
    }

    #[test]
    fn an_example_has_the_phrase_by_itself_when_there_is_one() {
        let phrases = [("una vez", "adv", "once"), ("de una vez", "adv", "at once")];
        let sentences = [
            ("¡Vete de una vez de aquí!", "Get out of here at once!"),
            ("¡Hazlo de una vez, hombre!", "Do it at once, man!"),
            (
                "Lo hice de una vez y ya está.",
                "I did it at once and that's it.",
            ),
            (
                "Solo lo he visto una vez en toda la vida.",
                "I have only seen it once in my life.",
            ),
        ];
        let kept = picked(&phrases, &sentences, &[], &[]);
        let example = |text: &str| {
            kept.iter()
                .find(|k| k.text == text)
                .map(|k| k.example.0.as_str())
                .unwrap()
        };
        assert_eq!(example("de una vez"), "¡Vete de una vez de aquí!");
        assert_eq!(
            example("una vez"),
            "Solo lo he visto una vez en toda la vida."
        );
        // which counts the longer one's too: commonest first
        assert_eq!(kept[0].text, "una vez");
    }
}
