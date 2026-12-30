//! Set phrases ("echar de menos"): which of the dictionary's make a fair
//! question, which mean nearly the same, and where the sentences use them.
//!
//! A phrase goes by its text everywhere: its id is another one in every build
//! of the dictionary.

use std::collections::HashMap;
use tilde_core::srt::strip_accents;

/// Phrases that are in the dictionary and are never asked about. A question
/// needs a gloss that is right on its own, and Spanish that is said in Spain.
const NOT_ASKED: &[&str] = &[
    // the gloss is only a piece of what it means, or not what it means at all
    "a cargo", "a finales de", "a la ligera", "a las armas", "a mediados", "a principios", "a que no", "al cabo",
    "al lado", "de a pie", "de cara", "de verdad", "dejar caer", "el amor es ciego", "en cama", "en plan", "en su vida", "he aquí",
    "hacer el papel", "ni hablar", "sacar punta", "ser como", "tercer grado", "tiempo parcial", "una barbaridad", "y pico",
    // said in America, and otherwise in Spain
    "a la mano", "acondicionador de aire", "anteojos de sol", "atrás de", "comida chatarra", "control remoto",
    "goma de mascar", "lápiz labial", "no tiene caso", "platillo volador", "poner atención", "seguir derecho",
    "tomar una siesta", "traer puesto",
    // the same in both languages
    "heavy metal", "ping pong",
];

/// Phrases that could stand for each other, or nearly, though their glosses
/// have no part in common ("because of", "due to"). None is offered as a
/// wrong answer where another of its group is the right one.
const ALIKE: &[&[&str]] = &[
    &["a causa de", "debido a", "gracias a", "ya que", "dado que", "visto que", "a raíz de", "como resultado de"],
    &["así que", "como resultado", "en consecuencia", "de modo que", "de manera que", "a fin de", "con el fin de"],
    &["a veces", "algunas veces", "en ocasiones", "alguna vez", "rara vez", "a menudo"],
    &["ya no", "nunca más", "nunca jamás", "jamás de los jamases"],
    &["de inmediato", "ahora mismo", "en breve", "al instante", "en el acto", "cuanto antes", "lo antes posible", "tan pronto como sea posible", "de pronto"],
    &["a la vez", "al mismo tiempo", "de inmediato", "al instante"],
    &["más tarde", "más adelante", "hasta luego", "hasta pronto", "algún día", "un día de estos"],
    &["por fin", "al fin", "al final", "con el tiempo", "a la larga", "a largo plazo"],
    &["en realidad", "de hecho", "en efecto", "de veras", "en serio", "a decir verdad"],
    &["sin embargo", "en cambio", "aun así", "a pesar de", "pese a", "por otro lado", "por el contrario", "al contrario", "todo lo contrario", "solo que"],
    &["de todos modos", "de todas maneras", "en todo caso", "en cualquier caso", "de cualquier modo", "como sea", "aun así", "pase lo que pase", "lo que sea"],
    &["de nuevo", "otra vez", "una vez más", "una y otra vez"],
    &["cada vez más", "más y más"],
    &["todo el tiempo", "todo el rato", "para siempre", "en todo momento", "a toda hora", "de por vida", "sin cesar"],
    &["más o menos", "cerca de", "alrededor de", "por ahí"],
    &["acerca de", "al respecto", "en torno a", "en torno", "alrededor de"],
    &["en general", "por lo general", "en su mayoría", "en gran parte", "a menudo", "en conjunto"],
    &["al menos", "por lo menos", "como mínimo"],
    &["como mucho", "a lo sumo", "como máximo"],
    &["por supuesto", "desde luego", "sin duda alguna", "sin lugar a dudas", "a ciencia cierta"],
    &["por suerte", "por fortuna", "de milagro"],
    &["a solas", "por su cuenta", "por sí mismo", "por sí solo", "por separado"],
    &["en secreto", "a escondidas", "en privado", "en silencio", "en voz baja"],
    &["en lugar de", "en vez de", "en cambio"],
    &["a menos que", "a no ser que"],
    &["siempre que", "siempre y cuando", "con tal de que", "cada vez"],
    &["aun cuando", "como si", "por más que"],
    &["de ninguna manera", "de ningún modo", "en absoluto"],
    &["al lado de", "junto a", "cerca de"],
    &["delante de", "en frente de", "por delante"],
    &["encima de", "por encima"],
    &["detrás de", "por detrás", "hacia atrás", "de vuelta"],
    &["por allí", "por ahí", "más allá", "lejos de"],
    &["por ahora", "por el momento", "de momento", "hasta ahora", "ahora mismo", "a estas alturas"],
    &["hasta ahora", "hasta el momento", "hasta la fecha"],
    &["hoy en día", "el día de hoy"],
    &["a tiempo", "en punto", "justo a tiempo", "por adelantado", "de antemano", "gracias de antemano"],
    &["a tiempo", "en el último momento", "a última hora"],
    &["en particular", "en especial"],
    &["es decir", "en otras palabras", "quiero decir", "querer decir", "en pocas palabras", "en una palabra"],
    &["de día", "por el día"],
    &["de noche", "por la noche"],
    &["por casualidad", "por accidente", "sin querer"],
    &["al principio", "a primera vista", "a primera hora", "antes que nada", "antes de nada", "desde un principio"],
    &["a partir de", "de ahora en adelante", "de aquí en adelante", "en adelante"],
    &["por todas partes", "por todos lados"],
    &["en calma", "en paz"],
    &["de guardia", "de servicio"],
    &["a pie", "de pie"],
    &["tener en cuenta", "tomar en cuenta", "tener presente"],
    &["llevar puesto", "tener puesto"],
    &["ponerse de pie", "estar de pie"],
    &["dar la vuelta", "dar vuelta", "dar vueltas", "dar la espalda"],
    &["perder el tiempo", "matar el tiempo", "pasar tiempo", "ganar tiempo"],
    &["perder la cabeza", "perder los estribos", "poner de los nervios"],
    &["dar las gracias", "dar gracias"],
    &["llegar a ser", "hacerse tarde"],
    &["hacer daño", "dar miedo"],
    &["morir de hambre", "tengo hambre", "muerto de hambre"],
    &["tener ganas", "dar la gana"],
    &["darse por vencido", "tirar la toalla", "echarse atrás"],
    &["estar de broma", "tomar el pelo"],
    &["cómo estás", "cómo le va", "qué hay de nuevo", "qué me cuentas"],
    &["no importa", "no hay problema", "no es nada", "no te preocupes", "no se preocupe", "no se preocupen"],
    &["me llamo", "cuál es tu nombre"],
    &["mucho gusto", "encantado de conocerte"],
    &["ser humano", "cuerpo humano", "raza humana", "naturaleza humana"],
    &["casa de campo", "a casa", "en casa"],
    &["de broma", "estar de broma"],
];

