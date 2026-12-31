//! Party pieces: a toast, a joke, a short story, learned line by line and
//! performed. Tilde brings a few, and the player can write their own or
//! change one of these.

use super::{load, Entry};
use rusqlite::{Connection, OptionalExtension};
use std::sync::LazyLock;
use tilde_core::types::{Bilingual, Piece, PieceLine};

/// The kinds a piece goes by in `finished`: gone through from the first line
/// to the last, and performed in front of somebody.
pub const REHEARSED: &str = "piece";
pub const PERFORMED: &str = "piece_performed";

/// The kind both go by in `events`.
pub const KIND: &str = "piece";

/// How much of the text can be on the screen: all of it, the first letters,
/// nothing. What is kept in `finished.score` is this over the most there is.
pub const HELP_LEVELS: i64 = 3;

pub const REHEARSAL_XP: i64 = 15;
pub const PERFORMANCE_XP: i64 = 100;

/// The most that one rehearsal counts for: a piece left open is not practice.
pub const MS_CAP: i64 = 20 * 60 * 1000;

/// How much fits in a piece of the player's own. A line is one breath, and
/// the voice has to say it in a few seconds.
pub const MOST_LINES: usize = 40;
pub const LONGEST_LINE: usize = 200;
pub const LONGEST_TITLE: usize = 80;

/// What a piece of the player's own goes by, before its number in `pieces`.
const OWN: &str = "own:";

static PIECES: LazyLock<Vec<Piece>> = LazyLock::new(|| load("pieces.txt", include_str!("../../life/pieces.txt"), read));

/// The ones Tilde brings.
pub fn ready_made() -> &'static [Piece] {
    &PIECES
}

fn read(entry: Entry<'static>) -> Result<Piece, String> {
    let (mut title, mut about) = (None, None);
    let mut lines: Vec<PieceLine> = Vec::new();
    for (mark, text) in entry.lines {
        match mark {
            ' ' if title.is_none() => title = Some(text),
            '?' if about.is_none() => about = Some(text),
            '>' => lines.push(PieceLine { say: text, act: None }),
            '~' => lines.last_mut().ok_or("has something to do before anything to say")?.act = Some(text),
            _ => return Err(format!("has no use for: {mark} {}", text.es)),
        }
    }
    Ok(Piece {
        id: entry.id.into(),
        title: title.ok_or("has no title")?,
        about: Some(about.ok_or("doesn't say what it is")?),
        lines,
        own: false,
        yours: match entry.args[..] {
            [] => false,
            ["yours"] => true,
            _ => return Err("is neither \"yours\" nor nothing".into()),
        },
        rehearsals: 0,
        least_help: None,
        performed_at: None,
    })
}

/// The number of a piece of the player's own, if that is what this names.
pub fn own_number(id: &str) -> Option<i64> {
    id.strip_prefix(OWN)?.parse().ok()
}

fn own_id(number: i64) -> String {
    format!("{OWN}{number}")
}

/// All of them, the player's own first, with how far they have got with each.
pub fn list(conn: &Connection) -> Vec<Piece> {
    let own = conn
        .prepare("SELECT id, title, lines FROM pieces ORDER BY id DESC")
        .and_then(|mut stmt| {
            let rows = stmt.query_map([], |r| Ok(own_piece(r.get(0)?, r.get(1)?, &r.get::<_, String>(2)?)))?;
            rows.collect::<rusqlite::Result<Vec<_>>>()
        })
        .unwrap_or_default();
    own.into_iter().chain(ready_made().iter().cloned()).map(|piece| with_progress(conn, piece)).collect()
}

pub fn by_id(conn: &Connection, id: &str) -> Option<Piece> {
    let piece = match own_number(id) {
        Some(number) => conn
            .query_row("SELECT title, lines FROM pieces WHERE id = ?1", [number], |r| Ok(own_piece(number, r.get(0)?, &r.get::<_, String>(1)?)))
            .optional()
            .unwrap_or_default()?,
        None => ready_made().iter().find(|p| p.id == id)?.clone(),
    };
    Some(with_progress(conn, piece))
}

