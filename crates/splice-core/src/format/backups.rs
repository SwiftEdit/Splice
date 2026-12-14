//! Recovery copies in `Backups/`: unsaved changes written by auto-save, so
//! a crash loses at most a few minutes of work. They never replace
//! `project.ron`; only Save does. Same format as `project.ron`.

use super::{write_atomic, BACKUPS_DIR, PROJECT_FILE};
use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

/// Recovery copies kept per project; older ones are deleted.
pub const KEEP: usize = 20;
const PREFIX: &str = "recovery-";

#[derive(Clone, Debug, PartialEq, Eq)]
pub struct Backup {
    pub path: PathBuf,
    pub modified: SystemTime,
}

/// Writes a recovery copy of the project file text; prunes beyond `KEEP`.
pub fn write(folder: &Path, text: &str) -> std::io::Result<Backup> {
    let dir = folder.join(BACKUPS_DIR);
    std::fs::create_dir_all(&dir)?;
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map_or(0, |d| d.as_millis());
    let path = (1..).map(|n| if n == 1 { dir.join(format!("{PREFIX}{ms}.ron")) } else { dir.join(format!("{PREFIX}{ms}-{n}.ron")) }).find(|p| !p.exists()).unwrap_or_default();
    write_atomic(&path, text)?;
    for old in list(folder).into_iter().skip(KEEP) {
        let _ = std::fs::remove_file(old.path);
    }
    let modified = std::fs::metadata(&path).and_then(|m| m.modified()).unwrap_or_else(|_| SystemTime::now());
    Ok(Backup { path, modified })
}

/// Recovery copies, newest first.
pub fn list(folder: &Path) -> Vec<Backup> {
    let Ok(entries) = std::fs::read_dir(folder.join(BACKUPS_DIR)) else { return Vec::new() };
    let mut v: Vec<Backup> = entries
        .filter_map(Result::ok)
        .filter(|e| {
            let n = e.file_name().to_string_lossy().into_owned();
            n.starts_with(PREFIX) && n.ends_with(".ron")
        })
        .filter_map(|e| Some(Backup { path: e.path(), modified: e.metadata().ok()?.modified().ok()? }))
        .collect();
    v.sort_by(|a, b| b.modified.cmp(&a.modified).then(b.path.cmp(&a.path)));
    v
}

/// The newest recovery copy, if newer than the saved `project.ron`.
pub fn newer_than_saved(folder: &Path) -> Option<Backup> {
    let saved = std::fs::metadata(folder.join(PROJECT_FILE)).and_then(|m| m.modified()).ok()?;
    list(folder).into_iter().next().filter(|b| b.modified > saved)
}

/// Deletes recovery copies newer than the save (changes the user chose not
/// to keep).
pub fn discard_unsaved(folder: &Path) {
    let saved = std::fs::metadata(folder.join(PROJECT_FILE)).and_then(|m| m.modified()).ok();
    for b in list(folder) {
        if saved.is_none_or(|s| b.modified > s) {
            let _ = std::fs::remove_file(b.path);
        }
    }
}
