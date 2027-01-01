//! Backups: zip files holding a consistent snapshot of the user DB.
//!
//! The file name says what made it, and decides whether it is ever deleted:
//!   tilde-backup-*          "Exportar" in Settings; kept forever
//!   tilde-auto-*            after each session; see `prune` for which ones stay
//!   tilde-before-reset-*    taken before "Reiniciar progreso"; kept forever
//!   tilde-before-restore-*  taken before a restore; kept forever
//!   tilde-before-update-*   taken before a new Tilde changes the schema; kept forever
//!
//! Then it says when, in UTC, which one of this computer's it is, and which
//! computer that was: `tilde-auto-20270101-150400Z-000123-1a2b3c4d.zip`. The
//! folder may be a synced one that several computers put their backups in, so
//! only what is marked as this computer's is ever deleted, or recovered from
//! without asking. And it is the number that says which is the newest: a clock
//! may be wrong, or go back an hour. Until January 2027 there was only the
//! time, in the local time zone. Those are this computer's if they are in
//! Tilde's own folder; anywhere else nobody can tell.

use crate::device::{self, Device};
use rusqlite::backup::{Backup, StepResult};
use rusqlite::Connection;
use std::cmp::Reverse;
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use tilde_core::types::{BackupFolder, BackupInfo};

/// The automatic backups that stay: the newest ten; of the last seven days
/// that have any, the newest of each; and the same for eight weeks. Ten alone
/// can be one afternoon, and what went wrong may come to light a month later.
pub const KEEP_AUTO: usize = 10;
pub const KEEP_DAYS: usize = 7;
pub const KEEP_WEEKS: usize = 8;

const STAMP: &str = "%Y%m%d-%H%M%S";

/// What a backup's `meta.json` says it is. A Tilde that puts something else
/// in the zip counts on, and this one then refuses it.
const FORMAT: i64 = 1;

/// No progress comes near this: it is a limit for a file that was made to
/// fill the disk.
const BIGGEST: u64 = 512 * 1024 * 1024;

static SCRATCH: std::sync::atomic::AtomicUsize = std::sync::atomic::AtomicUsize::new(0);

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Manual,
    Auto,
    BeforeReset,
    BeforeRestore,
    BeforeUpdate,
}

/// What the name of a backup says, if Tilde gave it.
struct Stamp {
    /// Unix seconds.
    at: i64,
    /// Which one of its computer's it is, and the computer's id.
    mark: Option<(u64, String)>,
}

impl Kind {
    const ALL: [Kind; 5] = [Kind::Manual, Kind::Auto, Kind::BeforeReset, Kind::BeforeRestore, Kind::BeforeUpdate];

    fn id(self) -> &'static str {
        match self {
            Kind::Manual => "manual",
            Kind::Auto => "auto",
            Kind::BeforeReset => "before-reset",
            Kind::BeforeRestore => "before-restore",
            Kind::BeforeUpdate => "before-update",
        }
    }

    fn prefix(self) -> &'static str {
        match self {
            Kind::Manual => "tilde-backup-",
            Kind::Auto => "tilde-auto-",
            Kind::BeforeReset => "tilde-before-reset-",
            Kind::BeforeRestore => "tilde-before-restore-",
            Kind::BeforeUpdate => "tilde-before-update-",
        }
    }

    /// The kind and the stamp encoded in a backup's file name. No stamp if
    /// the file was renamed: "tilde-auto-… (1).zip".
    fn parse(name: &str) -> Option<(Kind, Option<Stamp>)> {
        let stem = name.strip_suffix(".zip")?;
        Kind::ALL
            .into_iter()
            .find_map(|k| stem.strip_prefix(k.prefix()).map(|rest| (k, Stamp::parse(rest))))
    }
}

impl Stamp {
    fn parse(s: &str) -> Option<Stamp> {
        use jiff::tz::TimeZone;
        let (time, mark) = match s.split_once("Z-") {
            Some((time, mark)) => (time, Some(mark)),
            None => (s, None),
        };
        let (day, clock) = time.split_once('-')?;
        if !digits(day, Some(8)) || !digits(clock, Some(6)) {
            return None;
        }
        let mark = match mark {
            None => None,
            Some(mark) => {
                let (number, id) = mark.split_once('-')?;
                let hex = id.len() == 8 && id.bytes().all(|b| matches!(b, b'0'..=b'9' | b'a'..=b'f'));
                if !digits(number, None) || !hex {
                    return None;
                }
                Some((number.parse().ok()?, id.to_owned()))
            }
        };
        let zone = if mark.is_some() { TimeZone::UTC } else { TimeZone::system() };
        let at = jiff::civil::DateTime::strptime(STAMP, time).and_then(|t| t.to_zoned_datetime(zone)).ok()?;
        Some(Stamp { at: at.timestamp().as_second(), mark })
    }
}

fn file_name(kind: Kind, at: i64, number: u64, id: &str) -> String {
    let time = jiff::Timestamp::from_second(at).unwrap_or(jiff::Timestamp::UNIX_EPOCH).strftime(STAMP);
    format!("{}{time}Z-{number:06}-{id}.zip", kind.prefix())
}

// --- where backups go ------------------------------------------------------

pub fn default_folder(app_dir: &Path) -> PathBuf {
    app_dir.join("backups")
}

/// Where the player wants them.
pub fn folder(app_dir: &Path) -> PathBuf {
    Device::read(app_dir).chosen().unwrap_or_else(|| default_folder(app_dir))
}

/// Every folder that may hold backups of this computer's. They go to the
/// second when the first can't take them.
fn folders(app_dir: &Path, device: &Device) -> Vec<Folder> {
    let own = Folder { dir: default_folder(app_dir), own: true };
    device.chosen().map(|dir| Folder { dir, own: false }).into_iter().chain([own]).collect()
}

struct Folder {
    dir: PathBuf,
    /// Tilde's own, where no other computer puts anything.
    own: bool,
}

/// Points backups at `dir`, or back at the default folder for `None`. The
/// folder must be an absolute path we can create and write to.
pub fn set_folder(app_dir: &Path, dir: Option<&str>) -> Result<(), String> {
    let mut device = Device::read(app_dir);
    device.backup_dir = match dir.map(str::trim).filter(|d| !d.is_empty()) {
        None => None,
        Some(d) => {
            let path = PathBuf::from(d);
            if !path.is_absolute() {
                return Err("Indica la ruta completa de la carpeta.".into());
            }
            // Only now, when the player has just said so: later a folder
            // that isn't there is a drive that isn't connected.
            std::fs::create_dir_all(&path)
                .map_err(|e| format!("No se pudo crear la carpeta: {e}"))?;
            let probe = path.join(WRITE_TEST);
            std::fs::write(&probe, b"ok")
                .map_err(|e| format!("No se puede escribir en esa carpeta: {e}"))?;
            let _ = std::fs::remove_file(&probe);
            let same = |a: &Path, b: &Path| a == b || matches!((a.canonicalize(), b.canonicalize()), (Ok(a), Ok(b)) if a == b);
            (!same(&path, &default_folder(app_dir))).then(|| d.to_owned())
        }
    };
    device.backup_dir_used = false;
    device.backup_dir_forgotten = false;
    device.save(app_dir).map_err(|e| format!("No se pudo recordar la carpeta: {e}"))
}

/// Why nothing can be written into the folder that was chosen, if Tilde can
/// tell before it tries. Left to itself it would make the folder anew, on the
/// disk the drive should be mounted over, and the player would think their
/// backups are on the drive.
fn unreachable(device: &Device) -> Option<String> {
    if device.backup_dir_forgotten {
        return Some("Tilde ya no sabe qué carpeta elegiste para las copias. Elígela otra vez.".into());
    }
    let dir = device.chosen()?;
    if !dir.is_dir() {
        return Some("No se encuentra la carpeta de copias. ¿Está conectado el disco?".into());
    }
    if device.backup_dir_used && !found(&Folder { dir, own: false }).iter().any(|b| b.is_from(&device.id)) {
        return Some("En la carpeta de copias ya no están las de este equipo. ¿Está conectado el disco? Si las has borrado tú, elige la carpeta otra vez.".into());
    }
    None
}

// --- which backups there are -----------------------------------------------

