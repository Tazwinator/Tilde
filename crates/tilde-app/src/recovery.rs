//! Opening the player's progress when Tilde starts, also when it isn't there
//! or can't be read.
//!
//! A damaged file is moved aside, never deleted, and this computer's newest
//! backup takes its place straight away, not left for the player to restore
//! later: what they play on an empty one in between would have to be thrown
//! away. A file that is gone (or empty) is the same, if there are signs that
//! it was there (`backup::made_any`); otherwise it is a first start.
//!
//! The power can go at any moment of it. So `notice.json` says what is being
//! done before anything is moved, and the new file is made whole beside the
//! old one before it takes its name: whatever the next start finds, it can go
//! on. The same file then tells the player what happened, until they have
//! seen it.

use crate::{backup, db, deck, device, Locked};
use rusqlite::Connection;
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use std::sync::Mutex;
use tilde_core::types::Notice;

pub const NOTICE: &str = "notice.json";

#[derive(Debug, Clone, Serialize, Deserialize)]
struct Note {
    #[serde(flatten)]
    notice: Notice,
    /// The progress is where it should be again. Until then the next start
    /// has to go on from here.
    done: bool,
    /// The player's phone has been told.
    #[serde(default)]
    phoned: bool,
}

fn read(app_dir: &Path) -> Option<Note> {
    let bytes = std::fs::read(app_dir.join(NOTICE)).ok()?;
    serde_json::from_slice(&bytes).map_err(|e| eprintln!("could not read {NOTICE}: {e}")).ok()
}

fn save(app_dir: &Path, note: &Note) -> Result<(), String> {
    device::write_whole(&app_dir.join(NOTICE), &serde_json::to_vec_pretty(note).map_err(|e| e.to_string())?).map_err(|e| e.to_string())
}

/// What the player has to be told, until they have seen it.
pub fn notice(app_dir: &Path) -> Option<Notice> {
    read(app_dir).filter(|note| note.done).map(|note| note.notice)
}

/// Held while the file is changed once Tilde runs: the player may read the
/// notice just as their phone is told.
static CHANGING: Mutex<()> = Mutex::new(());

pub fn seen(app_dir: &Path) -> Result<(), String> {
    let _changing = CHANGING.locked();
    match std::fs::remove_file(app_dir.join(NOTICE)) {
        Err(e) if e.kind() != std::io::ErrorKind::NotFound => Err(format!("No se pudo guardar que ya has leído el aviso: {e}")),
        _ => Ok(()),
    }
}

/// The same, for whoever sends it to the player's phone.
pub fn to_phone(app_dir: &Path) -> Option<Notice> {
    read(app_dir).filter(|note| note.done && !note.phoned).map(|note| note.notice)
}

pub fn phoned(app_dir: &Path) {
    let _changing = CHANGING.locked();
    // gone by now, if the player has read it in Tilde
    if let Some(mut note) = read(app_dir) {
        note.phoned = true;
        if let Err(e) = save(app_dir, &note) {
            eprintln!("could not save {NOTICE}: {e}");
        }
    }
}

