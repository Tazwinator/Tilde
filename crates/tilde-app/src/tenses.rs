//! The verb tenses: the order they open in, and which are open. A sentence
//! in a tense that isn't yet is not shown (see `reading`), and no round asks
//! for its forms.

use rusqlite::Connection;

#[derive(Debug)]
pub struct Tense {
    /// What it is called in `finished`, in `items` and by the screens, whose
    /// words for it are in `src/lib/tenses.ts`.
    pub key: &'static str,
    /// What it is called in the rounds that ask for its forms.
    pub shown: &'static str,
    /// Its names in `conjugations`. The perfecto has none: it is "haber" in
    /// the present and a participle.
    pub tables: &'static [&'static str],
    /// About how many words to have met before it is worth the trouble. A
    /// player who starts from nothing meets some ninety a month. Advice, not
    /// a lock.
    pub words: i64,
}

/// Every tense, in the order they open. The present always is.
pub const TENSES: [Tense; 8] = [
    Tense { key: "presente", shown: "presente", tables: &["presente"], words: 0 },
    Tense { key: "perfecto", shown: "pretérito perfecto", tables: &[], words: 80 },
    Tense { key: "pretérito", shown: "pretérito", tables: &["pretérito"], words: 160 },
    Tense { key: "imperfecto", shown: "imperfecto", tables: &["imperfecto"], words: 250 },
    Tense { key: "futuro", shown: "futuro", tables: &["futuro"], words: 350 },
    Tense { key: "condicional", shown: "condicional", tables: &["condicional"], words: 450 },
    Tense { key: "imperativo", shown: "imperativo", tables: &["imperativo"], words: 600 },
    Tense {
        key: "subjuntivo",
        shown: "subjuntivo presente",
        tables: &["subjuntivo presente", "subjuntivo imperfecto"],
        words: 800,
    },
];

/// The kind a tense goes by in `finished` (it is open) and in `items` (how
/// well its forms are known).
pub const KIND: &str = "tense";

pub fn by_key(key: &str) -> Option<&'static Tense> {
    TENSES.iter().find(|t| t.key == key)
}

/// The tense that a round calls `shown`.
pub fn by_shown(shown: &str) -> Option<&'static Tense> {
    TENSES.iter().find(|t| t.shown == shown)
}

/// Some of the tenses.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct TenseSet(u8);

impl TenseSet {
    pub const NONE: TenseSet = TenseSet(0);
    pub const ALL: TenseSet = TenseSet(u8::MAX);

    /// The one with this key; none for a key that is no tense's.
    pub fn of(key: &str) -> TenseSet {
        Self::where_tense(|t| t.key == key)
    }

    /// The one `conjugations` has under this name; none for "gerundio" and
    /// "participio", which are no tenses.
    pub fn of_table(name: &str) -> TenseSet {
        Self::where_tense(|t| t.tables.contains(&name))
    }

    fn where_tense(is: impl Fn(&Tense) -> bool) -> TenseSet {
        TenseSet(TENSES.iter().enumerate().filter(|(_, t)| is(t)).fold(0, |set, (i, _)| set | 1 << i))
    }

    pub fn with(self, other: TenseSet) -> TenseSet {
        TenseSet(self.0 | other.0)
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }

    pub fn meets(self, other: TenseSet) -> bool {
        self.0 & other.0 != 0
    }

    pub fn has_all(self, other: TenseSet) -> bool {
        self.0 & other.0 == other.0
    }

    pub fn has(self, tense: &Tense) -> bool {
        self.has_all(TenseSet::of(tense.key))
    }
}

/// The tenses this player has open: the present, and those that a check, a
/// lesson or the player opened.
pub fn open(conn: &Connection) -> TenseSet {
    conn.prepare("SELECT DISTINCT id FROM finished WHERE kind = ?1")
        .and_then(|mut stmt| {
            let keys = stmt.query_map([KIND], |r| r.get::<_, String>(0))?;
            Ok(keys.filter_map(|key| key.ok()).fold(TenseSet::NONE, |set, key| set.with(TenseSet::of(&key))))
        })
        .unwrap_or_default()
        .with(TenseSet::of(TENSES[0].key))
}

/// Opens a tense. `score` is the share answered right in its check, or none
/// for a player who opened it without one.
pub fn set_open(conn: &Connection, tense: &Tense, score: Option<f64>) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO finished(kind, id, ts, score) VALUES (?1, ?2, ?3, ?4)",
        rusqlite::params![KIND, tense.key, crate::deck::now() as i64, score],
    )?;
    Ok(())
}

/// Closes a tense again. How well its forms are known is kept.
pub fn set_closed(conn: &Connection, tense: &Tense) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM finished WHERE kind = ?1 AND id = ?2", [KIND, tense.key])?;
    Ok(())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_present_is_open_and_the_others_open_and_close() {
        let user = crate::db::in_memory();
        let is_open = |key: &str| open(&user).has(by_key(key).unwrap());
        let how_many = || TENSES.iter().filter(|t| open(&user).has(t)).count();
        assert!(is_open("presente") && how_many() == 1);

        let past = by_key("pretérito").unwrap();
        set_open(&user, past, Some(0.8)).unwrap();
        // opened twice is open once
        set_open(&user, past, None).unwrap();
        assert!(is_open("pretérito") && how_many() == 2);
        set_closed(&user, past).unwrap();
        assert!(!is_open("pretérito"));
        // the present can't be closed, and what else is finished is no tense
        set_closed(&user, by_key("presente").unwrap()).unwrap();
        user.execute("INSERT INTO finished(kind, id, ts) VALUES ('story', 'futuro', 0), ('tense', 'pasado', 0)", []).unwrap();
        assert!(is_open("presente") && how_many() == 1);
    }

    #[test]
    fn sets_of_tenses() {
        assert!(TENSES.windows(2).all(|t| t[0].words < t[1].words));
        assert!(TenseSet::of("gerundio").is_empty() && TenseSet::of_table("participio").is_empty() && TenseSet::of_table("").is_empty());
        assert_eq!(TenseSet::of_table("subjuntivo imperfecto"), TenseSet::of("subjuntivo"));
        let two = TenseSet::of("futuro").with(TenseSet::of("condicional"));
        assert!(two.meets(TenseSet::of("futuro")) && !two.meets(TenseSet::of("presente")));
        assert!(two.has_all(TenseSet::of("condicional")) && !TenseSet::of("condicional").has_all(two));
        assert!(TenseSet::ALL.has_all(two) && two.has_all(TenseSet::NONE) && !two.meets(TenseSet::NONE));
        assert_eq!(by_shown("subjuntivo presente").map(|t| t.key), Some("subjuntivo"));
    }
}