/// A file in a backup folder that has the name of a backup.
struct Found {
    path: PathBuf,
    name: String,
    kind: Kind,
    at: i64,
    size: u64,
    mark: Option<(u64, String)>,
    /// From before backups were marked, and in Tilde's own folder.
    old_own: bool,
}

impl Found {
    /// Certain: it says so, or no other computer writes there.
    fn is_from(&self, id: &str) -> bool {
        self.mark.as_ref().map_or(self.old_own, |(_, from)| from == id)
    }

    fn number(&self) -> u64 {
        self.mark.as_ref().map_or(0, |(number, _)| *number)
    }

    /// The order this computer's backups were made in, whatever the clock
    /// said. Those without a number are older than all that have one.
    fn age(&self) -> impl Ord {
        Reverse((self.number(), self.at, self.name.clone()))
    }

    fn info(&self) -> BackupInfo {
        BackupInfo {
            path: self.path.to_string_lossy().into_owned(),
            name: self.name.clone(),
            kind: self.kind.id().into(),
            created_at: self.at,
            size_bytes: i64::try_from(self.size).unwrap_or(i64::MAX),
            from: "unknown".into(),
            computer: None,
            words: None,
            damaged: false,
        }
    }
}

fn found(folder: &Folder) -> Vec<Found> {
    let Ok(entries) = std::fs::read_dir(&folder.dir) else {
        return Vec::new();
    };
    entries
        .filter_map(|e| e.ok())
        .filter_map(|e| {
            let name = e.file_name().to_string_lossy().into_owned();
            let (kind, stamp) = Kind::parse(&name)?;
            let meta = e.metadata().ok().filter(|m| m.is_file())?;
            let modified = || {
                let modified = meta.modified().ok()?;
                let secs = modified.duration_since(std::time::UNIX_EPOCH).ok()?.as_secs();
                i64::try_from(secs).ok()
            };
            Some(Found {
                path: e.path(),
                name,
                kind,
                at: stamp.as_ref().map(|s| s.at).or_else(modified).unwrap_or(0),
                size: meta.len(),
                old_own: folder.own && stamp.as_ref().is_some_and(|s| s.mark.is_none()),
                mark: stamp.and_then(|s| s.mark),
            })
        })
        .collect()
}

/// This computer's backups, from wherever they went, the newest first.
fn ours(app_dir: &Path, device: &Device) -> Vec<Found> {
    let mut all: Vec<Found> = folders(app_dir, device).iter().flat_map(found).filter(|b| b.is_from(&device.id)).collect();
    all.sort_by_key(Found::age);
    all
}

/// True if there was progress here before: this computer has made a backup,
/// whether or not it can be found, or there are some in Tilde's own folder,
/// whoever made them. Without `device.json` nobody can tell, but it is no
/// first start.
pub fn made_any(app_dir: &Path) -> bool {
    let device = Device::read(app_dir);
    let own = Folder { dir: default_folder(app_dir), own: true };
    device.backups > 0 || device.backup_dir_forgotten || !found(&own).is_empty() || !ours(app_dir, &device).is_empty()
}

/// True if there is any backup to choose from, from whatever computer.
pub fn any(app_dir: &Path) -> bool {
    folders(app_dir, &Device::read(app_dir)).iter().any(|folder| !found(folder).is_empty())
}

/// For Settings: the folder, and every backup the player can choose from.
pub fn describe(app_dir: &Path) -> BackupFolder {
    let device = Device::read(app_dir);
    let dir = folder(app_dir);
    if device.backup_dir.is_none() {
        // so "Mostrar" has something to open before the first backup exists
        let _ = std::fs::create_dir_all(&dir);
    }
    let mut backups: Vec<(u64, BackupInfo)> = Vec::new();
    for found in folders(app_dir, &device).iter().flat_map(found) {
        let meta = read_meta(&found.path).unwrap_or_default();
        let text = |key: &str| meta.get(key).and_then(|v| v.as_str()).map(String::from);
        // a renamed file says it only inside
        let from = found.mark.as_ref().map(|(_, id)| id.clone()).or_else(|| text("device"));
        let mut info = found.info();
        info.from = match from {
            Some(id) if id == device.id => "this",
            Some(_) => "other",
            None if found.old_own => "this",
            None => "unknown",
        }
        .into();
        info.computer = text("computer").filter(|_| info.from == "other");
        info.words = meta.get("words").and_then(|v| v.as_i64());
        info.damaged = meta.get("damaged").and_then(|v| v.as_bool()).unwrap_or(false);
        backups.push((found.number(), info));
    }
    backups.sort_by(|(a_number, a), (b_number, b)| {
        b.created_at.cmp(&a.created_at).then(b_number.cmp(a_number)).then(b.name.cmp(&a.name))
    });
    BackupFolder {
        is_default: device.backup_dir.is_none(),
        backups: backups.into_iter().map(|(_, info)| info).collect(),
        dir: dir.to_string_lossy().into_owned(),
        last_error: None,
        unreachable: unreachable(&device),
    }
}

/// `path`, if it is one of the backups that `describe` lists: on a server
/// anybody who can reach it may ask for any.
pub fn listed(app_dir: &Path, path: &Path) -> Option<PathBuf> {
    let path = path.canonicalize().ok()?;
    let found = folders(app_dir, &Device::read(app_dir)).iter().flat_map(found).any(|b| b.path.canonicalize().is_ok_and(|b| b == path));
    found.then_some(path)
}

fn read_meta(path: &Path) -> Option<serde_json::Value> {
    let mut zip = zip::ZipArchive::new(std::fs::File::open(path).ok()?).ok()?;
    let meta = zip.by_name("meta.json").ok()?;
    serde_json::from_reader(meta.take(64 * 1024)).ok()
}

/// What the progress in this computer's newest backup looked like (see
/// `mark`). Empty if there is none to say.
pub fn newest_mark(app_dir: &Path) -> String {
    ours(app_dir, &Device::read(app_dir))
        .first()
        .and_then(|newest| read_meta(&newest.path)?.get("mark")?.as_str().map(String::from))
        .unwrap_or_default()
}

// --- writing ---------------------------------------------------------------

/// The progress, copied out of the database and on its way to a folder.
/// Apart, because the copy needs the database to itself for a moment, and the
/// folder may be on a drive that takes a minute.
pub struct Copy {
    kind: Kind,
    at: i64,
    db: Vec<u8>,
    meta: serde_json::Value,
}

/// A backup that was written.
#[derive(Debug)]
pub struct Written {
    pub path: PathBuf,
    /// Why it isn't in the folder that was chosen but in Tilde's own.
    pub trouble: Option<String>,
}

/// Something in the progress that would be missed. Not the settings, nor the
/// badges, which everything that earns one leaves a row for elsewhere.
pub fn anything_in(user: &Connection) -> bool {
    crate::db::TABLES.iter().filter(|(name, _)| !matches!(*name, "settings" | "badges")).any(|(name, _)| {
        // a table that can't be read isn't an empty one
        user.query_row(&format!("SELECT EXISTS(SELECT 1 FROM {name})"), [], |r| r.get(0)).unwrap_or(true)
    })
}

/// Changes whenever something is learned or done: how many rows each table
/// has, and its last one. Two backups with the same mark hold the same.
pub fn mark(user: &Connection) -> String {
    let of = |name: &str| {
        user.query_row(&format!("SELECT COUNT(*) || '/' || COALESCE(MAX(rowid), 0) FROM {name}"), [], |r| r.get::<_, String>(0))
            .unwrap_or_default()
    };
    crate::db::TABLES.iter().map(|(name, _)| of(name)).collect::<Vec<_>>().join(" ")
}

