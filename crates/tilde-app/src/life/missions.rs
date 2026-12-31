//! Missions: one small thing to say to somebody, or to oneself. One at a
//! time is proposed, and that is all: it has no end date, nobody counts the
//! ones that were left, and saying no to one costs nothing.

use super::{load, Entry};
use crate::{day, db};
use rusqlite::Connection;
use std::collections::{HashMap, HashSet};
use std::sync::LazyLock;
use tilde_core::types::{Bilingual, MissionInfo, Said};

/// Where they are said. The player picks which of them they want.
pub const PLACES: [&str; 5] = ["casa", "mesa", "fuera", "aprender", "solo"];

/// The numbers of words that missions are written for.
pub const LEVELS: [i64; 3] = [0, 100, 300];

/// How it went, in the player's own opinion. All of them earn the same.
pub const HOW: [&str; 3] = ["well", "so_so", "hard"];

/// The kind a mission goes by in `events`.
pub const KIND: &str = "mission";

/// What saying it earns: about what four rounds do. It takes more courage.
pub const XP: i64 = 40;

/// The most characters of a note that are kept.
pub const LONGEST_NOTE: usize = 500;

/// Home is quiet about missions for so many days after one was said, and
/// after "Ahora no". "Now and then" is the point of them.
const REST_AFTER_ONE: i64 = 3;
const REST_AFTER_NO: i64 = 7;

/// The settings that remember which one is being proposed, when "Ahora no"
/// was last pressed, and the places the player doesn't want.
const NOW: &str = "mission_now";
const NO_AT: &str = "mission_no_at";
const PLACES_OFF: &str = "mission_places_off";

pub struct Mission {
    pub id: &'static str,
    pub place: &'static str,
    pub level: i64,
    pub when: Bilingual,
    pub say: Bilingual,
    pub hear: Vec<Bilingual>,
    pub then: Option<Bilingual>,
}

static MISSIONS: LazyLock<Vec<Mission>> = LazyLock::new(|| load("missions.txt", include_str!("../../life/missions.txt"), read));

pub fn all() -> &'static [Mission] {
    &MISSIONS
}

pub fn by_id(id: &str) -> Option<&'static Mission> {
    all().iter().find(|m| m.id == id)
}

fn read(entry: Entry<'static>) -> Result<Mission, String> {
    let [place, level] = entry.args[..] else { return Err("wants a place and a number of words".into()) };
    let (mut when, mut say, mut hear, mut then) = (None, None, Vec::new(), None);
    for (mark, text) in entry.lines {
        let once = |slot: &mut Option<Bilingual>| match slot.replace(text.clone()) {
            None => Ok(()),
            Some(_) => Err(format!("has two of these: {}", text.es)),
        };
        match mark {
            ' ' => once(&mut when)?,
            '>' => once(&mut say)?,
            '+' => once(&mut then)?,
            '<' => hear.push(text),
            _ => return Err(format!("has no use for: {mark} {}", text.es)),
        }
    }
    Ok(Mission {
        id: entry.id,
        place: PLACES.into_iter().find(|p| *p == place).ok_or("is in no such place")?,
        level: level.parse().ok().filter(|l| LEVELS.contains(l)).ok_or("is for no such number of words")?,
        when: when.ok_or("doesn't say when")?,
        say: say.ok_or("has nothing to say")?,
        hear,
        then,
    })
}

/// What decides which mission is proposed.
pub struct Player {
    /// How many words they have met.
    pub met: i64,
    places_off: HashSet<String>,
    /// When each mission was last said, in Unix seconds.
    said: HashMap<String, i64>,
}

impl Player {
    pub fn load(conn: &Connection, met: i64) -> Player {
        let said = conn
            .prepare("SELECT mission, MAX(ts) FROM said GROUP BY mission")
            .and_then(|mut stmt| stmt.query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?.collect())
            .unwrap_or_default();
        Player { met, places_off: places_off(conn).into_iter().collect(), said }
    }

    fn wants(&self, mission: &Mission) -> bool {
        !self.places_off.contains(mission.place)
    }

