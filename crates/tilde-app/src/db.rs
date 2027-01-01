//! User progress database: schema, migrations, settings.

use rusqlite::Connection;

/// Schema changes, applied in order. A database's `PRAGMA user_version` is the
/// number of entries it has already run, so append new steps and never edit or
/// reorder old ones. Step 1 is the original schema; it uses IF NOT EXISTS
/// because databases from before versioning already have those tables.
const MIGRATIONS: &[&str] = &[
    "CREATE TABLE IF NOT EXISTS settings(key TEXT PRIMARY KEY, value TEXT NOT NULL);
     CREATE TABLE IF NOT EXISTS cards(
       word_id INTEGER PRIMARY KEY,
       stability REAL NOT NULL DEFAULT 0,
       difficulty REAL NOT NULL DEFAULT 5,
       due_ts REAL NOT NULL DEFAULT 0,
       last_review_ts REAL,
       reps INTEGER NOT NULL DEFAULT 0,
       lapses INTEGER NOT NULL DEFAULT 0,
       state INTEGER NOT NULL DEFAULT 0
     );
     CREATE INDEX IF NOT EXISTS idx_cards_due ON cards(due_ts);
     CREATE TABLE IF NOT EXISTS reviews(
       id INTEGER PRIMARY KEY AUTOINCREMENT,
       word_id INTEGER NOT NULL,
       ts INTEGER NOT NULL,
       grade INTEGER NOT NULL,
       delta_s REAL NOT NULL DEFAULT 0
     );
     CREATE TABLE IF NOT EXISTS round_log(
       id INTEGER PRIMARY KEY AUTOINCREMENT,
       ts INTEGER NOT NULL,
       session_id INTEGER NOT NULL,
       round_type TEXT NOT NULL,
       correct INTEGER NOT NULL
     );
     CREATE TABLE IF NOT EXISTS events(
       id INTEGER PRIMARY KEY AUTOINCREMENT,
       ts INTEGER NOT NULL,
       kind TEXT NOT NULL,
       xp INTEGER NOT NULL DEFAULT 0,
       duration_s INTEGER NOT NULL DEFAULT 0,
       meta TEXT
     );
     CREATE TABLE IF NOT EXISTS badges(
       id TEXT PRIMARY KEY,
       earned_at INTEGER NOT NULL
     );
     CREATE TABLE IF NOT EXISTS mined(
       id INTEGER PRIMARY KEY AUTOINCREMENT,
       es TEXT NOT NULL,
       en TEXT,
       source TEXT NOT NULL DEFAULT '',
       created_at INTEGER NOT NULL,
       in_deck INTEGER NOT NULL DEFAULT 0
     );
     CREATE TABLE IF NOT EXISTS mined_words(
       mined_id INTEGER NOT NULL REFERENCES mined(id),
       word_id INTEGER NOT NULL,
       PRIMARY KEY(mined_id, word_id)
     );",
    // "Termina tu primera sesión" used to be given by the placement quiz. A
    // player who did only that holds it without having played: take it back,
    // so that their first session awards it, and says so.
    "DELETE FROM badges WHERE id = 'first-session'
       AND NOT EXISTS (SELECT 1 FROM events WHERE kind IN ('session', 'sidecar'));",
    // Room for what is learned apart from words, all of it at once, so that
    // the features that will use it don't each change the file.
    //   items     what has review dates of its own: a noun's gender, a set
    //             phrase, a point of grammar, a tense. `key` is the word's
    //             id, or a text; never `phrases.id`, which every rebuild of
    //             the word database hands out anew.
    //   finished  lessons and stories got through, a row each time. `score`
    //             is the share answered right, 0 to 1, if anything was asked.
    //   disputed  questions the player found unfair.
    //   reviews.given  what was answered, to tell which words get mixed up.
    "CREATE TABLE items(
       kind TEXT NOT NULL,
       key TEXT NOT NULL,
       stability REAL NOT NULL DEFAULT 0,
       difficulty REAL NOT NULL DEFAULT 5,
       due_ts REAL NOT NULL DEFAULT 0,
       last_review_ts REAL,
       reps INTEGER NOT NULL DEFAULT 0,
       lapses INTEGER NOT NULL DEFAULT 0,
       state INTEGER NOT NULL DEFAULT 0,
       PRIMARY KEY(kind, key)
     );
     CREATE INDEX idx_items_due ON items(due_ts);
     CREATE TABLE finished(
       kind TEXT NOT NULL,
       id TEXT NOT NULL,
       ts INTEGER NOT NULL,
       score REAL
     );
     CREATE INDEX idx_finished ON finished(kind, id);
     CREATE TABLE disputed(
       id INTEGER PRIMARY KEY AUTOINCREMENT,
       ts INTEGER NOT NULL,
       reason TEXT NOT NULL,
       round_type TEXT NOT NULL,
       question TEXT NOT NULL,
       given TEXT
     );
     ALTER TABLE reviews ADD COLUMN given TEXT;",
    // Spanish away from the screen.
    //   said    what the player told Tilde they had said, a row each time,
    //           with its text: a later Tilde may word that mission in
    //           another way, or have dropped it.
    //   pieces  party pieces the player wrote. `lines` is JSON, a list of
    //           `PieceLine`: they are only ever read and written together.
    //           AUTOINCREMENT, because `finished` goes by the id, and a new
    //           piece must not take over what was done with a deleted one.
    "CREATE TABLE said(
       id INTEGER PRIMARY KEY AUTOINCREMENT,
       ts INTEGER NOT NULL,
       mission TEXT NOT NULL,
       es TEXT NOT NULL,
       en TEXT NOT NULL,
       how TEXT NOT NULL,
       note TEXT
     );
     CREATE TABLE pieces(
       id INTEGER PRIMARY KEY AUTOINCREMENT,
       ts INTEGER NOT NULL,
       title TEXT NOT NULL,
       lines TEXT NOT NULL
     );",
    // What the player heard somewhere and typed in: a word of the dictionary,
    // by its id, or a text of their own, with the meaning they gave it. When
    // to ask about it isn't kept here: a word has its row in `cards`, and a
    // text one in `items`, as the set phrases do. `added_ts` has parts of a
    // second, to compare with `last_review_ts`.
    "CREATE TABLE own(
       id INTEGER PRIMARY KEY AUTOINCREMENT,
       word_id INTEGER UNIQUE,
       es TEXT NOT NULL,
       en TEXT,
       added_ts REAL NOT NULL
     );
     CREATE UNIQUE INDEX idx_own_text ON own(es) WHERE word_id IS NULL;",
];

