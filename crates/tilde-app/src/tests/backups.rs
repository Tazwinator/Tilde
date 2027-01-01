//! Backups and recoveries as the player lives them: several computers in one
//! folder, drives that come and go, the power going at the worst moment.

use super::*;
use crate::device::Device;
use crate::recovery::{notice, POWER};
use tilde_core::types::BackupInfo;

/// Closes the app and starts Tilde again on the same data.
fn restarted(app_dir: &Path) -> TestApp {
    let conn = open_progress(app_dir).unwrap();
    mock_app_over(app_dir.to_path_buf(), conn, tts::Tts::off(app_dir))
}

fn cards_after_start(app_dir: &Path) -> i64 {
    cards_in(&open_progress(app_dir).unwrap())
}

fn add_cards(app: &TestApp, from: i64, n: i64) {
    for id in from..from + n {
        user(app, |conn| conn.execute("INSERT INTO cards(word_id, state) VALUES (?1, 2)", [id]).unwrap());
    }
}

/// An automatic backup of the progress as it is.
fn back_up(app: &TestApp) {
    app.state().keeper.back_up(&app.state().user.lock().unwrap());
    app.state().keeper.wait(Duration::from_secs(20));
}

fn damage(app_dir: &Path) {
    db::damage_page(&user_db_path(app_dir), "reviews");
}

/// A data directory whose progress is damaged, with `backups` (file name,
/// number of cards; `None` for a file that isn't a backup at all) in its
/// backup folder.
fn damaged_app_dir(backups: &[(&str, Option<i64>)]) -> PathBuf {
    let app_dir = fresh_app_dir();
    let folder = backup::folder(&app_dir);
    std::fs::create_dir_all(&folder).unwrap();
    for (name, cards) in backups {
        let bytes = cards.map(backup_with_cards).unwrap_or_else(|| b"not a zip at all".to_vec());
        std::fs::write(folder.join(name), bytes).unwrap();
    }
    drop(progress_with_cards(&app_dir, 50));
    damage(&app_dir);
    app_dir
}

// --- more than one computer ---------------------------------------------------

/// DATA-01. Two computers put their backups in one synced folder. They used to
/// delete each other's, and the one whose progress was damaged took over the
/// other's.
#[test]
fn two_computers_can_share_a_folder() {
    let shared = fresh_app_dir().join("Sync");
    let (laptop, desktop) = (fresh_app_dir(), fresh_app_dir());
    for (dir, cards) in [(&laptop, 30), (&desktop, 7)] {
        let app = mock_app_over(dir.clone(), progress_with_cards(dir, cards), tts::Tts::off(dir));
        backup_folder_set(app.state(), Some(shared.to_string_lossy().into_owned())).unwrap();
    }
    let app = restarted(&desktop);
    for n in 0..30 {
        add_cards(&app, 1_000 + n, 1);
        back_up(&app);
    }
    let folder = backup_folder(app.state());
    let of = |from: &str| -> Vec<&BackupInfo> { folder.backups.iter().filter(|b| b.from == from).collect() };
    assert_eq!(of("this").len(), backup::KEEP_AUTO);
    assert_eq!(of("other").len(), 1, "the laptop's only backup was deleted");
    assert_eq!((of("other")[0].words, of("this")[0].words), (Some(30), Some(37)));
    drop(app);

    // the laptop's is the older one, and still the one the laptop goes back to
    damage(&laptop);
    assert_eq!(cards_after_start(&laptop), 30);
    damage(&desktop);
    assert_eq!(cards_after_start(&desktop), 37);

    // One that has none of its own there starts anew, and says that there are
    // others to choose from. It used to take over whatever was newest.
    let new = damaged_app_dir(&[]);
    backup::set_folder(&new, shared.to_str()).unwrap();
    assert_eq!(cards_after_start(&new), 0);
    let notice = notice(&new).unwrap();
    assert!(notice.recovered.is_none() && notice.others, "{notice:?}");
}

