//! What a new Tilde does to the progress an older one left.

use super::*;

/// Every row of every table there was at `version`, as text.
fn rows(conn: &Connection, version: i64) -> Vec<String> {
    let columns = |table: &str| match table {
        "reviews" => "id, word_id, ts, grade", // `given` came later
        _ => "*",
    };
    db::tables_at(version)
        .flat_map(|table| {
            let mut stmt = conn.prepare(&format!("SELECT {} FROM {table} ORDER BY rowid", columns(table))).unwrap();
            let n = stmt.column_count();
            stmt.query_map([], |r| {
                let row: Vec<_> = (0..n).map(|i| r.get::<_, rusqlite::types::Value>(i)).collect::<Result<_, _>>()?;
                Ok(format!("{table} {row:?}"))
            })
            .unwrap()
            .map(|r| r.unwrap())
            .collect::<Vec<_>>()
        })
        .collect()
}

fn copies(folder: &Path) -> Vec<PathBuf> {
    std::fs::read_dir(folder)
        .map(|files| {
            files
                .map(|f| f.unwrap().path())
                .filter(|p| p.file_name().unwrap().to_string_lossy().starts_with("tilde-before-update-"))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_copy_is_kept_for_good_before_the_progress_is_changed() {
    let dir = fresh_app_dir();
    let old = progress_of_version(&dir, 2, 5);
    let before = rows(&old, 2);
    drop(old);

    let opened = open_progress(&dir).unwrap();
    assert!(opened.set_aside.is_none());
    assert_eq!(db::schema_version(&opened.conn).unwrap(), db::SCHEMA_VERSION);
    assert_eq!(rows(&opened.conn, 2), before);
    drop(opened);

    // the copy is the file as it was, for the Tilde that made it
    let copy = copies(&backup::default_folder(&dir)).pop().expect("a copy");
    let mut zip = zip::ZipArchive::new(std::fs::File::open(&copy).unwrap()).unwrap();
    let kept = dir.join("kept.db");
    std::io::copy(&mut zip.by_name("user.db").unwrap(), &mut std::fs::File::create(&kept).unwrap()).unwrap();
    let kept = Connection::open(&kept).unwrap();
    assert_eq!(db::schema_version(&kept).unwrap(), 2);
    assert_eq!(rows(&kept, 2), before);

    // once: the next start has nothing to change
    drop(open_progress(&dir).unwrap());
    assert_eq!(copies(&backup::default_folder(&dir)), std::slice::from_ref(&copy));

    // and this Tilde can restore it
    let bytes = std::fs::read(&copy).unwrap();
    with_app(move |app| {
        backup_import(app.state(), bytes).unwrap();
        assert_eq!((count(app, "cards"), count(app, "items")), (5, 0));
        play_one_round(app);
    });
}

#[test]
fn a_new_player_gets_no_copy() {
    let dir = fresh_app_dir();
    drop(open_progress(&dir).unwrap());
    assert!(copies(&backup::default_folder(&dir)).is_empty());
}

#[test]
fn without_a_copy_the_progress_is_not_changed() {
    let dir = fresh_app_dir();
    drop(progress_of_version(&dir, 2, 5));
    // where the folder should be there is a file
    let folder = backup::default_folder(&dir);
    std::fs::write(&folder, b"in the way").unwrap();
    let error = open_progress(&dir).err().expect("it was opened");
    assert!(error.contains("Tu progreso sigue como estaba"), "{error}");
    let conn = Connection::open(user_db_path(&dir)).unwrap();
    assert_eq!(db::schema_version(&conn).unwrap(), 2);
    drop(conn);
    // and with the trouble gone, the next start does it all
    std::fs::remove_file(&folder).unwrap();
    assert_eq!(db::schema_version(&open_progress(&dir).unwrap().conn).unwrap(), db::SCHEMA_VERSION);
    assert_eq!(copies(&folder).len(), 1);
}

#[test]
fn the_copy_goes_to_the_default_folder_if_the_chosen_one_is_gone() {
    let dir = fresh_app_dir();
    drop(progress_of_version(&dir, 2, 5));
    let chosen = dir.join("stick");
    backup::set_folder(&dir, Some(chosen.to_str().unwrap())).unwrap();
    let _ = std::fs::remove_dir_all(&chosen);
    std::fs::write(&chosen, b"not a folder any more").unwrap();
    drop(open_progress(&dir).unwrap());
    assert_eq!(copies(&backup::default_folder(&dir)).len(), 1);
}

#[test]
fn a_change_that_fails_leaves_no_copy_behind() {
    let dir = fresh_app_dir();
    let conn = progress_of_version(&dir, 2, 5);
    conn.execute_batch("CREATE TABLE items(in_the_way TEXT)").unwrap();
    drop(conn);
    for _ in 0..2 {
        assert!(open_progress(&dir).is_err());
    }
    assert!(copies(&backup::default_folder(&dir)).is_empty());
    assert_eq!(db::schema_version(&Connection::open(user_db_path(&dir)).unwrap()).unwrap(), 2);
}

#[test]
fn a_backup_from_before_the_newest_tables_restores() {
    for version in 1..db::SCHEMA_VERSION {
        let dir = fresh_app_dir();
        let conn = progress_of_version(&dir, version, 5);
        let bytes = std::fs::read(backup::write(&conn, &dir.join("out"), backup::Kind::Manual).unwrap()).unwrap();
        with_app(move |app| {
            backup_import(app.state(), bytes).unwrap();
            assert_eq!(count(app, "cards"), 5, "version {version}");
            for (table, _) in db::TABLES {
                count(app, table);
            }
        });
    }
}

#[test]
fn some_other_database_is_still_refused() {
    let dir = fresh_app_dir();
    let path = dir.join("other.db");
    let conn = Connection::open(&path).unwrap();
    conn.execute_batch("CREATE TABLE cards(id INTEGER); CREATE TABLE notes(id INTEGER);").unwrap();
    drop(conn);
    let bytes = zip_with(r#"{"app":"tilde","format":1}"#, &std::fs::read(&path).unwrap());
    with_app(move |app| {
        play_one_round(app);
        assert!(backup_import(app.state(), bytes).is_err());
        assert_eq!(count(app, "round_log"), 1);
    });
}