pub const SCHEMA_VERSION: i64 = MIGRATIONS.len() as i64;

/// Every table of a progress database, each with the schema version that
/// brought it. A table that refers to another comes after it.
pub const TABLES: &[(&str, i64)] = &[
    ("settings", 1),
    ("cards", 1),
    ("reviews", 1),
    ("round_log", 1),
    ("events", 1),
    ("badges", 1),
    ("mined", 1),
    ("mined_words", 1),
    ("items", 3),
    ("finished", 3),
    ("disputed", 3),
    ("said", 4),
    ("pieces", 4),
    ("own", 5),
];

/// The tables a database of this schema version must have: a restore refuses
/// one without them. Not all of `TABLES`, or no backup made before the newest
/// table could be restored. A file from before versioning says 0, and has
/// the tables of version 1.
pub fn tables_at(version: i64) -> impl Iterator<Item = &'static str> {
    TABLES.iter().filter(move |(_, since)| *since <= version.max(1)).map(|(name, _)| *name)
}

/// The progress database's file name inside the app data directory.
pub const FILE_NAME: &str = "tilde_user.db";

/// Opens the file and sets the connection up, without touching the schema.
pub fn connect(path: &std::path::Path) -> rusqlite::Result<Connection> {
    if let Some(parent) = path.parent() {
        let _ = std::fs::create_dir_all(parent);
    }
    let conn = Connection::open(path)?;
    conn.busy_timeout(std::time::Duration::from_secs(5))?;
    conn.execute_batch("PRAGMA journal_mode=WAL; PRAGMA foreign_keys=ON;")?;
    Ok(conn)
}

pub fn open(path: &std::path::Path) -> Result<Connection, String> {
    let mut conn = connect(path).map_err(|e| cannot_open(path, &e))?;
    migrate(&mut conn)?;
    can_write(&conn).map_err(|e| cannot_open(path, &e))?;
    Ok(conn)
}

/// What to tell the player when their progress can't be opened, and it isn't
/// damaged.
fn cannot_open(path: &std::path::Path, e: &rusqlite::Error) -> String {
    use rusqlite::ErrorCode::{CannotOpen, PermissionDenied, ReadOnly};
    match e.sqlite_error_code() {
        Some(CannotOpen | PermissionDenied | ReadOnly) => {
            format!("Tilde no puede abrir tu progreso o no puede escribir en él. Mira si tienes permiso para escribir en este archivo y en su carpeta: {}", path.display())
        }
        _ => user_error(e),
    }
}

/// Finds out now that nothing can be saved, and not when the first answer is
/// lost. That another program is writing is no reason not to start.
fn can_write(conn: &Connection) -> rusqlite::Result<()> {
    match conn.execute_batch("BEGIN IMMEDIATE; ROLLBACK") {
        Err(e) if !matches!(failure(&e), Failure::Busy) => Err(e),
        _ => Ok(()),
    }
}

/// Whether answers can be read and saved at this moment, for whoever watches
/// over a server.
pub fn works(conn: &Connection) -> rusqlite::Result<()> {
    for table in ["cards", "events"] {
        conn.query_row(&format!("SELECT COUNT(*) FROM (SELECT 1 FROM {table} LIMIT 1)"), [], |_| Ok(()))?;
    }
    can_write(conn)
}

pub enum Health {
    Ok,
    Damaged,
    /// The check itself couldn't run (the file is busy, the disk won't read).
    /// That proves nothing about the database.
    Unknown(String),
}