/// In a folder that others may use, a backup from before they were marked is
/// nobody's: it can be chosen, but nothing happens to it by itself.
#[test]
fn old_backups_in_a_chosen_folder_are_left_alone() {
    let app_dir = damaged_app_dir(&[]);
    let shared = app_dir.join("Sync");
    backup::set_folder(&app_dir, shared.to_str()).unwrap();
    let old = fresh_app_dir();
    progress_with_cards(&old, 7).query_row("PRAGMA journal_mode=DELETE", [], |_| Ok(())).unwrap();
    let old = zip_with(r#"{"app":"tilde","format":1}"#, &std::fs::read(user_db_path(&old)).unwrap());
    std::fs::write(shared.join("tilde-auto-20260101-120000.zip"), old).unwrap();
    assert_eq!(cards_after_start(&app_dir), 0);
    let listed = backup::describe(&app_dir).backups;
    assert_eq!((listed.len(), listed[0].from.as_str(), listed[0].words), (1, "unknown", None));
}

// --- drives that come and go --------------------------------------------------

#[test]
fn a_drive_that_is_not_connected_leaves_nobody_without_a_backup() {
    with_app(|app| {
        let state = app.state();
        let drive = state.app_dir.join("drive").join("Tilde");
        play_one_round(app);
        assert!(backup_folder_set(state, Some(drive.to_string_lossy().into_owned())).unwrap().last_error.is_none());
        let there = || std::fs::read_dir(&drive).map_or(0, |files| files.count());
        assert_eq!(there(), 1);

        // Gone, and then gone with its empty mount point still there. What is
        // written into that lands on the computer's own disk.
        let (mounted, away) = (drive.clone(), state.app_dir.join("away"));
        std::fs::rename(&mounted, &away).unwrap();
        for empty in [false, true] {
            if empty {
                std::fs::create_dir(&drive).unwrap();
            }
            let before = backup_folder(state).backups.len();
            play_one_round(app);
            let folder = backup_folder(state);
            assert_eq!(folder.backups.len(), before + 1, "no backup was made");
            assert_eq!(there(), 0, "a backup was written where the drive should be");
            let problem = folder.last_error.expect("nobody was told");
            assert!(problem.elsewhere && problem.message.contains("¿Está conectado el disco?"), "{problem:?}");
            assert_eq!(folder.unreachable.as_ref(), Some(&problem.message));
            // asking for one by hand says where it went
            let path = backup_export(state).unwrap();
            assert!(Path::new(&path).starts_with(backup::default_folder(&state.app_dir)), "{path}");
        }

        // back again: all is well, and the newest is the newest wherever it is
        std::fs::remove_dir(&drive).unwrap();
        std::fs::rename(&away, &mounted).unwrap();
        play_one_round(app);
        let folder = backup_folder(state);
        assert!(folder.last_error.is_none() && folder.unreachable.is_none(), "{:?}", folder.last_error);
        assert_eq!(there(), 2);

        // a folder that somebody emptied on purpose is chosen again
        for file in std::fs::read_dir(&drive).unwrap() {
            std::fs::remove_file(file.unwrap().path()).unwrap();
        }
        assert!(backup_folder(state).unreachable.is_some());
        let folder = backup_folder_set(state, Some(drive.to_string_lossy().into_owned())).unwrap();
        assert!(folder.unreachable.is_none() && folder.last_error.is_none());
        assert_eq!(there(), 1);
    });
}

#[test]
fn a_backup_that_goes_nowhere_is_reported_and_made_up_for() {
    with_app(|app| {
        let state = app.state();
        // where the folder should be there is a file
        let folder = backup::default_folder(&state.app_dir);
        std::fs::write(&folder, b"in the way").unwrap();
        let before = deck::now() as i64;
        play_one_round(app);
        let problem = backup_folder(state).last_error.expect("the failed backup is reported");
        assert!(problem.message.starts_with("No se pudo crear la carpeta de copias"), "{}", problem.message);
        assert!(problem.at >= before && !problem.elsewhere);
        // asking for one by hand fails out loud, and doesn't clear the warning
        assert!(backup_export(state).is_err());
        assert!(backup_folder(state).last_error.is_some());

        // No need to finish another session: starting one makes the backup the
        // last one should have had.
        std::fs::remove_file(&folder).unwrap();
        session_start(state, SessionKind::Quick);
        let folder = backup_folder(state);
        assert!(folder.last_error.is_none(), "{:?}", folder.last_error);
        assert_eq!(folder.backups.len(), 1);
    });
}

#[test]
fn a_folder_nobody_remembers_is_asked_for_again() {
    with_app(|app| {
        let state = app.state();
        play_one_round(app);
        backup_folder_set(state, Some(state.app_dir.join("Sync").to_string_lossy().into_owned())).unwrap();
        // half a file, as a Tilde that didn't sync it could leave after a power cut
        std::fs::write(state.app_dir.join(device::FILE), br#"{"backupDir": "/ho"#).unwrap();
        play_one_round(app);
        for _ in 0..2 {
            let folder = backup_folder(state);
            assert!(folder.unreachable.is_some_and(|why| why.contains("ya no sabe qué carpeta")));
            assert!(folder.last_error.is_some_and(|problem| problem.elsewhere));
            play_one_round(app);
        }
        assert!(backup_folder_set(state, None).unwrap().unreachable.is_none());
    });
}

/// A drive that takes its time holds up its backup and nothing else.
#[test]
fn nobody_waits_for_a_slow_folder() {
    with_app(|app| {
        let state = app.state();
        // as long as the folder is busy with something else, none gets in
        let busy = state.keeper.turn();
        for _ in 0..3 {
            let start = session_start(state, SessionKind::Quick);
            answer(app, &start, 0, true);
            super::super::session_finish(state, start.session_id).unwrap();
            assert!(profile_get(state).xp >= 0);
        }
        assert!(backup::describe(&state.app_dir).backups.is_empty());
        drop(busy);
        // three sessions, and the last one's backup has it all
        let words = count(app, "cards");
        let folder = backup_folder(state);
        assert!((1..=2).contains(&folder.backups.len()), "{}", folder.backups.len());
        assert_eq!(folder.backups[0].words, Some(words));
        assert_eq!(backup::newest_mark(&state.app_dir), user(app, backup::mark));
    });
}

// --- sessions that never end --------------------------------------------------

#[test]
fn a_session_left_halfway_is_backed_up_all_the_same() {
    let app_dir = fresh_app_dir();
    let halfway = |app: &TestApp| {
        let start = session_start(app.state(), SessionKind::Quick);
        answer(app, &start, 0, true);
        count(app, "cards")
    };
    // the window was closed on it, and Tilde with it
    let app = restarted(&app_dir);
    app.state().tidy_up();
    halfway(&app);
    assert!(backup_folder(app.state()).backups.is_empty());
    app.state().close();
    assert_eq!(backup_folder(app.state()).backups.len(), 1);
    app.state().close();
    assert_eq!(backup_folder(app.state()).backups.len(), 1, "nothing had changed");

    // the power went: the next start makes up for it, and only if it has to
    for expected in [2, 2] {
        if expected == 2 && backup_folder(app.state()).backups.len() == 1 {
            halfway(&app);
        }
        let again = restarted(&app_dir);
        again.state().tidy_up();
        assert_eq!(backup_folder(again.state()).backups.len(), expected);
    }

    // the page was closed, and the server never was: the next session does it
    halfway(&app);
    app.state().tidy_up();
    let before = backup_folder(app.state()).backups.len();
    halfway(&app);
    session_start(app.state(), SessionKind::Quick);
    assert_eq!(backup_folder(app.state()).backups.len(), before + 1);
}

#[test]
fn an_empty_progress_is_not_worth_a_backup() {
    with_app(|app| {
        let state = app.state();
        let sync = state.app_dir.join("Sync");
        assert!(backup_folder_set(state, Some(sync.to_string_lossy().into_owned())).unwrap().backups.is_empty());
        state.close();
        progress_reset(state).unwrap();
        assert!(backup_folder(state).backups.is_empty(), "nothing was replaced, so nothing was lost");
        backup_import(state, backup_with_cards(4)).unwrap();
        let kinds: Vec<String> = backup_folder(state).backups.into_iter().map(|b| b.kind).collect();
        assert_eq!(kinds, ["auto"], "what was restored is backed up, and the nothing before it isn't");
    });
}

// --- replacing the progress ---------------------------------------------------

#[test]
fn a_session_from_before_a_restore_ends_with_it() {
    with_app(|app| {
        let state = app.state();
        let start = session_start(state, SessionKind::Quick);
        answer(app, &start, 0, true);
        // one that fails takes nobody out of their session
        assert!(backup_import(state, b"not a backup".to_vec()).is_err());
        answer(app, &start, 1, true);

        let finished = session_start(state, SessionKind::Quick);
        session_finish(state, finished.session_id);
        // one being made at that very moment, from the old progress
        let old = state.replaced.load(Ordering::SeqCst);
        backup_import(state, backup_with_cards(4)).unwrap();
        let late = session_start(state, SessionKind::Quick);
        state.sessions.lock().unwrap().get_mut(&late.session_id).unwrap().progress = old;
        for start in [&start, &late] {
            assert_eq!(try_answer(app, start, 2, true).unwrap_err(), session_gone());
            assert_eq!(super::super::session_finish(state, start.session_id).unwrap_err(), session_gone());
        }
        assert_eq!(super::super::session_finish(state, finished.session_id).unwrap_err(), session_gone());
        assert_eq!((count(app, "cards"), count(app, "round_log")), (4, 0));
    });
}

#[test]
fn a_reset_that_fails_changes_nothing() {
    with_app(|app| {
        let state = app.state();
        play_one_round(app);
        let start = session_start(state, SessionKind::Quick);
        sql(app, "CREATE TEMP TRIGGER stays BEFORE DELETE ON main.cards BEGIN SELECT RAISE(ABORT, 'disk on fire'); END;");
        let cards = count(app, "cards");
        assert!(progress_reset(state).is_err());
        assert_eq!(count(app, "cards"), cards);
        assert!(backups_of_kind(app, "before-reset").is_empty(), "it would stop a recovery from going further back");
        sql(app, "DROP TRIGGER stays");
        answer(app, &start, 0, true);
    });
}

/// After a restore, what was restored is what a recovery goes back to. It used
/// to find only the safety copy, and start with nothing.
#[test]
fn damage_after_a_restore_or_a_reset_brings_back_what_was_chosen() {
    let app_dir = fresh_app_dir();
    let app = restarted(&app_dir);
    play_one_round(&app);
    backup_import(app.state(), backup_with_cards(4)).unwrap();
    app.state().close();
    drop(app);
    damage(&app_dir);
    let app = restarted(&app_dir);
    assert_eq!(count(&app, "cards"), 4);

    progress_reset(app.state()).unwrap();
    app.state().close();
    drop(app);
    damage(&app_dir);
    assert_eq!(cards_after_start(&app_dir), 0, "the reset was undone");
}

// --- starting with damaged progress -------------------------------------------

#[test]
fn startup_recovers_the_newest_backup_after_setting_damaged_progress_aside() {
    let app_dir = damaged_app_dir(&[
        ("tilde-auto-20260101-120000.zip", Some(7)),
        ("tilde-auto-20260102-120000.zip", Some(3)),
    ]);
    let damaged = std::fs::read(user_db_path(&app_dir)).unwrap();
    assert_eq!(cards_after_start(&app_dir), 3);
    let notice = notice(&app_dir).expect("the player has to be told");
    assert_eq!((notice.what.as_str(), notice.others), ("damaged", true));
    let aside = PathBuf::from(notice.aside.as_ref().expect("the damaged progress was set aside"));
    assert_eq!(std::fs::read(&aside).unwrap(), damaged, "the file set aside was changed");
    let newest = backup::describe(&app_dir).backups.remove(0);
    assert_eq!(newest.name, "tilde-auto-20260102-120000.zip");
    assert_eq!(notice.recovered, Some(newest.created_at));

    // it is in the file, not just in that connection; and nothing is set aside twice
    assert_eq!(cards_after_start(&app_dir), 3);
    assert_eq!(recovery::notice(&app_dir).as_ref(), Some(&notice), "told until it is seen");
    // nothing was used up or left lying about
    assert_eq!(backup::describe(&app_dir).backups.len(), 2);
    assert!(!app_dir.join("tilde_user.db.restore").exists());

    // the phone is told once, and the screen until it has been read
    assert!(recovery::to_phone(&app_dir).is_some());
    recovery::phoned(&app_dir);
    assert!(recovery::to_phone(&app_dir).is_none());
    let app = restarted(&app_dir);
    assert_eq!(notice_get(app.state()).as_ref(), Some(&notice));
    notice_seen(app.state()).unwrap();
    assert!(notice_get(app.state()).is_none());
    notice_seen(app.state()).unwrap();
    recovery::phoned(&app_dir);
    assert!(notice_get(app.state()).is_none());
    assert!(aside.exists());
}

#[test]
fn startup_recovery_never_undoes_a_reset() {
    for deliberate in ["tilde-before-reset-20260102-120000.zip", "tilde-before-restore-20260102-120000.zip"] {
        let app_dir = damaged_app_dir(&[("tilde-auto-20260101-120000.zip", Some(7)), (deliberate, Some(3))]);
        assert_eq!(cards_after_start(&app_dir), 0, "recovered a backup from before {deliberate}");
        let notice = notice(&app_dir).unwrap();
        assert!(notice.recovered.is_none() && notice.others && notice.aside.is_some());
    }
    // with no backups at all, it's a fresh start too
    let app_dir = damaged_app_dir(&[]);
    assert_eq!(cards_after_start(&app_dir), 0);
    let notice = notice(&app_dir).unwrap();
    assert!(notice.recovered.is_none() && !notice.others && notice.aside.is_some());
}

#[test]
fn startup_recovery_skips_a_bad_backup() {
    let app_dir = damaged_app_dir(&[
        ("tilde-backup-20260101-120000.zip", Some(7)),
        ("tilde-auto-20260102-120000.zip", None),
    ]);
    // newest of all: a real zip, but the database inside is junk
    let junk = zip_with(r#"{"app":"tilde","format":1}"#, b"SQLite format 3\0 but then nonsense");
    std::fs::write(backup::folder(&app_dir).join("tilde-auto-20260103-120000.zip"), junk).unwrap();
    assert_eq!(cards_after_start(&app_dir), 7);
}

/// A file that is gone, or that a full disk left empty, is not a new player.
#[test]
fn progress_that_is_gone_is_not_taken_for_a_first_start() {
    for left in [None, Some(0), Some(1)] {
        let app_dir = fresh_app_dir();
        let app = restarted(&app_dir);
        assert!(recovery::notice(&app_dir).is_none(), "a first start is nothing to tell");
        add_cards(&app, 1, 5);
        back_up(&app);
        drop(app);
        let path = user_db_path(&app_dir);
        std::fs::remove_file(&path).unwrap();
        // what SQLite had not yet written into it, without it: nonsense
        std::fs::write(app_dir.join("tilde_user.db-wal"), b"of the old file").unwrap();
        match left {
            None => {}
            Some(0) => std::fs::write(&path, b"").unwrap(),
            _ => drop(db::connect(&path).unwrap()),
        }
        assert_eq!(cards_after_start(&app_dir), 5, "{left:?}");
        let notice = notice(&app_dir).unwrap();
        assert!(notice.what == "missing" && notice.aside.is_none() && notice.recovered.is_some(), "{notice:?}");
    }
    // and when the backups are gone with it, that is told as well
    let app_dir = fresh_app_dir();
    let app = restarted(&app_dir);
    add_cards(&app, 1, 5);
    back_up(&app);
    drop(app);
    std::fs::remove_file(user_db_path(&app_dir)).unwrap();
    std::fs::remove_dir_all(backup::default_folder(&app_dir)).unwrap();
    assert_eq!(cards_after_start(&app_dir), 0);
    let notice = notice(&app_dir).unwrap();
    assert!(notice.what == "missing" && notice.recovered.is_none() && !notice.others);
}

/// With `device.json` gone or broken too, nobody can tell whose the backups
/// are. So none is taken without asking, but the player hears of them.
#[test]
fn progress_that_is_gone_with_everything_about_it_is_still_told() {
    for left in [None, Some("{\"id\": \"1a2b")] {
        let app_dir = fresh_app_dir();
        let app = restarted(&app_dir);
        add_cards(&app, 1, 5);
        back_up(&app);
        drop(app);
        std::fs::remove_file(user_db_path(&app_dir)).unwrap();
        match left {
            None => std::fs::remove_file(app_dir.join(device::FILE)).unwrap(),
            Some(broken) => std::fs::write(app_dir.join(device::FILE), broken).unwrap(),
        }
        assert_eq!(cards_after_start(&app_dir), 0, "{left:?}");
        let notice = notice(&app_dir).unwrap();
        assert!(notice.what == "missing" && notice.recovered.is_none() && notice.others, "{notice:?}");
    }
}

/// The power goes between any two steps of a recovery, and again at the next
/// start. Whatever is found there, the start after that puts it right.
#[test]
fn a_recovery_survives_a_power_cut_at_every_step() {
    let mut steps = 0;
    for first in 0.. {
        let mut done = false;
        for second in 0.. {
            let app_dir = damaged_app_dir(&[("tilde-auto-20260102-120000.zip", Some(3))]);
            // a log beside it that must not be played into the new file
            let log = app_dir.join("tilde_user.db-wal");
            std::fs::write(&log, b"what was not yet in the damaged file").unwrap();
            let damaged = std::fs::read(user_db_path(&app_dir)).unwrap();
            let start = |power| {
                POWER.set(power);
                let opened = open_progress(&app_dir);
                POWER.set(usize::MAX);
                opened
            };
            done = start(first).is_ok();
            let done_again = start(second).is_ok();
            let what = format!("power for {first} steps, then for {second}");
            assert_eq!(cards_in(&start(usize::MAX).unwrap()), 3, "{what}");
            let notice = notice(&app_dir).unwrap_or_else(|| panic!("{what}: nobody is told"));
            assert!(notice.what == "damaged" && notice.recovered.is_some(), "{what}: {notice:?}");
            let aside = PathBuf::from(notice.aside.unwrap());
            assert_eq!(std::fs::read(&aside).unwrap(), damaged, "{what}");
            let kept = std::fs::read_dir(&app_dir).unwrap().filter(|f| f.as_ref().unwrap().file_name().to_string_lossy().contains(".damaged-"));
            assert!(kept.count() <= 4, "{what}: set aside more than once");
            steps += 1;
            if done_again {
                break;
            }
        }
        if done {
            break;
        }
    }
    assert!(steps > 30, "only {steps} power cuts");
}

#[test]
fn a_recovery_with_no_backup_survives_a_power_cut_too() {
    for power in 0.. {
        let app_dir = damaged_app_dir(&[]);
        POWER.set(power);
        let done = open_progress(&app_dir).is_ok();
        POWER.set(usize::MAX);
        assert_eq!(cards_after_start(&app_dir), 0);
        let notice = notice(&app_dir).unwrap();
        assert!(notice.what == "damaged" && Path::new(&notice.aside.unwrap()).exists(), "after {power} steps");
        if done {
            break;
        }
    }
}

/// A full disk, when there is a backup to go back to: Tilde says so and
/// doesn't start, rather than start with nothing.
#[test]
fn a_recovery_waits_for_room_on_the_disk() {
    let app_dir = damaged_app_dir(&[("tilde-auto-20260102-120000.zip", Some(3))]);
    let before = std::fs::read(user_db_path(&app_dir)).unwrap();
    // in the way of the file the backup is unpacked into
    let staged = app_dir.join("tilde_user.db.restore");
    std::fs::create_dir(&staged).unwrap();
    let err = open_progress(&app_dir).expect_err("started without the backup");
    assert!(err.contains("No se ha borrado nada"), "{err}");
    assert_eq!(std::fs::read(user_db_path(&app_dir)).unwrap(), before);
    assert!(notice(&app_dir).is_none(), "nothing has happened yet");
    std::fs::remove_dir(&staged).unwrap();
    assert_eq!(cards_after_start(&app_dir), 3);
}

#[test]
fn a_recovery_goes_on_numbering_where_it_was() {
    let app_dir = fresh_app_dir();
    let app = restarted(&app_dir);
    add_cards(&app, 1, 5);
    back_up(&app);
    drop(app);
    damage(&app_dir);
    let app = restarted(&app_dir);
    // the clock has been set back by a year, too
    deck::AHEAD.set(-365.0 * 86_400.0);
    add_cards(&app, 100, 1);
    back_up(&app);
    deck::AHEAD.set(0.0);
    drop(app);
    assert_eq!(Device::read(&app_dir).backups, 2);
    damage(&app_dir);
    assert_eq!(cards_after_start(&app_dir), 6);
}

#[test]
fn a_tilde_that_is_open_elsewhere_is_found_out_without_leave_to_write() {
    let app_dir = fresh_app_dir();
    let lock = lock_instance(&app_dir).unwrap().expect("a lock");
    assert!(lock_instance(&app_dir).is_err());
    #[cfg(unix)]
    {
        use std::os::unix::fs::PermissionsExt;
        std::fs::set_permissions(app_dir.join("tilde.lock"), std::fs::Permissions::from_mode(0o444)).unwrap();
        assert!(lock_instance(&app_dir).is_err(), "two Tildes on one progress");
    }
    drop(lock);
    assert!(lock_instance(&app_dir).unwrap().is_some());
}