/// Takes a snapshot of `user`.
pub fn copy(user: &Connection, kind: Kind) -> Result<Copy, String> {
    // The copy is made next to the live DB (not in the backup folder, which
    // may be watched by a sync tool).
    let scratch = user
        .path()
        .filter(|p| !p.is_empty())
        .and_then(|p| Path::new(p).parent().map(Path::to_path_buf))
        .unwrap_or_else(std::env::temp_dir)
        .join(format!(
            "{SNAPSHOT_PREFIX}{}-{}.db",
            std::process::id(),
            SCRATCH.fetch_add(1, std::sync::atomic::Ordering::Relaxed)
        ));
    remove_db_files(&scratch, &DB_FILES);
    let copied = snapshot(user, &scratch, kind)
        .map_err(|e| copy_error(&e))
        .and_then(|damaged| {
            let bytes = std::fs::read(&scratch).map_err(|e| format!("No se pudo leer la copia: {e}"))?;
            Ok((bytes, damaged))
        });
    remove_db_files(&scratch, &DB_FILES);
    let (db, damaged) = copied?;

    let at = crate::deck::now() as i64;
    let mut meta = serde_json::json!({
        "app": "tilde",
        "format": FORMAT,
        "kind": kind.id(),
        "schema": crate::db::schema_version(user).unwrap_or(0),
        "exported_at": jiff::Timestamp::from_second(at).unwrap_or(jiff::Timestamp::UNIX_EPOCH).to_string(),
        "computer": device::name(),
    });
    if damaged {
        meta["damaged"] = true.into();
    } else {
        meta["mark"] = mark(user).into();
        if let Ok(words) = user.query_row("SELECT COUNT(*) FROM cards", [], |r| r.get::<_, i64>(0)) {
            meta["words"] = words.into();
        }
    }
    Ok(Copy { kind, at, db, meta })
}

/// Writes the copy as a zip where backups go. If the folder that was chosen
/// won't have it, into Tilde's own: a drive that isn't connected is no reason
/// to be without a backup. An automatic one then prunes that folder.
///
/// One at a time (`Keeper`): each takes the next number.
pub fn put(copy: &Copy, app_dir: &Path) -> Result<Written, String> {
    let mut device = Device::read(app_dir);
    let new = device.id.is_empty();
    device.needs_id();
    // What is in the folders counts too, in case `device.json` is an old one
    // that was put back.
    device.backups = ours(app_dir, &device).first().map_or(0, Found::number).max(device.backups) + 1;
    if let Err(e) = device.save(app_dir) {
        // Without it on disk, the id is another one at the next start, and
        // this backup would pass for another computer's.
        if new {
            return Err(format!("No se pudo escribir la copia: {e}"));
        }
        eprintln!("could not save {}: {e}", device::FILE);
    }

    let mut trouble = unreachable(&device);
    for folder in folders(app_dir, &device) {
        if !folder.own && trouble.is_some() {
            continue;
        }
        if folder.own {
            if let Err(e) = std::fs::create_dir_all(&folder.dir) {
                return Err(trouble.unwrap_or_else(|| format!("No se pudo crear la carpeta de copias: {e}")));
            }
        }
        match write_zip(copy, &folder.dir, device.backups, &device.id) {
            Ok(path) => {
                if !folder.own && !device.backup_dir_used {
                    device.backup_dir_used = true;
                    if let Err(e) = device.save(app_dir) {
                        eprintln!("could not save {}: {e}", device::FILE);
                    }
                }
                if copy.kind == Kind::Auto {
                    prune(&folder, &device.id);
                }
                return Ok(Written { path, trouble });
            }
            Err(e) if folder.own => return Err(trouble.unwrap_or(e)),
            Err(e) => trouble = Some(e),
        }
    }
    unreachable!("the last folder is Tilde's own")
}

/// Snapshots `user` and writes it where backups go, all in one.
pub fn write(user: &Connection, app_dir: &Path, kind: Kind) -> Result<Written, String> {
    put(&copy(user, kind)?, app_dir)
}

fn write_zip(copy: &Copy, dir: &Path, number: u64, id: &str) -> Result<PathBuf, String> {
    let name = file_name(copy.kind, copy.at, number, id);
    let out = dir.join(&name);
    let mut meta = copy.meta.clone();
    meta["device"] = id.into();
    meta["number"] = number.into();
    // Written under a temporary name and renamed, so a sync tool never picks
    // up a half-written zip.
    let part = dir.join(format!(".{name}{PART}"));
    let zipped = (|| -> Result<(), String> {
        let file = std::fs::File::create(&part).map_err(|e| e.to_string())?;
        let mut zip = zip::ZipWriter::new(file);
        let opts = zip::write::SimpleFileOptions::default();
        zip.start_file("meta.json", opts).map_err(|e| e.to_string())?;
        zip.write_all(meta.to_string().as_bytes()).map_err(|e| e.to_string())?;
        zip.start_file("user.db", opts).map_err(|e| e.to_string())?;
        zip.write_all(&copy.db).map_err(|e| e.to_string())?;
        let file = zip.finish().map_err(|e| e.to_string())?;
        file.sync_all().map_err(|e| e.to_string())?;
        std::fs::rename(&part, &out).map_err(|e| e.to_string())
    })();
    if let Err(e) = zipped {
        let _ = std::fs::remove_file(&part);
        return Err(format!("No se pudo escribir la copia: {e}"));
    }
    device::sync_folder_of(&out);
    Ok(out)
}

/// The copy of the progress that is kept for good before a new Tilde changes
/// its schema: an older one can't open the file after that.
pub fn before_update(user: &Connection, app_dir: &Path) -> Result<PathBuf, String> {
    write(user, app_dir, Kind::BeforeUpdate)
        .map(|written| written.path)
        .map_err(|e| format!("Antes de actualizar tu progreso hay que guardar una copia, y no se ha podido. Tu progreso sigue como estaba. {e}"))
}

/// What to tell the player when their progress couldn't be copied for a
/// backup. Not `db::user_error`, which says the progress wasn't saved: here
/// it was, and only the copy of it failed.
fn copy_error(e: &rusqlite::Error) -> String {
    use crate::db::Failure;
    match crate::db::failure(e) {
        Failure::Damaged => "Tu progreso está dañado y no se puede copiar. Cierra y vuelve a abrir Tilde: lo apartará sin borrar nada y recuperará tu última copia.".into(),
        Failure::Busy => crate::db::user_error(e),
        Failure::DiskFull => "No queda espacio en el disco para hacer la copia.".into(),
        Failure::Other => format!("No se pudo copiar tu progreso: {e}"),
    }
}

/// Copies `user` into the file `scratch`. True if it is a raw copy of a
/// damaged database rather than a clean one.
fn snapshot(user: &Connection, scratch: &Path, kind: Kind) -> rusqlite::Result<bool> {
    // VACUUM INTO gives a consistent copy without blocking writers. It reads
    // every row to do it, so it also refuses a damaged database...
    let damage = match user.execute("VACUUM INTO ?1", [scratch.to_string_lossy().as_ref()]) {
        Ok(_) => return Ok(false),
        Err(e) if kind == Kind::BeforeRestore && crate::db::is_damage(&e) => e,
        Err(e) => return Err(e),
    };
    // ...which is right for every backup but the one taken before a restore:
    // that restore is how the player gets out of a damaged database, and
    // what's being replaced must still be kept. So copy it page by page, bad
    // pages and all. Never for the other kinds: a damaged "auto" would push a
    // good one out of those that are kept.
    eprintln!("the progress being replaced is damaged ({damage}); keeping a raw copy of it");
    remove_db_files(scratch, &DB_FILES);
    let mut raw = Connection::open(scratch)?;
    all_pages(&Backup::new(user, &mut raw)?)?;
    Ok(true)
}

/// Runs a backup-API copy to the end in one step. One step is one write
/// transaction on the destination, so the copy lands whole or not at all.
fn all_pages(copy: &Backup) -> rusqlite::Result<()> {
    match copy.step(-1)? {
        StepResult::Done => Ok(()),
        // the destination's busy timeout has already run out by now
        _ => Err(rusqlite::Error::SqliteFailure(
            rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_BUSY),
            None,
        )),
    }
}

/// Deletes this computer's automatic backups in the folder, except the ones
/// that stay (see `KEEP_AUTO`). The one just written is the newest, so it does.
fn prune(folder: &Folder, id: &str) {
    let mut autos: Vec<Found> = found(folder).into_iter().filter(|b| b.kind == Kind::Auto && b.is_from(id)).collect();
    autos.sort_by_key(Found::age);
    // the first of a day or a week to come by is its newest
    let first_of = |seen: &mut Vec<i64>, which: i64, most: usize| {
        let first = seen.len() < most && !seen.contains(&which);
        if first {
            seen.push(which);
        }
        first
    };
    let (mut days, mut weeks) = (Vec::new(), Vec::new());
    for (i, backup) in autos.iter().enumerate() {
        let day = backup.at.div_euclid(86_400);
        let daily = first_of(&mut days, day, KEEP_DAYS);
        // the first of January 1970 was a Thursday
        let weekly = first_of(&mut weeks, (day + 3).div_euclid(7), KEEP_WEEKS);
        if i >= KEEP_AUTO && !daily && !weekly {
            let _ = std::fs::remove_file(&backup.path);
        }
    }
}