fn own_piece(number: i64, title: String, lines: &str) -> Piece {
    Piece {
        id: own_id(number),
        title: Bilingual { es: title, en: String::new() },
        about: None,
        lines: serde_json::from_str(lines).unwrap_or_default(),
        own: true,
        yours: false,
        rehearsals: 0,
        least_help: None,
        performed_at: None,
    }
}

fn with_progress(conn: &Connection, mut piece: Piece) -> Piece {
    let progress = |kind: &str| {
        conn.query_row(
            "SELECT COUNT(*), MAX(score), MAX(ts) FROM finished WHERE kind = ?1 AND id = ?2",
            [kind, &piece.id],
            |r| Ok((r.get::<_, i64>(0)?, r.get::<_, Option<f64>>(1)?, r.get::<_, Option<i64>>(2)?)),
        )
        .unwrap_or_default()
    };
    let (rehearsals, best, _) = progress(REHEARSED);
    let performed_at = progress(PERFORMED).2;
    piece.rehearsals = rehearsals;
    piece.least_help = best.map(|score| (score * (HELP_LEVELS - 1) as f64).round() as i64);
    piece.performed_at = performed_at;
    piece
}

/// A title and lines as they are kept: no space around them, no line without
/// Spanish. The error is for the player.
pub fn tidy(title: &str, lines: Vec<PieceLine>) -> Result<(String, Vec<PieceLine>), String> {
    let one_line = |s: &str| s.split_whitespace().collect::<Vec<_>>().join(" ");
    let both = |t: &Bilingual| Bilingual { es: one_line(&t.es), en: one_line(&t.en) };
    let title = one_line(title);
    let lines: Vec<PieceLine> = lines
        .iter()
        .map(|l| PieceLine { say: both(&l.say), act: l.act.as_ref().map(both).filter(|act| !act.es.is_empty()) })
        .filter(|l| !l.say.es.is_empty())
        .collect();
    if title.is_empty() {
        return Err("Ponle un título.".into());
    }
    if lines.is_empty() {
        return Err("Escribe al menos una frase.".into());
    }
    let long = |text: &str, most: usize| text.chars().count() > most;
    if long(&title, LONGEST_TITLE) {
        return Err(format!("El título es muy largo: caben {LONGEST_TITLE} letras."));
    }
    if lines.len() > MOST_LINES {
        return Err(format!("Son muchas frases: caben {MOST_LINES}."));
    }
    if let Some(line) = lines.iter().find(|l| long(&l.say.es, LONGEST_LINE) || long(&l.say.en, LONGEST_LINE)) {
        let start: String = line.say.es.chars().take(30).collect();
        return Err(format!("Esta frase es muy larga; mejor en dos: «{start}…»."));
    }
    Ok((title, lines))
}

/// Keeps a piece of the player's own, a new one or in place of number
/// `number`, and says what it goes by. `None` if that one is gone.
pub fn save(conn: &Connection, number: Option<i64>, title: &str, lines: &[PieceLine], now: i64) -> rusqlite::Result<Option<String>> {
    let lines = serde_json::to_string(lines).map_err(|e| rusqlite::Error::ToSqlConversionFailure(Box::new(e)))?;
    let Some(number) = number else {
        conn.execute("INSERT INTO pieces(ts, title, lines) VALUES (?1, ?2, ?3)", rusqlite::params![now, title, lines])?;
        return Ok(Some(own_id(conn.last_insert_rowid())));
    };
    let changed = conn.execute("UPDATE pieces SET title = ?2, lines = ?3 WHERE id = ?1", rusqlite::params![number, title, lines])?;
    Ok((changed > 0).then(|| own_id(number)))
}

pub fn delete(conn: &Connection, number: i64) -> rusqlite::Result<()> {
    conn.execute("DELETE FROM pieces WHERE id = ?1", [number]).map(|_| ())
}