pub fn is_asked(phrase: &str) -> bool {
    !NOT_ASKED.contains(&phrase)
}

/// Whether one of two phrases would do, or nearly, where the other is meant.
/// What their glosses share is looked at elsewhere (`gloss_parts`).
pub fn alike(a: &str, b: &str) -> bool {
    ALIKE.iter().any(|group| group.contains(&a) && group.contains(&b))
}

/// What a phrase is made around.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    /// "echar de menos": a verb, which a sentence has in any of its forms.
    Verb,
    /// "fin de semana"
    Thing,
    /// "a veces", "así que", "cómo estás"
    Other,
}

/// The verb of a phrase that starts with one, as the dictionary has it: "dar"
/// for "darse cuenta". `is_verb` knows the dictionary's verbs.
pub fn verb_of(phrase: &str, is_verb: impl Fn(&str) -> bool) -> Option<&str> {
    let (first, _) = phrase.split_once(' ')?;
    [Some(first), first.strip_suffix("se")].into_iter().flatten().find(|verb| verb.ends_with('r') && is_verb(verb))
}

/// `is_noun` knows the nouns among the words of the phrase.
pub fn shape_of(phrase: &str, verb: Option<&str>, is_noun: impl Fn(&str) -> bool) -> Shape {
    if verb.is_some() {
        return Shape::Verb;
    }
    // "gracias a" and "acerca de" want something after them, and what starts
    // with a small word is no thing: "a casa"
    const LINKS: [&str; 5] = ["a", "de", "que", "con", "como"];
    let words: Vec<&str> = phrase.split(' ').collect();
    let open = words.last().is_some_and(|word| LINKS.contains(word));
    let singular = |word: &str| ["s", "es"].into_iter().filter_map(|end| word.strip_suffix(end)).any(&is_noun);
    let named = |at: usize| words.get(at).is_some_and(|word| is_noun(word) || singular(word));
    let first_is_long = words.first().is_some_and(|word| word.chars().count() > 3);
    if !open && (named(0) || (first_is_long && words.len() == 2 && named(1))) {
        Shape::Thing
    } else {
        Shape::Other
    }
}

/// The phrases by the first word that a sentence can have them with, for
/// finding them in it. Words go by the numbers `reading` gives them.
#[derive(Default)]
pub struct Finder {
    starting: HashMap<u32, Vec<(Vec<u32>, usize)>>,
}

impl Finder {
    /// Phrase number `phrase` is `rest` after any of `firsts`.
    pub fn add(&mut self, phrase: usize, firsts: impl IntoIterator<Item = u32>, rest: &[u32]) {
        for first in firsts {
            self.starting.entry(first).or_default().push((rest.to_vec(), phrase));
        }
    }

    /// Where a sentence made of `words` has a phrase: (phrase, its first word,
    /// the one after its last). Not where it is only a piece of a longer one:
    /// "cada vez más" is no example of "cada vez".
    pub fn find(&self, words: &[u32]) -> Vec<(usize, usize, usize)> {
        let mut found: Vec<(usize, usize, usize)> = Vec::new();
        for (at, first) in words.iter().enumerate() {
            for (rest, phrase) in self.starting.get(first).into_iter().flatten() {
                if words[at + 1..].starts_with(rest) {
                    found.push((*phrase, at, at + 1 + rest.len()));
                }
            }
        }
        let whole: Vec<_> = found
            .iter()
            .filter(|(_, from, to)| !found.iter().any(|(_, f, t)| f <= from && to <= t && t - f > to - from))
            .copied()
            .collect();
        whole
    }
}