// --- restoring -------------------------------------------------------------

/// Why a backup couldn't be made into a progress file.
#[derive(Debug)]
pub enum Fault {
    /// The backup is no good. Another one may be.
    Backup(String),
    /// Nothing wrong with the backup: the disk is full, or won't write.
    Disk(String),
}

impl From<Fault> for String {
    fn from(fault: Fault) -> String {
        match fault {
            Fault::Backup(e) | Fault::Disk(e) => e,
        }
    }
}

const NO_ROOM: &str = "No queda espacio en el disco para preparar la copia.";

fn damaged(e: impl std::fmt::Display) -> Fault {
    Fault::Backup(format!("La copia está dañada: {e}"))
}

fn disk(e: std::io::Error) -> Fault {
    Fault::Disk(match e.kind() {
        std::io::ErrorKind::StorageFull | std::io::ErrorKind::QuotaExceeded => NO_ROOM.into(),
        _ => format!("No se pudo preparar la copia: {e}"),
    })
}

fn sqlite(e: rusqlite::Error) -> Fault {
    use rusqlite::ErrorCode::{CannotOpen, DiskFull, PermissionDenied, ReadOnly, SystemIoFailure};
    match e.sqlite_error_code() {
        Some(DiskFull) => Fault::Disk(NO_ROOM.into()),
        Some(CannotOpen | PermissionDenied | ReadOnly | SystemIoFailure) => Fault::Disk(format!("No se pudo preparar la copia: {e}")),
        _ => damaged(e),
    }
}

/// A database file and what SQLite may leave beside it.
const DB_FILES: [&str; 4] = ["", "-wal", "-shm", "-journal"];

fn remove_db_files(path: &Path, suffixes: &[&str]) {
    for suffix in suffixes {
        let mut p = path.as_os_str().to_owned();
        p.push(suffix);
        let _ = std::fs::remove_file(PathBuf::from(p));
    }
}

/// Where a backup is unpacked and checked before it replaces `live_path`.
fn staged_path(live_path: &Path) -> PathBuf {
    let mut staged = live_path.as_os_str().to_owned();
    staged.push(STAGED_SUFFIX);
    PathBuf::from(staged)
}

/// Writes the database in a backup to `dest`. The backup is a zip, or that
/// database by itself, as somebody has it who copied Tilde's folder.
fn extract(bytes: &[u8], dest: &Path, most: u64) -> Result<(), Fault> {
    let not_a_backup = || Fault::Backup("Este archivo no es una copia de seguridad de Tilde.".into());
    if bytes.starts_with(b"SQLite format 3\0") {
        return write_out(bytes, dest, most);
    }
    let mut zip = zip::ZipArchive::new(std::io::Cursor::new(bytes)).map_err(|_| not_a_backup())?;
    // Somebody who unpacked it and packed it again has it all in a folder, and
    // on a Mac with a shadow of every file in another.
    let inside: String = zip
        .file_names()
        .filter_map(|name| name.ok())
        .filter(|name| !name.starts_with("__MACOSX/"))
        .find_map(|name| name.strip_suffix("meta.json").filter(|at| at.is_empty() || at.ends_with('/')).map(String::from))
        .ok_or_else(not_a_backup)?;
    let meta: serde_json::Value = {
        let f = zip.by_name(&format!("{inside}meta.json")).map_err(|_| not_a_backup())?;
        serde_json::from_reader(f.take(64 * 1024)).map_err(|_| not_a_backup())?
    };
    if meta.get("app").and_then(|v| v.as_str()) != Some("tilde") {
        return Err(not_a_backup());
    }
    if meta.get("format").and_then(|v| v.as_i64()).is_some_and(|format| format > FORMAT) {
        return Err(Fault::Backup("Esta copia la hizo una versión más nueva de Tilde. Actualiza Tilde para abrirla.".into()));
    }
    let f = zip
        .by_name(&format!("{inside}user.db"))
        .map_err(|_| Fault::Backup("La copia no contiene ningún progreso (falta user.db).".into()))?;
    write_out(f, dest, most)
}

fn write_out(mut from: impl Read, dest: &Path, most: u64) -> Result<(), Fault> {
    let mut out = std::fs::File::create(dest).map_err(disk)?;
    let mut buffer = vec![0; 64 * 1024];
    let mut total = 0;
    loop {
        let n = from.read(&mut buffer).map_err(damaged)?;
        if n == 0 {
            return Ok(());
        }
        total += n as u64;
        if total > most {
            return Err(Fault::Backup("La copia es demasiado grande para ser de Tilde.".into()));
        }
        out.write_all(&buffer[..n]).map_err(disk)?;
    }
}

/// Extracts a backup's user.db to `dest` and checks it is a Tilde progress DB
/// this version can open, migrating it to the current schema.
pub fn unpack(bytes: &[u8], dest: &Path) -> Result<(), Fault> {
    extract(bytes, dest, BIGGEST)?;
    let mut conn = Connection::open(dest).map_err(sqlite)?;
    // Back to a rollback journal, so the file stands alone.
    conn.query_row("PRAGMA journal_mode=DELETE", [], |_| Ok(())).map_err(sqlite)?;
    let integrity: String = conn.query_row("PRAGMA integrity_check", [], |r| r.get(0)).map_err(sqlite)?;
    if integrity != "ok" {
        return Err(damaged(integrity));
    }
    let version = crate::db::version(&conn).map_err(sqlite)?;
    if version < 0 {
        return Err(damaged(format!("esquema {version}")));
    }
    // Before it is migrated, which would give any database at all the tables.
    for table in crate::db::tables_at(version) {
        let exists: bool = conn
            .query_row(
                "SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table' AND name = ?1)",
                [table],
                |r| r.get(0),
            )
            .map_err(sqlite)?;
        if !exists {
            return Err(Fault::Backup(format!("La copia está incompleta (falta la tabla {table}).")));
        }
    }
    // Tilde has neither. In a file from who knows where, one could go off at
    // any answer.
    for (kind, name) in crate::db::parts(&conn).map_err(sqlite)? {
        if matches!(kind.as_str(), "trigger" | "view") {
            conn.execute_batch(&format!("DROP {kind} \"{}\"", name.replace('"', "\"\""))).map_err(sqlite)?;
        }
    }
    crate::db::migrate(&mut conn).map_err(|e| match e {
        crate::db::NotMigrated::Newer(_) => Fault::Backup(e.into()),
        crate::db::NotMigrated::Failed(e) => sqlite(e),
    })?;
    match crate::db::missing(&conn).map_err(sqlite)? {
        Some(part) => Err(Fault::Backup(format!("La copia está incompleta (falta {part})."))),
        None => Ok(()),
    }
}

/// Unpacks and checks a backup into `staged`, ready for `copy_into(live, ..)`.
fn stage(bytes: &[u8], staged: &Path, live: &Connection) -> Result<(), Fault> {
    unpack(bytes, staged)?;
    // The copy can't change the page size of a database in WAL mode, as the
    // live one is, so the staged file takes the live one's size first. (A
    // backup made on another build of SQLite may have another.)
    let fit = (|| -> rusqlite::Result<()> {
        let page_size = |c: &Connection| c.query_row("PRAGMA page_size", [], |r| r.get::<_, i64>(0));
        let conn = Connection::open(staged)?;
        let wanted = page_size(live)?;
        if page_size(&conn)? != wanted {
            conn.execute_batch(&format!("PRAGMA page_size = {wanted}; VACUUM;"))?;
        }
        Ok(())
    })();
    fit.map_err(sqlite)
}

