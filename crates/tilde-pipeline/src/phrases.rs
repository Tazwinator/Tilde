//! Set phrases ("echar de menos", "de repente"): which of the dictionary's
//! are really used, an example of each, and the words each is shown with.

use crate::curation;
use crate::lexicon::{Lemma, Phrase};
use crate::sentences::{english_tokens, gloss_senses, tokens, Linker, Pair, SHOWN};
use std::collections::{HashMap, HashSet};

/// A phrase is kept when this many sentences have it...
const MIN_USES: usize = 3;
/// ...and in this share of them the English says what its gloss says. "La
/// vida" is all over the sentences, but hardly ever "the game (prostitution)".
///
/// Neither goes for one whose meaning was written by hand, which is right, nor
/// for a rude one. They are few, and what is said with them is translated
/// freely: one good example is enough.
const MIN_SHOWN: f32 = 0.15;

pub struct Kept {
    pub text: String,
    pub gloss: String,
    pub example: Pair,
    pub uses: usize,
    /// Ids of the words whose card lists it.
    pub word_ids: Vec<i64>,
    /// Only for the 18+ sessions.
    pub adult: bool,
}

/// Whether the English has a meaning written by hand word for word. Those of
/// "so that" and "without" are all small words, which `Linker::shows` takes
/// for no sign of anything.
fn says(phrase: &Phrase, en: &[String]) -> bool {
    phrase.by_hand
        && phrase.gloss.split(',').any(|meaning| {
            let meaning = english_tokens(meaning);
            !meaning.is_empty() && en.windows(meaning.len()).any(|words| words == meaning)
        })
}

/// Gives the phrases of `curated` (curation/phrases.tsv) the meaning it has
/// for them, and adds those that the dictionary lacks. An error for a row that
/// is there twice, or that `blocked` has too.
pub fn correct(
    all: &mut Vec<Phrase>,
    curated: &'static str,
    blocked: &HashSet<&str>,
) -> Result<(), String> {
    let mut at: HashMap<String, usize> = HashMap::new();
    for (i, phrase) in all.iter().enumerate() {
        at.entry(phrase.text.clone()).or_insert(i);
    }
    let wrong = |text: &str, why: &str| Err(format!("phrases.tsv: {text:?} {why}"));
    for (text, gloss) in curation::pairs(curated, "phrases.tsv") {
        if blocked.contains(text) {
            return wrong(text, "is in bad_phrases.txt too");
        }
        if !text.contains(' ') {
            return wrong(text, "is one word: it goes to glosses.tsv");
        }
        let new = Phrase {
            text: text.to_string(),
            pos: if gloss.starts_with("to ") {
                "verb"
            } else {
                "phrase"
            }
            .to_string(),
            gloss: gloss.to_string(),
            adult: false,
            by_hand: true,
        };
        match at.get(text) {
            Some(&i) if all[i].by_hand => return wrong(text, "is listed twice"),
            Some(&i) => {
                let old = &mut all[i];
                *old = Phrase {
                    pos: old.pos.clone(),
                    adult: old.adult,
                    ..new
                };
            }
            None => {
                at.insert(text.to_string(), all.len());
                all.push(new);
            }
        }
    }
    Ok(())
}