/// True for the errors SQLite gives when the file itself is broken.
pub fn is_damage(e: &rusqlite::Error) -> bool {
    use rusqlite::ErrorCode::{DatabaseCorrupt, NotADatabase};
    matches!(e.sqlite_error_code(), Some(DatabaseCorrupt | NotADatabase))
}

/// Reads every page of every table and index once (`quick_check`): a bad page
/// anywhere is found here rather than by the first write that lands on it.
pub fn check(conn: &Connection) -> Health {
    match conn.query_row("PRAGMA quick_check(1)", [], |r| r.get::<_, String>(0)) {
        Ok(result) if result == "ok" => Health::Ok,
        Ok(_) => Health::Damaged,
        Err(e) if is_damage(&e) => Health::Damaged,
        Err(e) => Health::Unknown(e.to_string()),
    }
}

/// What is where the progress should be.
#[derive(Debug)]
pub enum Found {
    /// Open, and with the schema of this Tilde.
    Progress(Connection),
    /// No file, or one without a single table in it: one that SQLite had
    /// only just made when it was stopped, or that a full disk emptied.
    Nothing,
    /// Not a database, or with a bad page anywhere.
    Damaged,
}

/// Opens the progress DB at startup, when there's no UI yet to restore from.
///
/// The file is checked before anything is written to it, and it only counts
/// as damaged on proof: a check that couldn't run, or any other error, a file
/// from a newer Tilde included, leaves it alone. A damaged one is as it was
/// when this returns, for the caller to set aside (`recovery`).
///
/// `keep` is asked for a copy of the progress before its schema is changed.
pub fn find(path: &std::path::Path, keep: Keep) -> Result<Found, String> {
    match std::fs::metadata(path) {
        Ok(file) if file.len() == 0 => return Ok(Found::Nothing),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(Found::Nothing),
        _ => {}
    }
    let conn = match connect(path) {
        Ok(conn) => conn,
        Err(e) if is_damage(&e) => return Ok(Found::Damaged),
        Err(e) => return Err(cannot_open(path, &e)),
    };
    let health = check(&conn);
    find_in(path, conn, health, keep)
}

/// The rest of `find`, once the check has given its verdict on the freshly
/// opened `conn`.
fn find_in(path: &std::path::Path, mut conn: Connection, health: Health, keep: Keep) -> Result<Found, String> {
    if let Health::Unknown(e) = &health {
        eprintln!("could not check the progress database: {e}");
    }
    if matches!(health, Health::Damaged) || version(&conn).is_ok_and(nonsense) {
        close_untouched(conn);
        return Ok(Found::Damaged);
    }
    let has_tables = conn
        .query_row("SELECT EXISTS(SELECT 1 FROM sqlite_master WHERE type = 'table')", [], |r| r.get::<_, bool>(0))
        .map_err(|e| cannot_open(path, &e))?;
    if !has_tables {
        return Ok(Found::Nothing);
    }
    match upgrade(&mut conn, keep).and_then(|()| can_write(&conn).map_err(|e| cannot_open(path, &e))) {
        Ok(()) => Ok(Found::Progress(conn)),
        Err(e) => {
            close_untouched(conn);
            if damaged(path) {
                Ok(Found::Damaged)
            } else {
                Err(e)
            }
        }
    }
}

/// Closes a database without the tidying up that SQLite does then: writing
/// what is in its log into a file that is damaged.
fn close_untouched(conn: Connection) {
    let _ = conn.set_db_config(rusqlite::config::DbConfig::SQLITE_DBCONFIG_NO_CKPT_ON_CLOSE, true);
}

/// Writes a copy of the progress and says where it is.
pub type Keep<'a> = &'a dyn Fn(&Connection) -> Result<std::path::PathBuf, String>;

/// `migrate`, for the file with the player's progress in it. An older Tilde
/// can't open it afterwards, so a copy of it as it was is written first, and
/// without one the schema stays as it is.
fn upgrade(conn: &mut Connection, keep: Keep) -> Result<(), String> {
    // one that isn't changed has nothing to keep
    if schema_version(conn)? >= SCHEMA_VERSION {
        return Ok(migrate(conn)?);
    }
    let copy = keep(conn)?;
    migrate(conn).inspect_err(|_| {
        // Nothing was changed, so this is no copy from before a change. Kept,
        // there would be one more for every time Tilde is started.
        let _ = std::fs::remove_file(&copy);
    })?;
    Ok(())
}

fn damaged(path: &std::path::Path) -> bool {
    Connection::open_with_flags(path, rusqlite::OpenFlags::SQLITE_OPEN_READ_ONLY)
        .map(|c| matches!(check(&c), Health::Damaged))
        .unwrap_or_else(|e| is_damage(&e))
}

pub fn version(conn: &Connection) -> rusqlite::Result<i64> {
    conn.query_row("PRAGMA user_version", [], |r| r.get(0))
}

pub fn schema_version(conn: &Connection) -> Result<i64, String> {
    version(conn).map_err(|e| e.to_string())
}