    /// Those that haven't been said yet, the best one for now first: of those
    /// the player has the words for, the hardest. The rest come after them,
    /// easiest first.
    fn new_ones(&self) -> Vec<&'static Mission> {
        let mut list: Vec<_> = all().iter().filter(|m| self.wants(m) && !self.said.contains_key(m.id)).collect();
        // stable, so within a level they stay in the order of the file
        list.sort_by_key(|m| if m.level <= self.met { (0, -m.level) } else { (1, m.level) });
        list
    }

    /// The one to show: what the player picked or was shown last, and
    /// otherwise the first of the new ones. `None` once all have been said.
    pub fn now(&self, conn: &Connection) -> Option<&'static Mission> {
        let kept = db::get_setting(conn, NOW).and_then(|id| by_id(&id)).filter(|m| self.wants(m));
        kept.or_else(|| self.new_ones().first().copied())
    }

    /// The new one that comes after this one, round and round.
    fn after(&self, mission: Option<&Mission>) -> Option<&'static Mission> {
        let list = self.new_ones();
        let at = mission.and_then(|m| list.iter().position(|other| other.id == m.id));
        list.get(at.map_or(0, |i| (i + 1) % list.len())).copied()
    }

    /// Whether Home should bring it up today.
    pub fn is_time(&self, conn: &Connection) -> bool {
        let rested = |since: Option<i64>, days| since.is_none_or(|ts| day::since(ts as f64) >= days);
        let no = db::get_setting(conn, NO_AT).and_then(|ts| ts.parse().ok());
        rested(no, REST_AFTER_NO) && rested(self.said.values().max().copied(), REST_AFTER_ONE)
    }

    pub fn info(&self, m: &Mission) -> MissionInfo {
        MissionInfo {
            id: m.id.into(),
            place: m.place.into(),
            level: m.level,
            ready: m.level <= self.met,
            when: m.when.clone(),
            say: m.say.clone(),
            hear: m.hear.clone(),
            then: m.then.clone(),
            said_at: self.said.get(m.id).copied(),
        }
    }
}

/// Shows this one from now on.
pub fn pick(conn: &Connection, mission: &Mission) -> rusqlite::Result<()> {
    db::set_setting(conn, NOW, mission.id)
}

/// "Otra": shows the next one.
pub fn next(conn: &Connection, player: &Player) -> rusqlite::Result<()> {
    match player.after(player.now(conn)) {
        Some(mission) => pick(conn, mission),
        None => forget_pick(conn),
    }
}

/// "Ahora no": Home leaves the player alone for a while, and brings another
/// one then.
pub fn rest(conn: &Connection, player: &Player, now: i64) -> rusqlite::Result<()> {
    next(conn, player)?;
    db::set_setting(conn, NO_AT, &now.to_string())
}

fn forget_pick(conn: &Connection) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM settings WHERE key = ?1", [NOW]).map(|_| ())
}

/// The places the player doesn't want. The others are wanted, and so is any
/// that a newer Tilde brings.
pub fn places_off(conn: &Connection) -> Vec<String> {
    let off = db::get_setting(conn, PLACES_OFF).unwrap_or_default();
    PLACES.iter().filter(|p| off.split(',').any(|o| o == **p)).map(|p| p.to_string()).collect()
}

pub fn set_places_off(conn: &Connection, off: &[String]) -> rusqlite::Result<()> {
    let off: Vec<&str> = PLACES.into_iter().filter(|p| off.iter().any(|o| o == p)).collect();
    db::set_setting(conn, PLACES_OFF, &off.join(","))
}

/// Writes down that it was said. The text goes with it: the diary has to read
/// the same if a later Tilde words the mission in another way, or drops it.
pub fn say(conn: &Connection, mission: &Mission, how: &str, now: i64) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO said(ts, mission, es, en, how) VALUES (?1, ?2, ?3, ?4, ?5)",
        rusqlite::params![now, mission.id, mission.say.es, mission.say.en, how],
    )?;
    forget_pick(conn)
}

/// What the player has said, newest first.
pub fn diary(conn: &Connection) -> Vec<Said> {
    let read = |r: &rusqlite::Row| {
        Ok(Said {
            id: r.get(0)?,
            at: r.get(1)?,
            say: Bilingual { es: r.get(2)?, en: r.get(3)? },
            how: r.get(4)?,
            note: r.get(5)?,
        })
    };
    conn.prepare("SELECT id, ts, es, en, how, note FROM said ORDER BY id DESC")
        .and_then(|mut stmt| stmt.query_map([], read)?.collect())
        .unwrap_or_default()
}
