//! Puts the automatic backups where they go, on a thread of its own: the
//! folder may be on a drive that takes a minute, or never answers, and no
//! session waits for that.

use crate::backup::{self, Copy, Kind, Written};
use crate::{deck, Locked};
use rusqlite::Connection;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Condvar, Mutex, MutexGuard};
use std::time::Duration;
use tilde_core::types::BackupProblem;

pub struct Keeper {
    app_dir: PathBuf,
    work: Mutex<Work>,
    idle: Condvar,
    /// Held by whoever writes into the backup folder: one at a time, so that
    /// their numbers are in order.
    folder: Mutex<()>,
    /// Why the latest automatic backup failed, until a write into the backup
    /// folder works again. In memory only: the next one sets it anew.
    problem: Mutex<Option<BackupProblem>>,
    /// What the progress looked like in the newest backup (`backup::mark`).
    /// Not known until `found`.
    kept: Mutex<Option<String>>,
}

#[derive(Default)]
struct Work {
    /// The next one to be written. A newer one takes its place if it is still
    /// waiting: everything is in that one too.
    next: Option<Copy>,
    running: bool,
}

/// The right to write into the backup folder.
///
/// Waiting for it can take as long as the drive does, so it is asked for
/// before any other lock.
pub struct Turn<'a> {
    keeper: &'a Keeper,
    _folder: MutexGuard<'a, ()>,
}

impl Keeper {
    pub fn new(app_dir: &Path) -> Arc<Keeper> {
        Arc::new(Keeper {
            app_dir: app_dir.to_path_buf(),
            work: Mutex::default(),
            idle: Condvar::new(),
            folder: Mutex::default(),
            problem: Mutex::default(),
            kept: Mutex::default(),
        })
    }

    pub fn problem(&self) -> Option<BackupProblem> {
        self.problem.locked().clone()
    }

    /// Something that stood in the way is over.
    pub fn no_problem(&self) {
        *self.problem.locked() = None;
    }

    /// Takes an automatic backup. Only the copying is done here; the caller
    /// has the progress locked. Nobody asked for it, so nobody is waiting for
    /// an answer: if it fails, Settings says so.
    pub fn back_up(self: &Arc<Self>, user: &Connection) {
        // A backup of nothing would only push others out.
        if !backup::anything_in(user) {
            return;
        }
        let copy = match backup::copy(user, Kind::Auto) {
            Ok(copy) => copy,
            Err(e) => return self.failed(e, false),
        };
        *self.kept.locked() = Some(backup::mark(user));
        let mut work = self.work.locked();
        work.next = Some(copy);
        if std::mem::replace(&mut work.running, true) {
            return;
        }
        drop(work);
        let keeper = Arc::clone(self);
        let started = std::thread::Builder::new().name("backup".into()).spawn(move || keeper.run());
        if let Err(e) = started {
            // Not here instead: the caller has the progress locked, and whoever
            // has the folder may be waiting for it. It goes with the next one.
            self.work.locked().running = false;
            self.failed(format!("No se pudo escribir la copia: {e}"), false);
        }
    }

    /// An automatic backup, if there is anything new since the last one: the
    /// session that was going to end with it may have been left halfway.
    pub fn back_up_if_owed(self: &Arc<Self>, user: &Connection) {
        let kept = self.kept.locked().clone();
        if kept.is_some_and(|kept| kept != backup::mark(user)) {
            self.back_up(user);
        }
    }

    /// What is in the newest backup there is, when Tilde starts.
    pub fn found(&self, mark: String) {
        self.kept.locked().get_or_insert(mark);
    }

    fn run(&self) {
        // whatever happens in here, the next backup gets a thread again
        struct Done<'a>(&'a Keeper);
        impl Drop for Done<'_> {
            fn drop(&mut self) {
                if std::thread::panicking() {
                    self.0.work.locked().running = false;
                    self.0.idle.notify_all();
                }
            }
        }
        let _done = Done(self);
        loop {
            let turn = self.turn();
            let next = {
                let mut work = self.work.locked();
                if work.next.is_none() {
                    work.running = false;
                    self.idle.notify_all();
                    return;
                }
                work.next.take()
            };
            if let Some(copy) = next {
                turn.put_auto(&copy);
            }
        }
    }

    pub fn turn(&self) -> Turn<'_> {
        Turn { keeper: self, _folder: self.folder.locked() }
    }

    /// Waits until every backup is written, but no longer than that.
    pub fn wait(&self, most: Duration) {
        let work = self.work.locked();
        let _ = self.idle.wait_timeout_while(work, most, |work| work.running);
    }

    fn failed(&self, message: String, elsewhere: bool) {
        eprintln!("automatic backup failed: {message}");
        if !elsewhere {
            // so the next session starts with another try
            *self.kept.locked() = Some(String::new());
        }
        *self.problem.locked() = Some(BackupProblem { message, at: deck::now() as i64, elsewhere });
    }
}

impl Turn<'_> {
    /// Writes the automatic backup that is still waiting, if there is one:
    /// what comes next must have a higher number. The caller has the progress
    /// locked, so no other gets in between.
    pub fn flush(&self) {
        let next = self.keeper.work.locked().next.take();
        if let Some(copy) = next {
            self.put_auto(&copy);
        }
    }

    fn put_auto(&self, copy: &Copy) {
        match backup::put(copy, &self.keeper.app_dir) {
            Ok(written) => self.worked(&written),
            Err(e) => self.keeper.failed(e, false),
        }
    }

    /// A backup was written. If it is where it should be, whatever stopped the
    /// last one is over.
    pub fn worked(&self, written: &Written) {
        match &written.trouble {
            None => self.keeper.no_problem(),
            Some(e) => self.keeper.failed(e.clone(), true),
        }
    }
}
