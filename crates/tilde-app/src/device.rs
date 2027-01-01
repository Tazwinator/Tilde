//! What Tilde knows about the computer it runs on, in `device.json` next to
//! the progress and not in it: a restore or a reset must not point backups at
//! another machine's path, nor make one computer pass for another.

use serde::{Deserialize, Serialize};
use std::hash::{BuildHasher, Hasher};
use std::io::Write;
use std::path::{Path, PathBuf};

pub const FILE: &str = "device.json";

#[derive(Default, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Device {
    /// Tells this computer's backups from another one's in the same folder.
    /// Empty until the first backup.
    pub id: String,
    /// How many backups it has made, which is the number of the newest: their
    /// order has to hold when the clock is wrong.
    pub backups: u64,
    /// Where the player wants the backups, if not in Tilde's own folder.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub backup_dir: Option<String>,
    /// There is a backup of this computer's in that folder. If there is none
    /// any more, it isn't the same folder: a drive that was on that path isn't
    /// connected, and what is written there would land on another disk.
    pub backup_dir_used: bool,
    /// The file couldn't be read, so nobody knows any more which folder that
    /// was. Until one is chosen again.
    pub backup_dir_forgotten: bool,
    /// What a newer Tilde wrote, to leave it there.
    #[serde(flatten)]
    other: serde_json::Map<String, serde_json::Value>,
}

impl Device {
    pub fn read(app_dir: &Path) -> Device {
        let forgotten = |e: String| {
            eprintln!("could not read {FILE}: {e}");
            Device { backup_dir_forgotten: true, ..Device::default() }
        };
        match std::fs::read(app_dir.join(FILE)) {
            Ok(bytes) => serde_json::from_slice(&bytes).unwrap_or_else(|e| forgotten(e.to_string())),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => Device::default(),
            Err(e) => forgotten(e.to_string()),
        }
    }

    pub fn save(&self, app_dir: &Path) -> std::io::Result<()> {
        write_whole(&app_dir.join(FILE), &serde_json::to_vec_pretty(self)?)
    }

    pub fn needs_id(&mut self) {
        if self.id.is_empty() {
            self.id = format!("{:08x}", random() as u32);
        }
    }

    pub fn chosen(&self) -> Option<PathBuf> {
        self.backup_dir.as_ref().map(PathBuf::from)
    }
}

/// Any number, from the system's own randomness: two computers must not come
/// up with the same.
pub fn random() -> u64 {
    std::hash::RandomState::new().build_hasher().finish()
}

/// What the player calls this computer.
pub fn name() -> Option<String> {
    let said = std::env::var("COMPUTERNAME")
        .or_else(|_| std::fs::read_to_string("/proc/sys/kernel/hostname"))
        .ok()
        .or_else(|| String::from_utf8(std::process::Command::new("hostname").output().ok()?.stdout).ok())?;
    Some(said.trim().to_owned()).filter(|name| !name.is_empty())
}

/// Replaces a file in one go: after a power cut there is the old one or the
/// new one, never half of it.
pub fn write_whole(path: &Path, bytes: &[u8]) -> std::io::Result<()> {
    let mut tmp = path.as_os_str().to_owned();
    tmp.push(".tmp");
    let mut file = std::fs::File::create(&tmp)?;
    file.write_all(bytes)?;
    file.sync_all()?;
    drop(file);
    std::fs::rename(&tmp, path)?;
    sync_folder_of(path);
    Ok(())
}

/// Makes a file that was just renamed stay renamed through a power cut. Its
/// own `sync_all` covers what is in it, not where it is. Where a folder can't
/// be opened (on Windows), the file system sees to it.
pub fn sync_folder_of(path: &Path) {
    #[cfg(unix)]
    if let Some(folder) = path.parent() {
        if let Err(e) = std::fs::File::open(folder).and_then(|folder| folder.sync_all()) {
            eprintln!("could not sync {}: {e}", folder.display());
        }
    }
    #[cfg(not(unix))]
    let _ = path;
}

#[cfg(test)]
mod tests {
    use super::*;

    fn dir(name: &str) -> PathBuf {
        let dir = std::env::temp_dir().join(format!("tilde_device_{name}_{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        dir
    }

    #[test]
    fn what_another_version_wrote_is_kept() {
        let dir = dir("other");
        std::fs::write(dir.join(FILE), r#"{"backupDir":"/mnt/usb","fromTheFuture":[1,2]}"#).unwrap();
        let mut device = Device::read(&dir);
        assert_eq!(device.chosen(), Some(PathBuf::from("/mnt/usb")));
        assert!(!device.backup_dir_forgotten && device.id.is_empty());
        device.needs_id();
        let id = device.id.clone();
        device.needs_id();
        assert!(device.id == id && id.len() == 8, "{id}");
        device.save(&dir).unwrap();
        let text = std::fs::read_to_string(dir.join(FILE)).unwrap();
        assert!(text.contains("fromTheFuture") && text.contains(&id) && text.contains("/mnt/usb"), "{text}");
        assert!(!dir.join("device.json.tmp").exists());
    }

    #[test]
    fn a_file_that_cannot_be_read_is_not_taken_for_no_file() {
        let dir = dir("broken");
        assert!(!Device::read(&dir).backup_dir_forgotten, "there is no file yet");
        for broken in ["", "{\"backupDir\":\"/mnt/u", "[]"] {
            std::fs::write(dir.join(FILE), broken).unwrap();
            assert!(Device::read(&dir).backup_dir_forgotten, "{broken:?}");
        }
    }

    #[test]
    fn two_computers_never_get_the_same_id() {
        let ids: std::collections::HashSet<u64> = (0..100).map(|_| random()).collect();
        assert_eq!(ids.len(), 100);
    }

    #[test]
    fn this_computer_has_a_name() {
        // not on every build machine, but where there is one it has no line break in it
        assert!(name().is_none_or(|name| name.trim() == name && !name.is_empty()));
    }
}