/// A schema version that no Tilde writes, older or newer: the page it is on
/// was overwritten with something else.
fn nonsense(version: i64) -> bool {
    !(0..10_000).contains(&version)
}

#[derive(Debug)]
pub enum NotMigrated {
    /// A newer Tilde made it. The version it says.
    Newer(i64),
    Failed(rusqlite::Error),
}

impl From<rusqlite::Error> for NotMigrated {
    fn from(e: rusqlite::Error) -> NotMigrated {
        NotMigrated::Failed(e)
    }
}

impl From<NotMigrated> for String {
    fn from(why: NotMigrated) -> String {
        match why {
            NotMigrated::Newer(version) => format!(
                "Este progreso lo guardó una versión más nueva de Tilde (esquema {version}; esta versión conoce hasta el {SCHEMA_VERSION}). Actualiza Tilde para abrirlo."
            ),
            NotMigrated::Failed(e) => user_error(&e),
        }
    }
}

/// Brings the schema up to date in one transaction, so a failed step leaves the
/// database as it was.
pub fn migrate(conn: &mut Connection) -> Result<(), NotMigrated> {
    let version = version(conn)?;
    if version > SCHEMA_VERSION {
        return Err(NotMigrated::Newer(version));
    }
    if version == SCHEMA_VERSION {
        return Ok(());
    }
    let tx = conn.transaction()?;
    for step in &MIGRATIONS[version.max(0) as usize..] {
        tx.execute_batch(step)?;
    }
    tx.pragma_update(None, "user_version", SCHEMA_VERSION)?;
    Ok(tx.commit()?)
}

/// Everything a database is made of, as its kind and its name: "table",
/// "index", "trigger", "view".
pub fn parts(conn: &Connection) -> rusqlite::Result<Vec<(String, String)>> {
    conn.prepare("SELECT type, name FROM sqlite_master WHERE name NOT LIKE 'sqlite_%' ORDER BY rowid")?
        .query_map([], |r| Ok((r.get(0)?, r.get(1)?)))?
        .collect()
}

/// The first table, column or index that a database of this version has and
/// this one hasn't. What it has more of does no harm.
pub fn missing(conn: &Connection) -> rusqlite::Result<Option<String>> {
    let whole = Connection::open_in_memory()?;
    for step in MIGRATIONS {
        whole.execute_batch(step)?;
    }
    let columns = |conn: &Connection, table: &str| -> rusqlite::Result<Vec<String>> {
        conn.prepare("SELECT name FROM pragma_table_info(?1)")?.query_map([table], |r| r.get(0))?.collect()
    };
    let has = parts(conn)?;
    for part in parts(&whole)? {
        if !has.contains(&part) {
            return Ok(Some(part.1));
        }
        if part.0 == "table" {
            let there = columns(conn, &part.1)?;
            if let Some(column) = columns(&whole, &part.1)?.into_iter().find(|column| !there.contains(column)) {
                return Ok(Some(format!("{}.{column}", part.1)));
            }
        }
    }
    Ok(None)
}

pub fn get_setting(conn: &Connection, key: &str) -> Option<String> {
    conn.query_row(
        "SELECT value FROM settings WHERE key = ?1",
        [key],
        |r| r.get(0),
    )
    .ok()
}

pub fn set_setting(conn: &Connection, key: &str, value: &str) -> rusqlite::Result<()> {
    conn.execute(
        "INSERT INTO settings(key, value) VALUES (?1, ?2)
         ON CONFLICT(key) DO UPDATE SET value = excluded.value",
        [key, value],
    )?;
    Ok(())
}

/// Runs `work` as one write transaction: every write in it is saved or, on
/// any error, none is. A command puts all of its writes in one of these, so a
/// failure can't leave half of an answer, an import or a placement behind.
pub fn in_transaction<T>(
    conn: &mut Connection,
    work: impl FnOnce(&Connection) -> rusqlite::Result<T>,
) -> rusqlite::Result<T> {
    let tx = Writing::begin(conn)?;
    let out = work(tx.0)?;
    tx.commit()?;
    Ok(out)
}

/// A write transaction that only `commit` can save. Without it everything is
/// undone, on a panic too.
///
/// A full disk, an I/O error, even one in a read: on those SQLite ends the
/// whole transaction by itself, not just the statement. If that error goes
/// unnoticed, whatever is written next has no transaction to belong to and
/// would be saved on its own, with the rest of the command undone. In here
/// such a write fails instead, and nothing of the command stays.
struct Writing<'a>(&'a mut Connection);

impl<'a> Writing<'a> {
    fn begin(conn: &'a mut Connection) -> rusqlite::Result<Self> {
        // IMMEDIATE takes the write lock up front, where the busy timeout applies.
        // A deferred transaction that reads first can't wait when it comes to
        // write: SQLite fails it at once if another connection wrote in between.
        conn.execute_batch("BEGIN IMMEDIATE")?;
        let tx = Writing(conn);
        // answering true turns the commit into a rollback
        tx.0.commit_hook(Some(|| true))?;
        Ok(tx)
    }