/// Replaces everything in `live` with the staged database, through SQLite's
/// backup API rather than by swapping files: the connection stays the same
/// one, and so does the file, so any other process that has it open (a second
/// Tilde that slipped past the instance lock) sees the restored progress too
/// instead of writing into a file that is no longer there. All or nothing.
fn copy_into(live: &mut Connection, staged: &Path) -> Result<(), String> {
    let copied = (|| {
        let from = Connection::open_with_flags(staged, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)?;
        let copy = Backup::new(&from, live)?;
        all_pages(&copy)
    })();
    copied.map_err(|e| crate::db::user_error(&e))?;
    // Only so the WAL doesn't stay as big as the whole database.
    let _ = live.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(()));
    Ok(())
}

/// Replaces the live progress DB with the one in `bytes`.
///
/// Nothing about the current progress changes until the backup has been fully
/// checked and a safety copy of the current state written where backups go;
/// on any error the live DB is exactly as it was, and no safety copy stays
/// behind. Returns the safety copy, which there is none of if there was
/// nothing to lose.
pub fn restore(
    live: &mut Connection,
    live_path: &Path,
    bytes: &[u8],
    app_dir: &Path,
) -> Result<Option<Written>, String> {
    let staged = staged_path(live_path);
    remove_db_files(&staged, &DB_FILES);

    let result = (|| {
        stage(bytes, &staged, live)?;
        let safety = anything_in(live).then(|| write(live, app_dir, Kind::BeforeRestore)).transpose().map_err(|e| {
            format!("No se pudo guardar una copia del progreso actual antes de restaurar: {e}")
        })?;
        if let Err(e) = copy_into(live, &staged) {
            // Nothing was replaced: the copy holds what is still live, and
            // isn't "from before a restore". Kept, it would be the newest
            // backup, the one `recover` stops at.
            if let Some(safety) = safety {
                let _ = std::fs::remove_file(&safety.path);
            }
            return Err(e);
        }
        Ok(safety)
    })();
    remove_db_files(&staged, &DB_FILES);
    result
}

/// For startup, when the progress file is damaged or gone: makes one of this
/// computer's newest backup that can be read, at `staged`, which the caller
/// then puts in its place. Says which one it was, or none if there is none to
/// take without asking.
///
/// An error is the disk's: then no backup could be unpacked, and that there
/// is one is no reason to start with nothing.
pub fn recover(app_dir: &Path, staged: &Path) -> Result<Option<BackupInfo>, String> {
    for backup in ours(app_dir, &Device::read(app_dir)) {
        // The last thing the player did was reset, or restore some other
        // copy, on purpose. An older automatic backup would undo that, and
        // the choice is theirs to make in Settings.
        if matches!(backup.kind, Kind::BeforeReset | Kind::BeforeRestore) {
            return Ok(None);
        }
        remove_db_files(staged, &DB_FILES);
        let unpacked = std::fs::read(&backup.path).map_err(damaged).and_then(|bytes| unpack(&bytes, staged)).and_then(|()| {
            std::fs::File::options().write(true).open(staged).and_then(|file| file.sync_all()).map_err(disk)
        });
        match unpacked {
            Ok(()) => return Ok(Some(backup.info())),
            Err(Fault::Backup(e)) => eprintln!("could not recover {}: {e}", backup.name),
            Err(Fault::Disk(e)) => {
                remove_db_files(staged, &DB_FILES);
                return Err(e);
            }
        }
    }
    remove_db_files(staged, &DB_FILES);
    Ok(None)
}

/// Where `recover` may put what it makes for this progress file.
pub fn recovered_path(live_path: &Path) -> PathBuf {
    staged_path(live_path)
}

// --- cleaning up -----------------------------------------------------------

const SNAPSHOT_PREFIX: &str = ".tilde-snapshot-";
const STAGED_SUFFIX: &str = ".restore";
const WRITE_TEST: &str = ".tilde-write-test";
const PART: &str = ".part";

fn digits(s: &str, n: Option<usize>) -> bool {
    !s.is_empty() && n.is_none_or(|n| s.len() == n) && s.bytes().all(|b| b.is_ascii_digit())
}

/// True for the temporary files Tilde makes next to the progress DB: a
/// snapshot being taken, a backup staged for a restore, a small file being
/// saved. The database itself, and one set aside as damaged, never match.
fn is_temp_in_app_dir(name: &str) -> bool {
    if name.strip_suffix(".tmp").is_some_and(|name| [device::FILE, crate::recovery::NOTICE].contains(&name)) {
        return true;
    }
    let db_file = |rest: &str| DB_FILES.contains(&rest);
    if let Some(rest) = name.strip_prefix(crate::db::FILE_NAME).and_then(|r| r.strip_prefix(STAGED_SUFFIX)) {
        return db_file(rest);
    }
    name.strip_prefix(SNAPSHOT_PREFIX)
        .and_then(|rest| rest.split_once(".db"))
        .is_some_and(|(ids, rest)| {
            db_file(rest) && ids.split_once('-').is_some_and(|(pid, n)| digits(pid, None) && digits(n, None))
        })
}

/// True for what `put` and `set_folder` leave in the backup folder when
/// killed: a zip not yet renamed into place, the write probe. The folder may
/// be the player's own synced one, so nothing else in it is ours to touch,
/// nor what another computer is in the middle of.
fn is_temp_in_backup_dir(name: &str, id: &str) -> bool {
    if name == WRITE_TEST {
        return true;
    }
    name.strip_prefix('.')
        .and_then(|rest| rest.strip_suffix(PART))
        .and_then(Kind::parse)
        .and_then(|(_, stamp)| stamp)
        .is_some_and(|stamp| stamp.mark.is_none_or(|(_, from)| from == id))
}

/// Deletes the temporary files a killed run left behind: half-made wavs in
/// the audio cache, snapshots and staged restores next to the DB, unfinished
/// zips in the backup folders. Only plain files with exactly those names, and
/// only ones last written before `older_than`, so nothing a running command
/// is still using. Never anything else, and never into a subfolder.
pub fn sweep_stale(app_dir: &Path, cache_dir: &Path, older_than: std::time::SystemTime) {
    sweep(cache_dir, crate::tts::is_temp_name, older_than);
    sweep(app_dir, is_temp_in_app_dir, older_than);
    let device = Device::read(app_dir);
    for folder in folders(app_dir, &device) {
        sweep(&folder.dir, |name| is_temp_in_backup_dir(name, &device.id), older_than);
    }
}