/// Whether the English of a sentence says what a phrase means: one part of its
/// gloss, word for word. Of a verb, the words that go with it ("to be right"
/// is "you're right"), or if it stands alone, any form that starts like it
/// ("to miss" is "missed"). Strict, as a sentence that has the words of a
/// phrase needn't have the phrase.
pub fn shows(gloss: &str, verb: bool, english: &str) -> bool {
    let said = plain_words(english);
    let has = |part: &[String]| !part.is_empty() && said.windows(part.len()).any(|words| words == part);
    crate::content::gloss_parts(Some(gloss)).iter().any(|part| {
        let part = plain_words(part);
        match part.as_slice() {
            [alone] if verb => said.iter().any(|word| is_form(word, alone)),
            [_, rest @ ..] if verb => has(rest) && rest.iter().any(|word| word.len() > 2),
            part => has(part),
        }
    })
}

/// Whether an English word is a regular form of a verb: "missed", of "miss".
fn is_form(word: &str, verb: &str) -> bool {
    let stem = verb.strip_suffix(['e', 'y']).unwrap_or(verb);
    let Some(end) = word.strip_prefix(stem) else { return false };
    // "stopped" says its last letter twice
    let end = end.strip_prefix(|c| stem.ends_with(c) && verb == stem).filter(|end| ["ed", "ing"].contains(end)).unwrap_or(end);
    word == verb || ["s", "es", "ed", "ing", "ies", "ied", "ying"].contains(&end)
}

fn plain_words(english: &str) -> Vec<String> {
    let text = strip_accents(&english.to_lowercase()).replace('’', "'");
    text.split(|c: char| !c.is_alphanumeric() && c != '\'').filter(|word| !word.is_empty()).map(String::from).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::content::ContentDb;

    #[test]
    fn the_phrases_named_here_are_in_the_dictionary() {
        let content = ContentDb::open(std::path::Path::new(concat!(env!("CARGO_MANIFEST_DIR"), "/../../src-tauri/resources/content.db"))).unwrap();
        let all: Vec<String> = content.every_phrase().into_iter().map(|p| p.es).collect();
        let named = NOT_ASKED.iter().chain(ALIKE.iter().copied().flatten());
        let gone: Vec<_> = named.filter(|name| !all.iter().any(|es| es == *name)).collect();
        assert!(gone.is_empty(), "no phrase of the dictionary: {gone:?}");
    }

    #[test]
    fn a_phrase_is_found_whole_and_in_the_forms_of_its_verb() {
        // 1 cada, 2 vez, 3 más, 4 echar, 5 echo, 6 de, 7 menos
        let mut finder = Finder::default();
        finder.add(0, [1], &[2]);
        finder.add(1, [1], &[2, 3]);
        finder.add(2, [4, 5], &[6, 7]);
        assert_eq!(finder.find(&[9, 1, 2]), [(0, 1, 3)]);
        assert_eq!(finder.find(&[1, 2, 3]), [(1, 0, 3)]);
        assert_eq!(finder.find(&[5, 6, 7, 1, 2, 8]), [(2, 0, 3), (0, 3, 5)]);
        assert!(finder.find(&[1]).is_empty() && finder.find(&[6, 7]).is_empty());
        let verbs = ["dar", "echar"];
        let verb = |phrase| verb_of(phrase, |w| verbs.contains(&w));
        assert_eq!((verb("darse cuenta"), verb("echar de menos"), verb("a veces"), verb("dar")), (Some("dar"), Some("echar"), None, None));
    }

    #[test]
    fn the_english_has_to_say_what_the_phrase_means() {
        assert!(shows("sometimes", false, "Sometimes, I sing."));
        assert!(!shows("sometimes", false, "I sing."));
        assert!(shows("instead of, in place of", false, "He went in place of his father."));
        assert!(!shows("on", false, "Only once."));
        assert!(shows("to be right", true, "You're right."));
        assert!(shows("to miss", true, "She missed you.") && !shows("to miss", true, "The mission failed."));
        assert!(shows("to realize, to notice", true, "He's realizing it now."));
        assert!(shows("to quit; to stop", true, "It stopped.") && shows("to apologize", true, "I apologize."));
        assert!(!shows("to go", true, "Good."));
        assert!(!shows("to go to", true, "To whom?"));
    }

    #[test]
    fn phrases_that_mean_the_same_know_each_other() {
        assert!(alike("a causa de", "debido a") && alike("debido a", "a causa de"));
        assert!(!alike("a causa de", "a veces"));
        assert!(is_asked("echar de menos") && !is_asked("ni hablar"));
    }
}