    fn commit(self) -> rusqlite::Result<()> {
        self.0.commit_hook(None::<fn() -> bool>)?;
        self.0.execute_batch("COMMIT")
    }
}

impl Drop for Writing<'_> {
    fn drop(&mut self) {
        // left behind, it would refuse every save from then on
        let _ = self.0.commit_hook(None::<fn() -> bool>);
        if !self.0.is_autocommit() {
            let _ = self.0.execute_batch("ROLLBACK");
        }
    }
}

/// The failures the player can be told about in plain words; for the rest
/// they get SQLite's.
pub enum Failure {
    Damaged,
    Busy,
    DiskFull,
    Other,
}

pub fn failure(e: &rusqlite::Error) -> Failure {
    use rusqlite::ErrorCode::{DatabaseBusy, DatabaseLocked, DiskFull};
    if is_damage(e) {
        return Failure::Damaged;
    }
    match e.sqlite_error_code() {
        Some(DatabaseBusy | DatabaseLocked) => Failure::Busy,
        Some(DiskFull) => Failure::DiskFull,
        _ => Failure::Other,
    }
}

/// What to tell the player when a write to their progress fails.
pub fn user_error(e: &rusqlite::Error) -> String {
    match failure(e) {
        Failure::Damaged => "Tu progreso está dañado y no se pudo guardar. Cierra y vuelve a abrir Tilde: lo apartará sin borrar nada y recuperará tu última copia.".into(),
        Failure::Busy => "Otro programa está usando tu progreso; inténtalo de nuevo en un momento.".into(),
        Failure::DiskFull => "No queda espacio en el disco; no se pudo guardar tu progreso.".into(),
        Failure::Other => format!("No se pudo guardar tu progreso: {e}"),
    }
}

/// Overwrites the root page of a table or index with junk, as a failing disk
/// might, leaving the rest of the file readable. No connection may be open.
#[cfg(test)]
pub(crate) fn damage_page(path: &std::path::Path, object: &str) {
    use std::io::{Seek, SeekFrom, Write};
    let (root, page_size): (i64, i64) = {
        let conn = Connection::open(path).unwrap();
        conn.query_row("PRAGMA wal_checkpoint(TRUNCATE)", [], |_| Ok(())).unwrap();
        let root = conn
            .query_row("SELECT rootpage FROM sqlite_master WHERE name = ?1", [object], |r| r.get(0))
            .unwrap();
        (root, conn.query_row("PRAGMA page_size", [], |r| r.get(0)).unwrap())
    };
    let mut file = std::fs::OpenOptions::new().write(true).open(path).unwrap();
    file.seek(SeekFrom::Start(((root - 1) * page_size) as u64)).unwrap();
    file.write_all(&vec![0xFF; page_size as usize]).unwrap();
}

/// A new progress database as an earlier Tilde left it, at that `version`.
/// A progress database of a test's own, in memory.
#[cfg(test)]
pub(crate) fn in_memory() -> Connection {
    let conn = Connection::open_in_memory().unwrap();
    conn.execute_batch(&MIGRATIONS.concat()).unwrap();
    conn
}

#[cfg(test)]
pub(crate) fn at_version(path: &std::path::Path, version: i64) -> Connection {
    let conn = connect(path).unwrap();
    for step in &MIGRATIONS[..version as usize] {
        conn.execute_batch(step).unwrap();
    }
    conn.pragma_update(None, "user_version", version).unwrap();
    conn
}

#[cfg(test)]
mod tests {
    use super::*;

    /// For the tests in which there is nothing older to keep.
    fn no_copy(_: &Connection) -> Result<std::path::PathBuf, String> {
        panic!("a copy was asked for")
    }