/// An error that names the phrases corrected or added by hand that no sentence
/// shows: what was written for them would be lost in silence.
pub fn none_missing(all: &[Phrase], kept: &[Kept]) -> Result<(), String> {
    let kept: HashSet<&str> = kept.iter().map(|k| k.text.as_str()).collect();
    let missing: Vec<String> = all
        .iter()
        .filter(|p| p.by_hand && !kept.contains(p.text.as_str()))
        .map(|p| format!("{} ({})", p.text, p.gloss))
        .collect();
    if missing.is_empty() {
        return Ok(());
    }
    Err(format!(
        "no good sentence says what these mean (curation/phrases.tsv):\n  {}",
        missing.join("\n  ")
    ))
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
        example: Option<(bool, &'a Pair, usize)>,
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
        let mut here: HashMap<usize, (bool, usize)> = HashMap::new();
        for (start, end, phrases) in &spans {
            let part = spans
                .iter()
                .any(|(s, e, _)| s <= start && end <= e && e - s > end - start);
            for i in phrases.iter() {
                let (held, at) = here.entry(*i).or_insert((true, *start));
                if *held && !part {
                    (*held, *at) = (false, *start);
                }
            }
        }
        if here.is_empty() {
            continue;
        }
        let en = english_tokens(&pair.en);
        for (i, (part, start)) in here {
            let f = found.entry(i).or_insert(Found {
                uses: 0,
                shown: 0,
                example: None,
            });
            f.uses += 1;
            if !linker.shows(&senses[i], &en) && !says(&all[i], &en) {
                continue;
            }
            f.shown += 1;
            let adult = all[i].adult;
            if fit
                && (adult || !pair.adult)
                && SHOWN.contains(&pair.es.chars().count())
                && (adult || !linker.unsuitable(&toks))
                && linker.voseo(&toks).is_none()
                && f.example.is_none_or(|(held_part, held, _)| {
                    (part, length(pair)) < (held_part, length(held))
                })
            {
                f.example = Some((part, pair, start));
            }
        }
    }

    let by_id: HashMap<i64, &Lemma> = ids.iter().copied().zip(words).collect();
    let id_of: HashMap<&str, i64> = words
        .iter()
        .map(|w| w.lemma.as_str())
        .zip(ids.iter().copied())
        .collect();
    let rank: HashMap<i64, usize> = ids.iter().copied().zip(0..).collect();
    let mut kept: Vec<Kept> = found
        .into_iter()
        .filter(|(i, f)| {
            (all[*i].adult || all[*i].by_hand)
                || f.uses >= MIN_USES && f.shown as f32 >= MIN_SHOWN * f.uses as f32
        })
        .filter_map(|(i, f)| {
            let phrase = &all[i];
            let (_, example, start) = f.example?;
            // what the words of the phrase are in its example: "sed" is the
            // thirst in "morir de sed", and not "be!", of ser
            let (toks, en) = (tokens(&example.es), english_tokens(&example.en));
            let parts = tokens(&phrase.text);
            let verb = (phrase.pos == "verb")
                .then(|| parts[0].as_str())
                .map(|first| first.strip_suffix("se").unwrap_or(first))
                .and_then(|verb| verbs.get(verb));
            let glossed = english_tokens(&phrase.gloss);
            let of_token = |i: usize| -> Option<i64> {
                // as the meaning has it ("in fact" is hecho, not hacer), or
                // else as the sentence does
                let told = linker.link_in(&toks, i, &glossed);
                let shown = told.iter().any(|id| linker.supports(*id, &glossed));
                let of = if shown {
                    told
                } else {
                    linker.link_in(&toks, i, &en)
                };
                // of a thing and a deed it is the thing: "dar vueltas"
                let deed = |id: &i64| by_id.get(id).is_some_and(|w| w.pos == "verb");
                of.into_iter()
                    .min_by_key(|id| (i > start && deed(id), rank.get(id)))
            };
            let theirs: Vec<(i64, bool)> = (0..parts.len())
                .filter_map(|n| match verb {
                    Some(verb) if n == 0 => id_of.get(verb.lemma.as_str()).copied(),
                    _ => of_token(start + n),
                })
                .filter_map(|id| {
                    let w = by_id.get(&id)?;
                    let taught = w.region.is_none() && (w.register.is_none() || phrase.adult);
                    taught.then(|| (id, FUNCTION.contains(&w.pos.as_str())))
                })
                .collect();
            // "por qué" has only small words, and is about them
            let small = theirs.len() == parts.len() && theirs.iter().all(|(_, function)| *function);
            let mut word_ids: Vec<i64> = theirs
                .into_iter()
                .filter(|(_, function)| small || !function)
                .map(|(id, _)| id)
                .collect();
            word_ids.sort_unstable();
            word_ids.dedup();
            (!word_ids.is_empty()).then(|| Kept {
                text: phrase.text.clone(),
                gloss: phrase.gloss.clone(),
                example: example.clone(),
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
            passed_over: None,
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

    fn phrase(text: &str, pos: &str, gloss: &str) -> Phrase {
        Phrase {
            text: text.to_string(),
            // "by hand" is written there as a part of speech of its own
            pos: pos.trim_end_matches(" by hand").to_string(),
            gloss: gloss.to_string(),
            adult: text.contains("cojones"),
            by_hand: pos.ends_with(" by hand"),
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
            lemma("ser", "verb", "to be", &["sed", "es"]),
            lemma("sed", "noun", "thirst", &[]),
            lemma("morir", "verb", "to die", &["muero"]),
            lemma("por", "prep", "for", &[]),
            lemma("qué", "pron", "what", &[]),
        ];
        let ids = [6, 1, 2, 3, 4, 5, 7, 8, 9, 10, 11];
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
                noun: w.pos == "noun",
                minor: false,
            }),
            English::parse("miss\tmissed\ndie\tdying").unwrap(),
        );
        let all: Vec<Phrase> = phrases
            .iter()
            .map(|(text, pos, gloss)| phrase(text, pos, gloss))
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
        assert_eq!(kept[0].example.es, "Te echa de menos cada día.");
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
        assert_eq!((kept[0].example.es.as_str(), kept[0].uses), (MISS[0].0, 3));
        // nothing left to show it with
        assert!(picked(&phrase, &[], &MISS, &[]).is_empty());
    }

    #[test]
    fn a_plain_phrase_has_no_example_from_the_adult_sessions() {
        let phrase = [("echar de menos", "verb", "to miss (someone)")];
        let naked = ("Echo de menos a mi ex.", "I miss my ex naked.");
        let kept = picked(&phrase, &[naked, MISS[0], MISS[2]], &[], &[]);
        assert_eq!((kept[0].example.es.as_str(), kept[0].uses), (MISS[0].0, 3));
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
                .map(|k| k.example.es.as_str())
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

    #[test]
    fn a_meaning_written_by_hand_wins_and_the_phrase_has_to_be_there() {
        let blocked: HashSet<&str> = ["a cargo"].into();
        let mut all = vec![phrase("al azar", "adv", "random")];
        correct(
            &mut all,
            "al azar\tat random\nde nada\tyou're welcome\ntener sed\tto be thirsty",
            &blocked,
        )
        .unwrap();
        let read: Vec<(&str, &str, &str)> = (all.iter())
            .map(|p| (p.text.as_str(), p.pos.as_str(), p.gloss.as_str()))
            .collect();
        assert_eq!(
            read,
            [
                ("al azar", "adv", "at random"),
                ("de nada", "phrase", "you're welcome"),
                ("tener sed", "verb", "to be thirsty"),
            ]
        );
        let lost = none_missing(&all, &[]).unwrap_err();
        assert!(lost.contains("de nada (you're welcome)"), "{lost}");
        for (row, why) in [
            ("a cargo\tin charge", "bad_phrases.txt"),
            ("azar\tchance", "one word"),
            ("de nada\tnot at all", "twice"),
        ] {
            let wrong = correct(&mut all, row, &blocked).unwrap_err();
            assert!(wrong.contains(why), "{wrong}");
        }
    }

    #[test]
    fn a_phrase_by_hand_needs_one_good_sentence() {
        let why = [("por qué", "phrase by hand", "why")];
        let sentences = [("¿Por qué es de una vez?", "Why is it at once?")];
        let kept = picked(&why, &sentences, &[], &[]);
        // all its words are small, so it is on the cards of those
        assert_eq!((kept.len(), &kept[0].word_ids[..]), (1, &[10, 11][..]));
        assert!(picked(
            &why,
            &[("¿Por qué es de una vez?", "Is it at once?")],
            &[],
            &[]
        )
        .is_empty());
        // that of the dictionary needs three
        assert!(picked(&[("por qué", "adv", "why")], &sentences, &[], &[]).is_empty());
    }

    #[test]
    fn a_phrase_is_on_the_cards_of_what_its_words_mean_in_it() {
        // "sed" is the thirst, and not "be!", of ser
        let phrase = [("morir de sed", "verb by hand", "to die of thirst")];
        let kept = picked(
            &phrase,
            &[("Me muero de sed, mamá.", "I'm dying of thirst, mum.")],
            &[],
            &[],
        );
        assert_eq!(kept[0].word_ids, [8, 9]);
    }
}
