pub mod types;

pub mod srt;

pub const APP_NAME: &str = "Tilde";

/// The layout of the word database, which it says of itself (`version` in its
/// `meta`): goes up with every change that an older Tilde couldn't read, or
/// that this one can't do without. The pipeline writes it, and the app starts
/// with no other.
pub const CONTENT_VERSION: &str = "5";

/// The key a word is searched by: lowercase, with accents, diaeresis and ñ
/// folded, so a query typed on any keyboard finds it. Answer checking keeps
/// ñ apart (grading.ts); this is only for lookup. The content database
/// stores these keys (`words.lemma_key`, `form_keys`), so a change here
/// needs a pipeline rebuild.
pub fn search_key(s: &str) -> String {
    s.to_lowercase()
        .chars()
        .map(|c| match c {
            'á' | 'à' => 'a',
            'é' | 'è' => 'e',
            'í' | 'ì' => 'i',
            'ó' | 'ò' => 'o',
            'ú' | 'ù' | 'ü' => 'u',
            'ñ' => 'n',
            other => other,
        })
        .collect()
}

/// XP levels: every 500 XP, with fun Spanish-flavoured names, and their English.
pub const LEVEL_NAMES: [(&str, &str); 10] = [
    ("Turista", "Tourist"),
    ("Aprendiz", "Apprentice"),
    ("Callejero", "Street wanderer"),
    ("Charlatán", "Chatterbox"),
    ("Conversador", "Good talker"),
    ("Cuentista", "Storyteller"),
    ("Bufón", "Jester"),
    ("Bilingüe", "Bilingual"),
    ("Maestro", "Master"),
    ("Leyenda", "Legend"),
];

pub fn level_for_xp(xp: i64) -> (i32, types::Bilingual) {
    let level = (xp / 500) as i32;
    let (es, en) = LEVEL_NAMES[(level as usize).min(LEVEL_NAMES.len() - 1)];
    (level, types::Bilingual::new(es, en))
}

/// All badges the app can award, in a stable order.
pub fn all_badges() -> Vec<types::Badge> {
    // each with its English
    type Text = (&'static str, &'static str);
    let defs: &[(&str, Text, Text)] = &[
        ("first-session", ("Primer Paso", "First Step"), ("Termina tu primera sesión", "Finish your first session")),
        ("ten-sessions", ("Frecuente", "Regular"), ("Termina 10 sesiones", "Finish 10 sessions")),
        ("fifty-sessions", ("Veterano", "Veteran"), ("Termina 50 sesiones", "Finish 50 sessions")),
        ("words-50", ("Cincuentena", "Fifty"), ("Aprende 50 palabras", "Learn 50 words")),
        ("words-200", ("Doscientos", "Two Hundred"), ("Aprende 200 palabras", "Learn 200 words")),
        ("words-500", ("Quinientos", "Five Hundred"), ("Aprende 500 palabras", "Learn 500 words")),
        ("words-1000", ("¡Mil!", "A Thousand!"), ("Aprende 1000 palabras", "Learn 1000 words")),
        ("combo-10", ("Racha de 10", "Ten in a Row"), ("Encadena 10 aciertos seguidos", "Get 10 right in a row")),
        ("combo-25", ("Imparable", "Unstoppable"), ("Encadena 25 aciertos seguidos", "Get 25 right in a row")),
        ("perfect-session", ("Perfecta", "Perfect"), ("Termina una sesión sin un solo fallo", "Finish a session without a single mistake")),
        ("minutes-60", ("Una Hora", "One Hour"), ("Juega 1 hora en total", "Play for 1 hour in all")),
        ("minutes-300", ("Cinco Horas", "Five Hours"), ("Juega 5 horas en total", "Play for 5 hours in all")),
        ("minutes-900", ("Quince Horas", "Fifteen Hours"), ("Juega 15 horas en total", "Play for 15 hours in all")),
        ("minutes-1800", ("Treinta Horas", "Thirty Hours"), ("Juega 30 horas en total", "Play for 30 hours in all")),
        ("conjugation-master", ("Maestro de Verbos", "Master of Verbs"), ("Acierta 100 conjugaciones", "Get 100 verb forms right")),
        ("first-mined", ("Minero", "Miner"), ("Mina tu primera frase de unos subtítulos", "Mine your first sentence from subtitles")),
        ("mined-50", ("Veta Rica", "Rich Seam"), ("Mina 50 frases", "Mine 50 sentences")),
        ("sidecar-hour", ("Multitarea", "Multitasker"), ("Juega 1 hora en modo secundario", "Play for 1 hour in second-screen mode")),
        ("return-trip", ("De Vuelta", "Back Again"), ("Vuelve tras una semana fuera: sin culpa, solo progreso", "Come back after a week away: no guilt, only progress")),
        ("listener", ("Oído Fino", "Sharp Ear"), ("Acierta 200 rondas de escucha", "Get 200 listening rounds right")),
        ("first-mission", ("En Voz Alta", "Out Loud"), ("Di algo en español en la vida real", "Say something in Spanish in real life")),
        ("missions-10", ("Con Mucha Labia", "Gift of the Gab"), ("Di diez cosas en español en la vida real", "Say ten things in Spanish in real life")),
        ("performer", ("Artista", "Performer"), ("Actúa en español delante de alguien", "Perform in Spanish in front of somebody")),
        ("own-first", ("De Cosecha Propia", "Home-Grown"), ("Apunta una palabra que has oído por ahí", "Write down a word you've heard out there")),
    ];
    defs.iter()
        .map(|(id, name, description)| types::Badge {
            id: id.to_string(),
            name: types::Bilingual::new(name.0, name.1),
            description: types::Bilingual::new(description.0, description.1),
            earned_at: None,
        })
        .collect()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn search_key_folds_accents_and_enye() {
        assert_eq!(search_key("ÁRBOL"), "arbol");
        assert_eq!(search_key("Niño"), "nino");
        assert_eq!(search_key("pingüino"), "pinguino");
        assert_eq!(search_key("canté"), "cante");
        assert_eq!(search_key("está"), "esta");
        assert_eq!(search_key("áéíóúüñ ÁÉÍÓÚÜÑ"), "aeiouun aeiouun");
        // a grave accent typed by mistake still finds the word
        assert_eq!(search_key("àèìòù"), "aeiou");
        assert_eq!(search_key("tengo"), "tengo");
        // only search folds ñ: subtitle matching and grading keep it a letter
        assert_eq!(srt::strip_accents("niño"), "niño");
    }

    #[test]
    fn every_level_and_badge_has_its_english() {
        let levels = (0..=LEVEL_NAMES.len() as i64).map(|level| level_for_xp(level * 500).1);
        let badges = all_badges().into_iter().flat_map(|badge| [badge.name, badge.description]);
        for text in levels.chain(badges) {
            assert!(!text.es.is_empty() && !text.en.is_empty(), "{text:?}");
        }
    }
}