    fn temp_db(name: &str) -> std::path::PathBuf {
        let dir = std::env::temp_dir().join(format!("tilde_db_test_{}_{name}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir.join("tilde_user.db")
    }

    #[test]
    fn a_fresh_database_gets_every_table_and_the_current_version() {
        let conn = open(&temp_db("fresh")).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
        // all of them, and none that isn't in the list
        let mut made: Vec<String> = conn
            .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
            .and_then(|mut stmt| stmt.query_map([], |r| r.get(0))?.collect())
            .unwrap();
        let mut listed: Vec<String> = tables_at(SCHEMA_VERSION).map(String::from).collect();
        listed.sort();
        assert_eq!(made, listed);
        // and each version is listed with the tables it had
        for version in 1..SCHEMA_VERSION {
            let old = at_version(&temp_db(&format!("tables_v{version}")), version);
            made = old
                .prepare("SELECT name FROM sqlite_master WHERE type = 'table' AND name NOT LIKE 'sqlite_%' ORDER BY name")
                .and_then(|mut stmt| stmt.query_map([], |r| r.get(0))?.collect())
                .unwrap();
            listed = tables_at(version).map(String::from).collect();
            listed.sort();
            assert_eq!(made, listed, "version {version}");
        }
    }

    #[test]
    fn a_database_from_before_versioning_keeps_its_progress() {
        let path = temp_db("legacy");
        {
            let old = Connection::open(&path).unwrap();
            old.execute_batch(MIGRATIONS[0]).unwrap();
            old.execute("INSERT INTO cards(word_id, state) VALUES (42, 2)", []).unwrap();
            assert_eq!(schema_version(&old).unwrap(), 0);
        }
        let conn = open(&path).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
        let state: i64 = conn.query_row("SELECT state FROM cards WHERE word_id = 42", [], |r| r.get(0)).unwrap();
        assert_eq!(state, 2);
    }

    /// A database as an earlier Tilde left it, with `setup` run on it. The
    /// schema was the first one all along, but the earliest builds didn't
    /// number it: their files say version 0, the later ones 1.
    fn old_db(name: &str, version: i64, setup: &str) -> std::path::PathBuf {
        let path = temp_db(name);
        let old = Connection::open(&path).unwrap();
        old.execute_batch(MIGRATIONS[0]).unwrap();
        if version > 0 {
            old.pragma_update(None, "user_version", version).unwrap();
        }
        old.execute_batch(setup).unwrap();
        assert_eq!(schema_version(&old).unwrap(), version);
        path
    }

    #[test]
    fn a_placement_only_first_session_badge_is_dropped_on_upgrade() {
        let badges = |path: &std::path::Path| -> Vec<String> {
            let conn = open(path).unwrap();
            assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION);
            conn.prepare("SELECT id FROM badges ORDER BY id")
                .and_then(|mut stmt| stmt.query_map([], |r| r.get(0))?.collect())
                .unwrap()
        };
        let held = "INSERT INTO badges(id, earned_at) VALUES ('first-session', 100), ('first-mined', 200);";
        // from a file that was never numbered, and from one that was
        for version in [0, 1] {
            // placement and nothing else: no session was ever played
            let unearned = old_db(&format!("badge_unearned_v{version}"), version, &format!(
                "{held} INSERT INTO settings(key, value) VALUES ('placement', '{{}}');
                 INSERT INTO cards(word_id, stability, state) VALUES (1, 120, 2);"
            ));
            assert_eq!(badges(&unearned), ["first-mined"], "from version {version}");
            let conn = open(&unearned).unwrap();
            let kept: (i64, i64) = conn
                .query_row("SELECT (SELECT COUNT(*) FROM cards), (SELECT COUNT(*) FROM settings)", [], |r| Ok((r.get(0)?, r.get(1)?)))
                .unwrap();
            assert_eq!(kept, (1, 1), "the upgrade from version {version} touched more than the badge");

            for kind in ["session", "sidecar"] {
                let earned = old_db(&format!("badge_{kind}_v{version}"), version, &format!(
                    "{held} INSERT INTO events(ts, kind, xp) VALUES (50, '{kind}', 10);"
                ));
                assert_eq!(badges(&earned), ["first-mined", "first-session"], "{kind}, from version {version}");
                // and its date is the one it had
                let at: i64 = open(&earned).unwrap().query_row("SELECT earned_at FROM badges WHERE id = 'first-session'", [], |r| r.get(0)).unwrap();
                assert_eq!(at, 100);
            }
        }
    }

    #[test]
    fn what_is_there_is_told_apart() {
        let path = temp_db("garbage");
        assert!(matches!(find(&path, &no_copy), Ok(Found::Nothing)), "there is no file");
        assert!(!path.exists(), "looking made one");
        std::fs::write(&path, b"").unwrap();
        assert!(matches!(find(&path, &no_copy), Ok(Found::Nothing)), "an empty one");
        drop(connect(&path).unwrap());
        assert!(matches!(find(&path, &no_copy), Ok(Found::Nothing)), "a database with nothing in it");

        std::fs::write(&path, b"garbage where progress used to be").unwrap();
        assert!(matches!(find(&path, &no_copy), Ok(Found::Damaged)));
        assert_eq!(std::fs::read(&path).unwrap(), b"garbage where progress used to be");

        let healthy = temp_db("healthy");
        drop(open(&healthy).unwrap());
        assert!(matches!(find(&healthy, &no_copy), Ok(Found::Progress(_))));
    }

    #[test]
    fn a_version_no_tilde_has_is_damage() {
        for version in [-1, 1_094_795_585] {
            let path = temp_db("nonsense");
            open(&path).unwrap().pragma_update(None, "user_version", version).unwrap();
            assert!(matches!(find(&path, &no_copy), Ok(Found::Damaged)), "{version}");
        }
    }

    #[test]
    #[cfg(unix)]
    fn progress_that_cannot_be_written_is_told_at_the_start() {
        use std::os::unix::fs::PermissionsExt;
        let path = temp_db("read_only");
        drop(open(&path).unwrap());
        let mode = |file: u32, dir: u32| {
            std::fs::set_permissions(&path, std::fs::Permissions::from_mode(file)).unwrap();
            std::fs::set_permissions(path.parent().unwrap(), std::fs::Permissions::from_mode(dir)).unwrap();
        };
        mode(0o444, 0o555);
        // the administrator may write it all the same, and then there is
        // nothing to see here
        let refused = std::fs::OpenOptions::new().write(true).open(&path).is_err();
        let found = find(&path, &no_copy);
        mode(0o644, 0o755);
        if refused {
            let err = found.expect_err("nothing could have been saved");
            assert!(err.contains("permiso") && err.contains("tilde_user.db"), "{err}");
        }
        // whoever runs the test, this is what SQLite says
        let e = rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(rusqlite::ffi::SQLITE_READONLY), None);
        assert!(cannot_open(&path, &e).contains("permiso"));
    }