/// Opens the player's progress, and puts a backup in its place if it has to.
/// Before a new Tilde changes the schema, a copy of the progress as it was
/// goes to the backups, for good.
///
/// An error leaves everything as it is, for the next start: the file is from
/// a newer Tilde, the disk is full, nothing may be written there.
pub fn open_progress(app_dir: &Path) -> Result<Connection, String> {
    let path = app_dir.join(db::FILE_NAME);
    let started = read(app_dir).filter(|note| !note.done);
    let what = match db::find(&path, &|conn| backup::before_update(conn, app_dir))? {
        db::Found::Progress(conn) => {
            if let Some(note) = started {
                finish(app_dir, note);
            }
            return Ok(conn);
        }
        db::Found::Damaged => "damaged",
        db::Found::Nothing if started.is_none() && !backup::made_any(app_dir) => {
            // a first start
            return db::open(&path);
        }
        db::Found::Nothing => "missing",
    };

    // First a whole new file, beside the old one...
    let staged = backup::recovered_path(&path);
    let recovered = backup::recover(app_dir, &staged).map_err(|e| {
        format!("Tu progreso no se puede leer, y ahora mismo tampoco se puede recuperar tu última copia. No se ha borrado nada. {e}")
    })?;
    // ...then a word about what comes next...
    let note = match started {
        // The last start got as far as moving the old one.
        Some(note) if what == "missing" => Note { notice: Notice { recovered: recovered.as_ref().map(|b| b.created_at), ..note.notice }, ..note },
        _ => Note {
            notice: Notice {
                what: what.into(),
                at: deck::now() as i64,
                aside: (what == "damaged").then(|| aside(&path).to_string_lossy().into_owned()),
                recovered: recovered.as_ref().map(|b| b.created_at),
                others: backup::any(app_dir),
            },
            done: false,
            phoned: false,
        },
    };
    power()?;
    save(app_dir, &note).map_err(|e| format!("Tu progreso no se puede leer, y no se ha podido empezar a recuperarlo. No se ha borrado nada. {e}"))?;
    power()?;
    // ...and only then the old one goes, and the new one takes its name.
    let to = note.notice.aside.as_ref().map_or_else(|| aside(&path), PathBuf::from);
    move_aside(&path, &to).map_err(|e| format!("Tu progreso no se puede leer, y no se ha podido apartar. No se ha borrado nada. {e}"))?;
    power()?;
    if recovered.is_some() {
        std::fs::rename(&staged, &path).map_err(|e| format!("No se ha podido poner tu última copia en su sitio. {e}"))?;
        device::sync_folder_of(&path);
    }
    power()?;
    let conn = db::open(&path)?;
    power()?;
    finish(app_dir, note);
    Ok(conn)
}

/// Where the power may go: between any two of these, as far as a test is
/// concerned. Nothing when Tilde runs.
fn power() -> Result<(), String> {
    #[cfg(test)]
    {
        let left = POWER.get();
        POWER.set(left.saturating_sub(1));
        if left == 0 {
            return Err("the power is gone".into());
        }
    }
    Ok(())
}

#[cfg(test)]
thread_local! {
    /// How many more steps there is power for, on this thread.
    pub static POWER: std::cell::Cell<usize> = const { std::cell::Cell::new(usize::MAX) };
}

/// The progress is in its place, so the player can be told.
fn finish(app_dir: &Path, note: Note) {
    // It was never moved after all: it could be read again when Tilde next
    // tried. Nothing has happened, then.
    let moved = note.notice.aside.as_ref().is_none_or(|aside| Path::new(aside).exists());
    let saved = if moved { save(app_dir, &Note { done: true, ..note }) } else { seen(app_dir) };
    if let Err(e) = saved {
        eprintln!("could not save {NOTICE}: {e}");
    }
}

fn beside(path: &Path, suffix: &str) -> PathBuf {
    let mut name = path.as_os_str().to_owned();
    name.push(suffix);
    PathBuf::from(name)
}

/// A name for the damaged file that nothing has yet.
fn aside(path: &Path) -> PathBuf {
    let stamp = jiff::ZonedDateTime::now().strftime("%Y%m%d-%H%M%S").to_string();
    let names = std::iter::once(String::new()).chain((2..).map(|n| format!("-{n}")));
    names.map(|n| beside(path, &format!(".damaged-{stamp}{n}"))).find(|name| !name.exists()).expect("there is always another number")
}

/// Renames the database out of the way, with what SQLite left beside it: a
/// log that stays behind would be played into the new file. The database goes
/// first, so that if the power goes too, the next start sees it is gone and
/// comes back for the rest.
fn move_aside(path: &Path, to: &Path) -> std::io::Result<()> {
    for suffix in ["", "-wal", "-shm", "-journal"] {
        match std::fs::rename(beside(path, suffix), beside(to, suffix)) {
            Err(e) if e.kind() != std::io::ErrorKind::NotFound => return Err(e),
            _ => power().map_err(std::io::Error::other)?,
        }
    }
    device::sync_folder_of(path);
    Ok(())
}
