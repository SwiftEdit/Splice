//! `project.lock`: who has a project open. The file names the computer and
//! process; on the same computer Splice can tell whether that process still
//! runs. If it doesn't, Splice closed without releasing it (a crash).

use super::{write_atomic, LOCK_FILE};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};
use sysinfo::{Pid, ProcessRefreshKind, ProcessesToUpdate, System};

#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub struct LockInfo {
    pub host: String,
    pub pid: u32,
    /// Process start (Unix seconds), so a reused process ID isn't mistaken
    /// for the original process.
    pub process_started: u64,
    /// When the project was opened (Unix seconds).
    pub opened: u64,
    pub app_version: String,
}

#[derive(Clone, Debug, PartialEq, Eq)]
pub enum LockState {
    /// Nobody has it open.
    Free,
    /// Left by a Splice that is gone: it crashed or was killed.
    Stale(LockInfo),
    /// Open in a running Splice on this computer.
    Held(LockInfo),
    /// Open on another computer (shared drive); can't tell if it still is.
    Elsewhere(LockInfo),
    /// Can't be read; treated like a stale lock.
    Unreadable,
}

pub fn host_name() -> String {
    System::host_name().unwrap_or_default()
}

fn start_time(pid: u32) -> Option<u64> {
    let mut sys = System::new().ok()?;
    let pid = Pid::from_u32(pid);
    sys.refresh_processes_specifics(ProcessesToUpdate::Some(&[pid]), true, ProcessRefreshKind::nothing());
    sys.process(pid).map(|p| p.start_time())
}

/// What the lock file of the project in `folder` says.
pub fn inspect(folder: &Path) -> LockState {
    let text = match std::fs::read_to_string(folder.join(LOCK_FILE)) {
        Ok(t) => t,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return LockState::Free,
        Err(_) => return LockState::Unreadable,
    };
    let Ok(info) = ron::from_str::<LockInfo>(&text) else { return LockState::Unreadable };
    if info.host != host_name() {
        LockState::Elsewhere(info)
    } else if start_time(info.pid) == Some(info.process_started) {
        LockState::Held(info)
    } else {
        LockState::Stale(info)
    }
}

/// Holds a project's lock; removes the file when dropped.
#[derive(Debug)]
pub struct LockGuard {
    folder: PathBuf,
}

impl LockGuard {
    /// Writes the lock for this process (replacing a stale one).
    pub fn acquire(folder: &Path) -> std::io::Result<Self> {
        let pid = std::process::id();
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs());
        let info = LockInfo { host: host_name(), pid, process_started: start_time(pid).unwrap_or(0), opened: now, app_version: env!("CARGO_PKG_VERSION").into() };
        write_atomic(&folder.join(LOCK_FILE), &crate::config_file::to_string(&info)?)?;
        Ok(Self { folder: folder.to_path_buf() })
    }

    pub fn folder(&self) -> &Path {
        &self.folder
    }
}

impl Drop for LockGuard {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(self.folder.join(LOCK_FILE));
    }
}