    #[test]
    fn a_database_from_a_newer_app_is_refused_and_left_alone() {
        let path = temp_db("newer");
        {
            let newer = open(&path).unwrap();
            newer.pragma_update(None, "user_version", SCHEMA_VERSION + 1).unwrap();
        }
        let err = open(&path).expect_err("newer schema must be refused");
        assert!(err.contains("más nueva"), "{err}");
        let err = find(&path, &no_copy).expect_err("not damaged, just newer");
        assert!(err.contains("más nueva"), "{err}");
        let conn = Connection::open(&path).unwrap();
        assert_eq!(schema_version(&conn).unwrap(), SCHEMA_VERSION + 1);
    }

    /// A progress DB with some cards in it, closed, with `object`'s root page
    /// then overwritten. The header is fine, so the file still opens.
    fn damaged_db(name: &str, object: &str) -> std::path::PathBuf {
        let path = temp_db(name);
        {
            let conn = open(&path).unwrap();
            for word_id in 1..=50 {
                conn.execute("INSERT INTO cards(word_id, due_ts) VALUES (?1, ?1)", [word_id]).unwrap();
            }
        }
        damage_page(&path, object);
        path
    }

    fn assert_found_damaged_and_untouched(path: &std::path::Path) {
        let damaged_bytes = std::fs::read(path).unwrap();
        assert!(matches!(find(path, &no_copy), Ok(Found::Damaged)));
        assert_eq!(std::fs::read(path).unwrap(), damaged_bytes, "the damaged file was changed");
    }

    #[test]
    fn a_partly_damaged_database_is_found_at_startup() {
        let path = damaged_db("bad_table", "cards");
        // what the old startup did, and all it did, still works on this file
        assert!(Connection::open(&path).unwrap().execute_batch("PRAGMA journal_mode=WAL").is_ok());
        assert_found_damaged_and_untouched(&path);
    }

    #[test]
    fn a_damaged_index_page_alone_is_enough() {
        assert_found_damaged_and_untouched(&damaged_db("bad_index", "idx_cards_due"));
    }

    #[test]
    fn damaged_progress_from_a_newer_app_is_damaged_like_any_other() {
        let path = damaged_db("bad_newer", "reviews");
        Connection::open(&path).unwrap().pragma_update(None, "user_version", SCHEMA_VERSION + 1).unwrap();
        // nothing is lost by the rename, and nothing could be read from it here anyway
        assert!(matches!(find(&path, &no_copy), Ok(Found::Damaged)));
    }

    #[test]
    fn a_check_that_cannot_run_proves_nothing() {
        let path = temp_db("busy");
        let holder = Connection::open(&path).unwrap();
        holder.execute_batch("CREATE TABLE t(x); BEGIN EXCLUSIVE;").unwrap();
        let other = Connection::open(&path).unwrap();
        // fail at once rather than after rusqlite's default 5 s
        other.busy_timeout(std::time::Duration::ZERO).unwrap();
        assert!(matches!(check(&other), Health::Unknown(_)), "a locked file was judged");
        holder.execute_batch("COMMIT").unwrap();
        assert!(matches!(check(&other), Health::Ok));
    }

    #[test]
    fn progress_is_not_damaged_when_the_check_could_not_run() {
        let path = temp_db("unchecked");
        {
            let conn = open(&path).unwrap();
            conn.execute("INSERT INTO cards(word_id, state) VALUES (42, 2)", []).unwrap();
        }
        // The file was busy, or the disk wouldn't read: `check` says so (the
        // test above), and startup must take that for what it is, no proof.
        let unknown = Health::Unknown("database is locked".into());
        let Ok(Found::Progress(conn)) = find_in(&path, connect(&path).unwrap(), unknown, &no_copy) else {
            panic!("progress was given up without proof of damage");
        };
        let cards: i64 = conn.query_row("SELECT COUNT(*) FROM cards", [], |r| r.get(0)).unwrap();
        assert_eq!(cards, 1);

        // even when what comes next fails too: still no proof
        drop(conn);
        Connection::open(&path).unwrap().pragma_update(None, "user_version", SCHEMA_VERSION + 1).unwrap();
        let unknown = Health::Unknown("disk I/O error".into());
        let err = find_in(&path, connect(&path).unwrap(), unknown, &no_copy).expect_err("a newer schema");
        assert!(err.contains("más nueva"), "{err}");
        assert!(path.exists());
    }

