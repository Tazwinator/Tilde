//! Set phrases ("echar de menos"): which mean nearly the same, and where the
//! sentences use them. Every one in the dictionary makes a fair question: one
//! that doesn't is left out of it (crates/tilde-pipeline/curation/bad_phrases.txt).
//!
//! A phrase goes by its text everywhere: its id is another one in every build
//! of the dictionary.

use std::collections::HashMap;
use tilde_core::srt::strip_accents;

/// Phrases that could stand for each other, or nearly, though their glosses
/// have no part in common ("because of", "due to"). None is offered as a
/// wrong answer where another of its group is the right one.
const ALIKE: &[&[&str]] = &[
    &["a causa de", "debido a", "gracias a", "ya que", "dado que", "visto que", "a raíz de", "como resultado de", "ahora que"],
    &["así que", "como resultado", "en consecuencia", "de modo que", "de manera que", "a fin de", "con el fin de", "por lo tanto", "por eso", "por lo que", "para que"],
    &["a veces", "algunas veces", "en ocasiones", "alguna vez", "rara vez", "a menudo", "de vez en cuando", "casi nunca"],
    &["ya no", "nunca más", "nunca jamás", "jamás de los jamases", "por ahora", "desde entonces"],
    &["de inmediato", "ahora mismo", "en breve", "al instante", "en el acto", "cuanto antes", "lo antes posible", "tan pronto como sea posible", "de pronto", "en seguida", "de repente", "de una vez", "en cuanto", "sin demora"],
    &["a la vez", "al mismo tiempo", "de inmediato", "al instante", "mientras tanto", "de una vez"],
    &["más tarde", "más adelante", "hasta luego", "hasta pronto", "algún día", "un día de estos", "pasado mañana", "ya veremos"],
    &["por fin", "al fin", "al final", "con el tiempo", "a la larga", "a largo plazo"],
    &["en realidad", "de hecho", "en efecto", "de veras", "en serio", "a decir verdad", "de verdad", "por cierto"],
    &["sin embargo", "en cambio", "aun así", "a pesar de", "pese a", "por otro lado", "por el contrario", "al contrario", "todo lo contrario", "solo que", "ahora bien", "a pesar de que", "por otra parte", "por un lado"],
    &["de todos modos", "de todas maneras", "en todo caso", "en cualquier caso", "de cualquier modo", "aun así", "pase lo que pase", "lo que sea", "de todas formas"],
    &["de nuevo", "otra vez", "una vez más", "una y otra vez"],
    &["cada vez más", "más y más"],
    &["todo el tiempo", "todo el rato", "para siempre", "en todo momento", "a toda hora", "de por vida", "sin cesar", "todo el día", "cada vez"],
    &["más o menos", "cerca de", "alrededor de", "por ahí", "un tanto", "a eso de", "por poco"],
    &["acerca de", "al respecto", "en torno a", "alrededor de"],
    &["en general", "por lo general", "en su mayoría", "en gran parte", "a menudo", "en conjunto"],
    &["al menos", "por lo menos", "como mínimo"],
    &["por supuesto", "desde luego", "sin duda alguna", "sin lugar a dudas", "a ciencia cierta", "claro que sí", "sin duda", "de verdad"],
    &["por suerte", "por fortuna", "de milagro"],
    &["a solas", "por su cuenta", "por sí mismo", "por sí solo", "por separado", "a mano"],
    &["en secreto", "a escondidas", "en privado", "en silencio", "en voz baja"],
    &["en lugar de", "en vez de", "en cambio"],
    &["a menos que", "a no ser que", "si no", "sin que"],
    &["siempre que", "siempre y cuando", "con tal de que", "cada vez", "en cuanto"],
    &["aun cuando", "como si", "por más que", "y eso que", "a pesar de que", "por mucho que"],
    &["de ninguna manera", "de ningún modo", "en absoluto", "para nada", "qué va", "claro que no", "ni idea"],
    &["al lado de", "junto a", "cerca de", "al lado", "a la vuelta de la esquina", "alrededor de"],
    &["delante de", "en frente de", "por delante"],
    &["detrás de", "por detrás", "hacia atrás", "de vuelta"],
    &["por allí", "por ahí", "más allá", "lejos de", "por aquí"],
    &["por ahora", "por el momento", "de momento", "hasta ahora", "ahora mismo", "a estas alturas"],
    &["hasta ahora", "hasta el momento", "hasta la fecha"],
    &["hoy en día", "el día de hoy", "ahora mismo", "a diario"],
    &["a tiempo", "en punto", "justo a tiempo", "por adelantado", "de antemano", "gracias de antemano"],
    &["a tiempo", "en el último momento", "a última hora"],
    &["es decir", "en otras palabras", "quiero decir", "querer decir", "en pocas palabras", "en una palabra", "o sea", "más bien", "por ejemplo"],
    &["de día", "por el día"],
    &["de noche", "por la noche", "por la tarde", "de la tarde"],
    &["por casualidad", "por accidente", "sin querer"],
    &["al principio", "a primera vista", "a primera hora", "antes que nada", "antes de nada", "desde un principio", "ante todo", "en principio", "a principios de"],
    &["a partir de", "de ahora en adelante", "de aquí en adelante", "en adelante", "desde entonces", "desde que"],
    &["por todas partes", "por todos lados", "en todas partes"],
    &["en calma", "en paz"],
    &["de guardia", "de servicio"],
    &["a pie", "de pie"],
    &["tener en cuenta", "tomar en cuenta", "tener presente", "fijarse en", "darse cuenta"],
    &["llevar puesto", "tener puesto"],
    &["dar la vuelta", "dar vueltas", "dar la espalda", "dar una vuelta", "dar un paseo", "al revés"],
    &["perder el tiempo", "matar el tiempo", "pasar tiempo", "ganar tiempo", "perder el tren"],
    &["perder la cabeza", "perder los estribos", "poner de los nervios"],
    &["llegar a ser", "hacerse tarde"],
    &["hacer daño", "dar miedo", "hacerse daño"],
    &["tener ganas", "dar la gana", "dar gusto"],
    &["darse por vencido", "tirar la toalla", "echarse atrás", "dejar de"],
    &["estar de broma", "tomar el pelo", "hacer gracia", "reírse de"],
    &["cómo estás", "qué hay de nuevo", "qué me cuentas", "qué tal", "qué pasa"],
    &["no importa", "no hay problema", "no es nada", "no te preocupes", "no se preocupe", "no se preocupen", "no pasa nada", "dar igual", "de nada", "a mí qué", "y qué"],
    &["me llamo", "cuál es tu nombre", "cómo te llamas", "cómo se llama usted", "cuál es su nombre"],
    &["mucho gusto", "encantado de conocerte"],
    &["ser humano", "cuerpo humano", "raza humana", "naturaleza humana"],
    &["casa de campo", "a casa", "en casa", "volver a casa", "quedarse en casa"],
    &["de broma", "estar de broma"],
    &["por eso", "por lo tanto", "así que", "por lo que", "ya que", "dado que"],
    &["cada día", "todos los días", "a diario", "día a día", "todo el día"],
    &["hacer una foto", "sacar una foto"],
    &["valer la pena", "merecer la pena"],
    &["qué pena", "qué lástima", "por desgracia"],
    &["de niño", "de pequeño"],
    &["echar la siesta", "quedarse dormido", "irse a la cama", "tener sueño"],
    &["ponerse a", "empezar a"],
    &["acabar de", "acabar con", "acabar por", "dejar de"],
    &["en medio de", "en mitad de", "a mediados de", "dentro de"],
    &["a principios de", "a finales de", "a mediados de"],
    &["lavar los platos", "fregar los platos"],
    &["lavarse los dientes", "cepillarse los dientes"],
    &["hace mucho", "hace tiempo", "hace poco", "desde hace", "mucho tiempo"],
    &["estar de acuerdo", "de acuerdo"],
    &["hacer frío", "tener frío"],
    &["hacer calor", "tener calor"],
    &["enamorarse de", "casarse con", "acostarse con"],
    &["pensar en", "soñar con", "acordarse de"],
    &["pedir perdón", "pedir disculpas", "lo siento"],
    &["dar un paseo", "dar una vuelta", "a pie"],
    &["ir de compras", "hacer la compra"],
    &["buenos días", "buenas tardes", "buenas noches", "hasta mañana", "dulces sueños"],
    &["hasta luego", "hasta mañana", "hasta pronto"],
    &["por la mañana", "de la mañana", "a primera hora"],
    &["encontrarse con", "quedar con"],
    &["tener miedo", "dar miedo"],
    &["tener cuidado", "tener cuidado con", "tener cuidado de", "con cuidado"],
    &["tener éxito", "salir bien", "seguir adelante", "salir adelante", "tener suerte"],
    &["llevarse bien", "hacerse amigo", "hacer amigos", "hacer buenas migas"],
    &["pasarlo bien", "pasar tiempo"],
    &["ir a buscar", "ir a parar"],
    &["a lo mejor", "tal vez", "quién sabe"],
    &["la última vez", "la próxima vez", "primera vez", "otra vez", "una vez más"],
    &["en otro lugar", "en otra parte", "en alguna parte", "en ninguna parte", "fuera de lugar"],
    &["en la cama", "en cama", "irse a la cama"],
    &["por dentro", "dentro de"],
    &["por fuera", "fuera de", "al aire libre"],
    &["por debajo de", "de abajo", "hacia abajo"],
    &["por encima", "encima de", "hacia arriba"],
    &["cambiar de idea", "cambiar de opinión"],
    &["prestar atención", "hacer caso", "tener cuidado", "fijarse en", "llamar la atención"],
    &["guardar silencio", "en silencio", "cerrar la boca"],
    &["echar un vistazo", "a primera vista", "a simple vista"],
    &["llamar por teléfono", "coger el teléfono"],
    &["echar una mano", "hacer un favor"],
    &["hacer falta", "hay que", "tener que", "no hace falta"],
    &["de nada", "muchas gracias", "muchísimas gracias", "gracias por"],
    &["gracias por", "gracias a", "dar las gracias", "dar gracias"],
    &["por favor", "puedes ayudarme", "puede ayudarme"],
    &["claro que sí", "por supuesto", "desde luego", "de acuerdo", "muy bien"],
    &["quién sabe", "nunca se sabe", "ya veremos", "el tiempo dirá"],
    &["en caso de", "en caso de que", "por si", "por si acaso"],
    &["tanto como", "tal como", "así como", "al igual que", "igual a"],
    &["en cuanto", "tan pronto como", "después de que"],
    &["mientras que", "mientras tanto", "a medida que"],
    &["sobre todo", "ante todo", "antes que nada", "en especial", "en particular", "antes de nada"],
    &["en torno a", "a eso de", "cerca de", "más o menos"],
    &["al final", "por fin", "al fin", "a la larga", "con el tiempo", "al fin y al cabo"],
    &["al fin y al cabo", "de todos modos", "de todas formas"],
    &["a lo lejos", "de lejos", "lejos de"],
    &["de vuelta", "volver a casa", "al revés"],
    &["un poco", "un poco de", "un tanto", "un par de", "unos cuantos", "algunos de"],
    &["un montón de", "la mayoría de", "más y más", "una barbaridad"],
    &["nadie más", "alguien más", "algo más", "nada más", "qué más"],
    &["en general", "por lo general", "como siempre", "como de costumbre"],
    &["saltar de la cama", "levantarse temprano"],
    &["hacer como si", "hacer como que"],
    &["tomar una decisión", "cambiar de opinión"],
    &["pasar por alto", "dejar pasar"],
    &["hacer las paces", "llevarse bien", "dejar en paz"],
    &["morir de sed", "tener sed"],
    &["tener hambre", "morir de hambre", "muerto de hambre"],
    &["ponerse de pie", "estar de pie", "de pie"],
    &["montar en bicicleta", "montar a caballo"],
    &["en autobús", "en coche", "en tren", "en avión", "a pie"],
    &["echar de menos", "echar en falta"],
    &["dar pena", "dar vergüenza", "dar asco"],
    &["dar igual", "no importa", "traer al fresco"],
    &["de una vez", "de una vez por todas"],
    &["por sí mismo", "por sí solo", "por su cuenta", "por cuenta propia"],
    &["tener la culpa", "echar la culpa", "a causa de"],
    &["estar harto", "ya basta"],
    &["como mucho", "a lo sumo", "como máximo", "a más tardar"],
    &["de dónde eres", "de dónde es usted", "dónde estás"],
    &["gracias por su ayuda", "gracias por tu ayuda", "gracias de antemano"],
    &["buen provecho", "que aproveche"],
    &["no fumar", "prohibido fumar"],
    &["puesta de sol", "puesta del sol"],
    &["piel de gallina", "carne de gallina"],
    &["chivo expiatorio", "cabeza de turco"],
    &["pena de muerte", "pena capital"],
    &["lengua extranjera", "idioma extranjero", "segunda lengua"],
    &["sala de estar", "cuarto de estar"],
    &["presión arterial", "presión sanguínea"],
    &["érase una vez", "había una vez"],
    &["andarse con rodeos", "andarse por las ramas", "ir al grano", "al grano"],
    &["tomar por sorpresa", "coger por sorpresa"],
    &["tarde o temprano", "más tarde o más temprano"],
    &["en balde", "en vano"],
    &["de bote en bote", "a muerte"],
    &["hacer dinero", "ganarse la vida", "hacerse rico", "dedicarse a"],
    &["a corto plazo", "a largo plazo", "a la larga"],
    &["en breve", "dentro de", "en cualquier momento"],
    &["para entonces", "en aquel entonces", "desde entonces"],
    &["hacer un esfuerzo", "hacer ejercicio", "hacer deporte"],
    &["en orden", "en forma"],
    &["de moda", "a la moda", "pasado de moda"],
    &["por poco", "a punto de", "estar a punto de", "al borde de"],
];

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
        let named = ALIKE.iter().copied().flatten();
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
    }
}