fn sweep(dir: &Path, is_temp: impl Fn(&str) -> bool, older_than: std::time::SystemTime) {
    let Ok(entries) = std::fs::read_dir(dir) else {
        return;
    };
    for entry in entries.filter_map(|e| e.ok()) {
        if !entry.file_name().to_str().is_some_and(&is_temp) {
            continue;
        }
        // not a folder, and not a link to someone else's file
        let stale = std::fs::symlink_metadata(entry.path())
            .is_ok_and(|m| m.file_type().is_file() && m.modified().is_ok_and(|t| t < older_than));
        if stale {
            let _ = std::fs::remove_file(entry.path());
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tilde_backup_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    fn listed(app_dir: &Path) -> Vec<BackupInfo> {
        describe(app_dir).backups
    }

    /// A backup with nothing much in it, from that moment.
    fn copy_at(at: i64, kind: Kind) -> Copy {
        Copy { kind, at, db: b"not read in this test".to_vec(), meta: serde_json::json!({ "app": "tilde" }) }
    }

    #[test]
    fn a_name_says_when_which_and_whose() {
        let name = file_name(Kind::Auto, 1_798_815_840, 123, "1a2b3c4d");
        assert_eq!(name, "tilde-auto-20270101-150400Z-000123-1a2b3c4d.zip");
        let (kind, stamp) = Kind::parse(&name).unwrap();
        let stamp = stamp.unwrap();
        assert!(kind == Kind::Auto && stamp.at == 1_798_815_840 && stamp.mark == Some((123, "1a2b3c4d".into())));
        // a number that has outgrown its zeros
        let (_, stamp) = Kind::parse(&file_name(Kind::BeforeReset, 0, 12_345_678, "1a2b3c4d")).unwrap();
        assert_eq!(stamp.unwrap().mark.unwrap().0, 12_345_678);
        // from before
        let (kind, stamp) = Kind::parse("tilde-before-update-20260101-120000.zip").unwrap();
        assert!(kind == Kind::BeforeUpdate && stamp.unwrap().mark.is_none());
        // what a sync tool or a player made of one is nobody's for certain
        for renamed in [
            "tilde-auto-20260101-120000 (1).zip",
            "tilde-auto-20270101-150400Z-000123-1a2b3c4d (1).zip",
            "tilde-auto-20270101-150400Z-000123-1A2B3C4D.zip",
            "tilde-auto-20270101-150400Z-1a2b3c4d.zip",
            "tilde-auto-20271301-150400Z-000123-1a2b3c4d.zip",
            "tilde-auto-.zip",
        ] {
            assert!(Kind::parse(renamed).unwrap().1.is_none(), "{renamed}");
        }
        assert!(Kind::parse("tilde-auto-20270101-150400Z-000123-1a2b3c4d.zip.tmp").is_none());
        assert!(Kind::parse("holiday.zip").is_none());
    }

    /// Two sessions a day for a year: what is there when something turns out
    /// to have gone wrong yesterday, last week, or a month ago?
    #[test]
    fn a_year_of_backups_keeps_some_of_every_age_and_not_many() {
        const DAY: i64 = 86_400;
        let dir = temp_dir("year");
        let start = 1_798_815_840;
        for day in 0..365 {
            for session in 0..2 {
                let at = start + day * DAY + session * 3_600;
                let written = put(&copy_at(at, Kind::Auto), &dir).unwrap();
                assert!(written.path.exists(), "the one just written was pruned");
            }
            let ages: Vec<i64> = listed(&dir).iter().map(|b| (start + day * DAY + 3_600 - b.created_at) / DAY).collect();
            assert!(ages.len() <= KEEP_AUTO + KEEP_DAYS + KEEP_WEEKS, "{} on day {day}", ages.len());
            for (from, to) in [(0, 0), (1, 1), (4, 6), (7, 14), (28, 35), (42, 56)] {
                if day >= to {
                    assert!(ages.iter().any(|age| (from..=to).contains(age)), "none {from} to {to} days old on day {day}: {ages:?}");
                }
            }
        }
        // one afternoon of many sessions doesn't push them out
        for session in 0..40 {
            put(&copy_at(start + 365 * DAY + session * 600, Kind::Auto), &dir).unwrap();
        }
        assert!(listed(&dir).iter().any(|b| b.created_at < start + 320 * DAY));
    }

    #[test]
    fn nothing_but_this_computers_automatic_backups_is_ever_pruned() {
        let dir = temp_dir("prune");
        let sync = dir.join("Sync");
        set_folder(&dir, sync.to_str()).unwrap();
        put(&copy_at(1_000_000_000, Kind::Auto), &dir).unwrap();
        let id = Device::read(&dir).id;
        let other = if id == "0000000a" { "0000000b" } else { "0000000a" };
        let others: Vec<String> = (1..=40).map(|n| file_name(Kind::Auto, 900_000_000 + i64::from(n), n as u64, other)).collect();
        let mine: Vec<String> = [Kind::Manual, Kind::BeforeReset, Kind::BeforeRestore, Kind::BeforeUpdate]
            .into_iter()
            .map(|kind| file_name(kind, 900_000_000, 0, &id))
            .collect();
        let unknown = ["tilde-auto-20010101-120000.zip", "tilde-auto-20010101-120000 (1).zip", "notes.txt"].map(String::from);
        let renamed = [file_name(Kind::Auto, 900_000_000, 0, &id).replace(".zip", " (1).zip")];
        let all = || others.iter().chain(&mine).chain(&unknown).chain(&renamed);
        for name in all() {
            std::fs::write(sync.join(name), b"x").unwrap();
        }
        for n in 1..=100 {
            put(&copy_at(1_000_000_000 + n, Kind::Auto), &dir).unwrap();
        }
        for name in all() {
            assert!(sync.join(name).exists(), "{name} was deleted");
        }
        let of = |from: &str| listed(&dir).iter().filter(|b| b.kind == "auto" && b.from == from).count();
        assert_eq!((of("this"), of("other"), of("unknown")), (KEEP_AUTO, 40, 3));

        // in Tilde's own folder no other computer writes, so those from
        // before there were marks are its own, and make room like the rest
        set_folder(&dir, None).unwrap();
        let old: Vec<PathBuf> = (10..28).map(|d| default_folder(&dir).join(format!("tilde-auto-200110{d}-120000.zip"))).collect();
        let _ = std::fs::create_dir_all(default_folder(&dir));
        for file in &old {
            std::fs::write(file, b"x").unwrap();
        }
        put(&copy_at(1_004_300_000, Kind::Auto), &dir).unwrap();
        assert!(!old[0].exists() && old[17].exists());
    }

    #[test]
    fn a_clock_that_goes_back_hides_no_newer_backup() {
        const DAY: i64 = 86_400;
        let dir = temp_dir("clock");
        let now = 1_798_815_840;
        // a flat battery: this morning it was the year 2031 for a while
        put(&copy_at(now + 1_500 * DAY, Kind::Auto), &dir).unwrap();
        let mut last = PathBuf::new();
        for n in 0..60 {
            last = put(&copy_at(now + n * 3_600, Kind::Auto), &dir).unwrap().path;
            assert!(last.exists(), "number {n} was pruned at once");
        }
        let newest = ours(&dir, &Device::read(&dir)).remove(0);
        assert_eq!(newest.path, last);
        // an hour twice, in October, and the same second
        for _ in 0..2 {
            last = put(&copy_at(now, Kind::Auto), &dir).unwrap().path;
        }
        assert_eq!(ours(&dir, &Device::read(&dir)).remove(0).path, last);
    }

    #[test]
    fn stale_temp_files_are_swept_and_nothing_else() {
        let root = std::env::temp_dir().join(format!("tilde_sweep_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&root);
        let (app, cache, backups) = (root.join("app"), root.join("app").join("audio_cache"), root.join("Sync"));
        for dir in [&cache, &backups, &default_folder(&app)] {
            std::fs::create_dir_all(dir).unwrap();
        }
        set_folder(&app, backups.to_str()).unwrap();
        let mut device = Device::read(&app);
        device.id = "1a2b3c4d".into();
        device.save(&app).unwrap();
        let sha = "0123456789abcdef0123456789abcdef01234567";

        // what a killed run can leave behind
        let temporary = [
            cache.join(format!("{sha}.wav.4242-7.tmp")),
            app.join(".tilde-snapshot-4242-0.db"),
            app.join(".tilde-snapshot-4242-0.db-journal"),
            app.join(".tilde-snapshot-4242-0.db-wal"),
            app.join(".tilde-snapshot-4242-0.db-shm"),
            app.join("device.json.tmp"),
            app.join("notice.json.tmp"),
            app.join("tilde_user.db.restore"),
            app.join("tilde_user.db.restore-journal"),
            app.join("tilde_user.db.restore-wal"),
            app.join("tilde_user.db.restore-shm"),
            backups.join(".tilde-backup-20260101-000000.zip.part"),
            backups.join(".tilde-auto-20260101-000000.zip.part"),
            backups.join(".tilde-before-reset-20260101-000000.zip.part"),
            backups.join(".tilde-before-restore-20260101-000000.zip.part"),
            backups.join(".tilde-before-update-20260101-000000.zip.part"),
            backups.join(".tilde-auto-20270101-150400Z-000123-1a2b3c4d.zip.part"),
            default_folder(&app).join(".tilde-auto-20270101-150400Z-000124-1a2b3c4d.zip.part"),
            backups.join(".tilde-write-test"),
        ];
        // what must outlive any sweep, however old
        let precious = [
            app.join("tilde_user.db"),
            app.join("tilde_user.db-wal"),
            app.join("tilde_user.db.damaged-20260101-000000"),
            app.join("tilde_user.db.damaged-20260101-000000-wal"),
            app.join("tilde_user.db.restored"),
            app.join("notice.json"),
            app.join("tilde.lock"),
            app.join("notes.tmp"),
            app.join(".tilde-snapshot-4242-x.db"),
            app.join(".tilde-snapshot-4242-0.db.bak"),
            // right name, wrong folder
            app.join(".tilde-auto-20260101-000000.zip.part"),
            app.join(format!("{sha}.wav.4242-7.tmp")),
            cache.join(format!("{sha}.wav")),
            cache.join(format!("{sha}.wav.tmp")),
            cache.join("hola.wav.4242-7.tmp"),
            cache.join("notes.tmp"),
            cache.join("tilde_user.db.restore"),
            backups.join("tilde-auto-20260101-000000.zip"),
            backups.join("tilde-backup-20260101-000000.zip"),
            backups.join("tilde-auto-20270101-150400Z-000123-1a2b3c4d.zip"),
            // another computer may be writing it
            backups.join(".tilde-auto-20270101-150400Z-000123-0000000a.zip.part"),
            backups.join(".tilde-other.zip.part"),
            backups.join(".tilde-auto-2026-000000.zip.part"),
            backups.join(".tilde-auto-20260101-000000.zip.partial"),
            backups.join("device.json.tmp"),
            backups.join("notes.txt"),
        ];
        // a folder named like a temp file, with something in it
        let folders = [cache.join(format!("{sha}.wav.1-1.tmp")), app.join(".tilde-snapshot-1-1.db"), backups.join(".tilde-auto-20250101-000000.zip.part")];
        for file in temporary.iter().chain(&precious) {
            std::fs::write(file, b"x").unwrap();
        }
        for folder in &folders {
            std::fs::create_dir_all(folder).unwrap();
            std::fs::write(folder.join("inside.tmp"), b"x").unwrap();
        }

        let now = std::time::SystemTime::now();
        let hour_ago = now - std::time::Duration::from_secs(3600);
        // freshly written: a command may still be using them
        sweep_stale(&app, &cache, hour_ago);
        for file in temporary.iter().chain(&precious) {
            assert!(file.exists(), "{} was deleted while still fresh", file.display());
        }

        let two_hours_ago = now - std::time::Duration::from_secs(7200);
        for path in temporary.iter().chain(&precious) {
            std::fs::File::options().write(true).open(path).unwrap().set_modified(two_hours_ago).unwrap();
        }
        for folder in &folders {
            // where a folder can't be opened like this, it just stays "new"
            let _ = std::fs::File::open(folder).and_then(|f| f.set_modified(two_hours_ago));
        }
        sweep_stale(&app, &cache, hour_ago);
        for file in &temporary {
            assert!(!file.exists(), "{} was left behind", file.display());
        }
        for file in &precious {
            assert!(file.exists(), "{} was deleted", file.display());
        }
        for folder in &folders {
            assert!(folder.join("inside.tmp").exists(), "{} was deleted", folder.display());
        }
        // a folder that isn't there is not an error
        sweep_stale(&root.join("gone"), &root.join("gone"), now);
    }

    fn progress_with_cards(path: &Path, cards: i64) -> Connection {
        let conn = crate::db::open(path).unwrap();
        conn.execute(
            "WITH RECURSIVE n(i) AS (SELECT 1 UNION ALL SELECT i + 1 FROM n WHERE i < ?1)
             INSERT INTO cards(word_id, state) SELECT i, 2 FROM n WHERE ?1 > 0",
            [cards],
        )
        .unwrap();
        conn
    }

    fn cards(conn: &Connection) -> i64 {
        conn.query_row("SELECT COUNT(*) FROM cards", [], |r| r.get(0)).unwrap()
    }

    fn meta_of(zip_path: &Path) -> serde_json::Value {
        let mut zip = zip::ZipArchive::new(std::fs::File::open(zip_path).unwrap()).unwrap();
        serde_json::from_reader(zip.by_name("meta.json").unwrap()).unwrap()
    }

    #[test]
    fn only_the_copy_before_a_restore_may_hold_a_damaged_database() {
        let dir = std::env::temp_dir().join(format!("tilde_raw_copy_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("tilde_user.db");
        drop(progress_with_cards(&path, 20));
        crate::db::damage_page(&path, "cards");
        let live = crate::db::connect(&path).unwrap();

        for kind in [Kind::Auto, Kind::Manual, Kind::BeforeReset] {
            let err = write(&live, &dir, kind).expect_err("a damaged database was backed up as if it were good");
            assert!(err.starts_with("Tu progreso está dañado y no se puede copiar."), "{err}");
        }
        assert!(listed(&dir).is_empty());

        let raw = write(&live, &dir, Kind::BeforeRestore).unwrap().path;
        assert!(listed(&dir)[0].damaged);
        assert_eq!(meta_of(&raw)["damaged"], true);
        // every page of it, the bad one included
        let staged = dir.join("staged.db");
        let err: String = unpack(&std::fs::read(&raw).unwrap(), &staged).expect_err("the raw copy passed for a good backup").into();
        assert!(err.starts_with("La copia está dañada"), "{err}");
        // nothing temporary is left next to the database
        let left: Vec<String> = std::fs::read_dir(&dir)
            .unwrap()
            .map(|e| e.unwrap().file_name().to_string_lossy().into_owned())
            .filter(|n| n.starts_with(SNAPSHOT_PREFIX))
            .collect();
        assert!(left.is_empty(), "{left:?}");
    }

    #[test]
    fn a_backup_that_fails_is_not_reported_as_progress_that_was_not_saved() {
        use rusqlite::ffi::{SQLITE_BUSY, SQLITE_CORRUPT, SQLITE_FULL, SQLITE_IOERR};
        let message = |code| copy_error(&rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None));
        assert_eq!(message(SQLITE_FULL), "No queda espacio en el disco para hacer la copia.");
        assert!(message(SQLITE_CORRUPT).starts_with("Tu progreso está dañado y no se puede copiar."));
        assert!(message(SQLITE_BUSY).starts_with("Otro programa"));
        assert!(message(SQLITE_IOERR).starts_with("No se pudo copiar tu progreso: "));
        // the progress itself was saved all along; only `db::user_error` says otherwise
        for code in [SQLITE_FULL, SQLITE_CORRUPT, SQLITE_BUSY, SQLITE_IOERR] {
            assert!(!message(code).contains("guardar"), "{}", message(code));
        }
    }

    #[test]
    fn a_good_backup_is_not_marked_damaged() {
        let dir = std::env::temp_dir().join(format!("tilde_good_copy_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let live = progress_with_cards(&dir.join("tilde_user.db"), 3);
        let zip = write(&live, &dir, Kind::BeforeRestore).unwrap().path;
        assert!(meta_of(&zip).get("damaged").is_none());
        let info = listed(&dir).remove(0);
        assert!(!info.damaged && info.words == Some(3) && info.from == "this", "{info:?}");
    }

    #[test]
    fn a_restore_that_fails_leaves_the_progress_as_it_was() {
        let dir = std::env::temp_dir().join(format!("tilde_restore_busy_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("tilde_user.db");
        let mut live = progress_with_cards(&path, 5);
        let other = progress_with_cards(&dir.join("other.db"), 9);
        let zip = std::fs::read(write(&other, &dir, Kind::Manual).unwrap().path).unwrap();

        // another program is in the middle of a write to the live database
        let writer = crate::db::connect(&path).unwrap();
        writer.execute_batch("BEGIN IMMEDIATE; INSERT INTO settings(key, value) VALUES ('k', 'v');").unwrap();
        live.busy_timeout(std::time::Duration::from_millis(50)).unwrap();
        let err = restore(&mut live, &path, &zip, &dir).expect_err("restored over a database in use");
        assert!(err.contains("Otro programa"), "{err}");
        assert_eq!(cards(&live), 5);
        assert!(!staged_path(&path).exists());
        // Nothing was replaced, so no copy "from before a restore" is left:
        // it would be the newest backup, and the one startup recovery stops at.
        let kinds = |dir: &Path| -> Vec<String> { listed(dir).into_iter().map(|b| b.kind).collect() };
        assert_eq!(kinds(&dir), ["manual"]);
        let fresh = dir.join("fresh.db");
        assert!(recover(&dir, &fresh).unwrap().is_some(), "the failed restore got in the way of a recovery");

        writer.execute_batch("COMMIT").unwrap();
        restore(&mut live, &path, &zip, &dir).unwrap();
        assert_eq!(cards(&live), 9);
        assert_eq!(kinds(&dir), ["before-restore", "manual"]);
        // the other program sees the restored progress, in the same file
        assert_eq!(cards(&writer), 9);
        let mode: String = live.query_row("PRAGMA journal_mode", [], |r| r.get(0)).unwrap();
        assert_eq!(mode, "wal");
    }

    #[test]
    fn a_restore_replaces_a_much_larger_database_cleanly() {
        let dir = std::env::temp_dir().join(format!("tilde_restore_shrink_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        let path = dir.join("tilde_user.db");
        let small = progress_with_cards(&dir.join("small.db"), 2);
        small.execute("INSERT INTO settings(key, value) VALUES ('definition_lang', 'es')", []).unwrap();
        let zip = std::fs::read(write(&small, &dir, Kind::Manual).unwrap().path).unwrap();

        let mut live = progress_with_cards(&path, 20_000);
        live.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).unwrap();
        let size_before = std::fs::metadata(&path).unwrap().len();
        assert!(size_before > 500_000);
        restore(&mut live, &path, &zip, &dir).unwrap();
        assert_eq!(cards(&live), 2);
        assert_eq!(crate::db::get_setting(&live, "definition_lang").as_deref(), Some("es"));
        assert!(matches!(crate::db::check(&live), crate::db::Health::Ok));
        // still the connection it was: foreign keys on, writes land
        let foreign_keys: i64 = live.query_row("PRAGMA foreign_keys", [], |r| r.get(0)).unwrap();
        assert_eq!(foreign_keys, 1);
        live.execute("INSERT INTO cards(word_id) VALUES (99)", []).unwrap();
        drop(live);

        // and on disk, for whoever opens the file next
        assert!(std::fs::metadata(&path).unwrap().len() < size_before / 4);
        let Ok(crate::db::Found::Progress(reopened)) = crate::db::find(&path, &|_| panic!("a copy was asked for")) else {
            panic!("the restored database doesn't pass the startup check");
        };
        assert_eq!(cards(&reopened), 3);
        // the copy of what was replaced holds all of it
        let before = listed(&dir).into_iter().find(|b| b.kind == "before-restore").unwrap();
        let staged = dir.join("check.db");
        unpack(&std::fs::read(&before.path).unwrap(), &staged).unwrap();
        assert_eq!(cards(&Connection::open(&staged).unwrap()), 20_000);
    }

    /// A zip with these files in it.
    fn zip_of(files: &[(&str, &[u8])]) -> Vec<u8> {
        let mut zip = zip::ZipWriter::new(std::io::Cursor::new(Vec::new()));
        for (name, bytes) in files {
            zip.start_file(*name, zip::write::SimpleFileOptions::default()).unwrap();
            zip.write_all(bytes).unwrap();
        }
        zip.finish().unwrap().into_inner()
    }

    /// The bytes of a closed progress database with five cards, after `change`.
    fn progress_after(dir: &Path, change: &str) -> Vec<u8> {
        let path = dir.join("made.db");
        remove_db_files(&path, &DB_FILES);
        let conn = progress_with_cards(&path, 5);
        conn.query_row("PRAGMA journal_mode=DELETE", [], |_| Ok(())).unwrap();
        conn.execute_batch(change).unwrap();
        drop(conn);
        std::fs::read(path).unwrap()
    }

    const META: &[u8] = br#"{"app":"tilde","format":1}"#;

    #[test]
    fn a_backup_that_went_through_other_hands_still_restores() {
        let dir = temp_dir("hands");
        let db = progress_after(&dir, "CREATE TABLE of_a_later_tilde(x); ALTER TABLE cards ADD COLUMN y;");
        let dest = dir.join("dest.db");
        let nested = zip_of(&[
            ("__MACOSX/tilde-backup/._meta.json", b"a Mac's own"),
            ("__MACOSX/tilde-backup/meta.json", b"a Mac's own"),
            ("tilde-backup/meta.json", META),
            ("tilde-backup/user.db", &db),
        ]);
        for (what, bytes) in [("unzipped and zipped again", nested), ("the database by itself", db.clone())] {
            unpack(&bytes, &dest).unwrap_or_else(|e| panic!("{what}: {}", String::from(e)));
            assert_eq!(cards(&Connection::open(&dest).unwrap()), 5, "{what}");
        }
    }

    #[test]
    fn what_is_no_good_as_progress_is_refused_with_a_reason() {
        let dir = temp_dir("refused");
        let dest = dir.join("dest.db");
        let good = progress_after(&dir, "");
        let pack = |db: &[u8]| zip_of(&[("meta.json", META), ("user.db", db)]);
        for (why, bytes) in [
            ("versión más nueva de Tilde", zip_of(&[("meta.json", br#"{"app":"tilde","format":2}"#), ("user.db", &good)])),
            ("falta user.db", zip_of(&[("meta.json", META)])),
            ("no es una copia de seguridad", zip_of(&[("user.db", &good)])),
            ("no es una copia de seguridad", zip_of(&[("meta.json", br#"{"app":"other"}"#), ("user.db", &good)])),
            ("no es una copia de seguridad", b"hola".to_vec()),
            ("falta cards.due_ts", pack(&progress_after(&dir, "DROP INDEX idx_cards_due; ALTER TABLE cards DROP COLUMN due_ts; CREATE INDEX idx_cards_due ON cards(reps);"))),
            ("falta idx_own_text", pack(&progress_after(&dir, "DROP INDEX idx_own_text;"))),
            ("falta la tabla own", pack(&progress_after(&dir, "DROP TABLE own;"))),
            ("dañada", pack(&progress_after(&dir, "PRAGMA user_version = -3;"))),
            ("dañada", pack(&good[..good.len() / 2])),
        ] {
            match unpack(&bytes, &dest) {
                Err(Fault::Backup(e)) => assert!(e.contains(why), "{e}, not {why}"),
                other => panic!("{why}: {other:?}"),
            }
        }
        // a small zip that grows without end
        let zeros = zip_of(&[("meta.json", META), ("user.db", &vec![0; 3_000_000])]);
        assert!(zeros.len() < 10_000);
        match extract(&zeros, &dest, 1_000_000) {
            Err(Fault::Backup(e)) => assert!(e.contains("demasiado grande"), "{e}"),
            other => panic!("{other:?}"),
        }
        assert!(std::fs::metadata(&dest).unwrap().len() <= 1_000_000);
    }

    #[test]
    fn nothing_in_a_backup_runs_by_itself() {
        let dir = temp_dir("trigger");
        let db = progress_after(&dir, "
            CREATE TRIGGER \"a \"\"b\" AFTER INSERT ON cards BEGIN DELETE FROM reviews; END;
            CREATE VIEW looks AS SELECT * FROM cards;");
        let dest = dir.join("dest.db");
        unpack(&db, &dest).map_err(String::from).unwrap();
        let conn = Connection::open(&dest).unwrap();
        assert!(crate::db::parts(&conn).unwrap().iter().all(|(kind, _)| kind == "table" || kind == "index"));
    }

    #[test]
    fn a_disk_that_will_not_write_is_not_the_backups_fault() {
        let dir = temp_dir("disk");
        let zip = zip_of(&[("meta.json", META), ("user.db", &progress_after(&dir, ""))]);
        // a folder where the file should go: nothing can be written there
        let dest = dir.join("dest.db");
        std::fs::create_dir(&dest).unwrap();
        assert!(matches!(unpack(&zip, &dest), Err(Fault::Disk(_))));
        let full = |code| sqlite(rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None));
        assert!(matches!(full(rusqlite::ffi::SQLITE_FULL), Fault::Disk(e) if e == NO_ROOM));
        assert!(matches!(full(rusqlite::ffi::SQLITE_CORRUPT), Fault::Backup(_)));
        assert!(matches!(disk(std::io::ErrorKind::StorageFull.into()), Fault::Disk(e) if e == NO_ROOM));
    }

    #[test]
    fn the_mark_changes_with_what_is_learned_and_not_with_the_settings() {
        let conn = crate::db::in_memory();
        assert!(!anything_in(&conn));
        let before = mark(&conn);
        conn.execute_batch("INSERT INTO badges(id, earned_at) VALUES ('x', 1)").unwrap();
        assert!(!anything_in(&conn), "a badge alone is nothing to lose");
        conn.execute_batch("INSERT INTO reviews(word_id, ts, grade) VALUES (1, 1, 3)").unwrap();
        let after = mark(&conn);
        assert!(anything_in(&conn) && after != before);
        // one that took the place of another is a change as well
        conn.execute_batch("DELETE FROM reviews; INSERT INTO reviews(word_id, ts, grade) VALUES (1, 1, 3)").unwrap();
        assert_ne!(mark(&conn), after);
    }
}