    #[test]
    fn set_setting_reports_a_failed_write() {
        let conn = open(&temp_db("setting")).unwrap();
        set_setting(&conn, "session_length", "quick").unwrap();
        conn.execute_batch(
            "CREATE TEMP TRIGGER no_insert BEFORE INSERT ON main.settings BEGIN SELECT RAISE(ABORT, 'disk on fire'); END;
             CREATE TEMP TRIGGER no_update BEFORE UPDATE ON main.settings BEGIN SELECT RAISE(ABORT, 'disk on fire'); END;",
        )
        .unwrap();
        let err = set_setting(&conn, "session_length", "deep").expect_err("the write failed");
        assert!(user_error(&err).starts_with("No se pudo guardar tu progreso"), "{}", user_error(&err));
        assert!(set_setting(&conn, "definition_lang", "es").is_err());
        assert_eq!(get_setting(&conn, "session_length").as_deref(), Some("quick"));
    }

    #[test]
    fn a_failed_transaction_saves_none_of_it() {
        let mut conn = open(&temp_db("transaction")).unwrap();
        let failed = in_transaction(&mut conn, |tx| {
            set_setting(tx, "definition_lang", "es")?;
            tx.execute("INSERT INTO no_such_table VALUES (1)", [])?;
            Ok(())
        });
        assert!(failed.is_err());
        assert_eq!(get_setting(&conn, "definition_lang"), None);
        in_transaction(&mut conn, |tx| set_setting(tx, "definition_lang", "es")).unwrap();
        assert_eq!(get_setting(&conn, "definition_lang").as_deref(), Some("es"));
    }

    #[test]
    fn nothing_is_saved_after_sqlite_ends_the_transaction_itself() {
        let mut conn = open(&temp_db("ended_early")).unwrap();
        // What SQLite does when the disk fills up or a read fails mid-way:
        // the whole transaction goes, not just the statement.
        conn.execute_batch(
            "CREATE TEMP TRIGGER disk_full BEFORE INSERT ON main.badges BEGIN SELECT RAISE(ROLLBACK, 'disk full'); END;",
        )
        .unwrap();
        let failed = in_transaction(&mut conn, |tx| {
            set_setting(tx, "definition_lang", "es")?;
            // an error nobody looks at...
            let _ = tx.execute("INSERT INTO badges(id, earned_at) VALUES ('combo-10', 0)", []);
            // ...and then a write with no transaction left to belong to
            set_setting(tx, "session_length", "deep")
        });
        assert!(failed.is_err());
        assert_eq!(get_setting(&conn, "definition_lang"), None);
        assert_eq!(get_setting(&conn, "session_length"), None, "saved on its own, without the rest");

        // and the connection saves again afterwards, in a transaction or not
        conn.execute_batch("DROP TRIGGER disk_full").unwrap();
        in_transaction(&mut conn, |tx| set_setting(tx, "session_length", "deep")).unwrap();
        set_setting(&conn, "definition_lang", "es").unwrap();
        assert_eq!(get_setting(&conn, "session_length").as_deref(), Some("deep"));
        assert_eq!(get_setting(&conn, "definition_lang").as_deref(), Some("es"));
    }

    #[test]
    fn a_panic_inside_a_transaction_does_not_stop_later_saves() {
        let mut conn = open(&temp_db("panicked")).unwrap();
        let panicked = std::panic::catch_unwind(std::panic::AssertUnwindSafe(|| {
            let _ = in_transaction(&mut conn, |tx| -> rusqlite::Result<()> {
                set_setting(tx, "definition_lang", "es")?;
                panic!("simulated bug in a command");
            });
        }));
        assert!(panicked.is_err());
        assert_eq!(get_setting(&conn, "definition_lang"), None);
        set_setting(&conn, "definition_lang", "en").unwrap();
        in_transaction(&mut conn, |tx| set_setting(tx, "session_length", "deep")).unwrap();
        assert_eq!(get_setting(&conn, "session_length").as_deref(), Some("deep"));
    }

    #[test]
    fn write_errors_are_explained_in_spanish() {
        let failure = |code| rusqlite::Error::SqliteFailure(rusqlite::ffi::Error::new(code), None);
        assert!(user_error(&failure(rusqlite::ffi::SQLITE_CORRUPT)).contains("está dañado"));
        assert!(user_error(&failure(rusqlite::ffi::SQLITE_NOTADB)).contains("está dañado"));
        assert!(user_error(&failure(rusqlite::ffi::SQLITE_BUSY)).contains("Otro programa"));
        assert!(user_error(&failure(rusqlite::ffi::SQLITE_LOCKED)).contains("Otro programa"));
        assert!(user_error(&failure(rusqlite::ffi::SQLITE_FULL)).contains("No queda espacio"));
        assert!(user_error(&failure(rusqlite::ffi::SQLITE_IOERR)).starts_with("No se pudo guardar tu progreso: "));
    }
}
