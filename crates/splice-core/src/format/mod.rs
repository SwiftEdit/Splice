//! Splice Project Format v2 (the FADE project layout, split further). A
//! project is a folder; its name is the project's name:
//!
//! ```text
//! Summer Coast/
//! ├─ project.ron     name, format version, timeline list (RON)
//! ├─ project.lock    who has it open (removed on close)
//! ├─ library.db      media library and bins (SQLite)
//! ├─ Timelines/      one RON file per timeline, times in ticks
//! ├─ Media/          copied media, if the project keeps its own files
//! ├─ Backups/        recovery copies of unsaved changes (auto-save)
//! └─ Cache/          cache.db: filmstrip thumbnails; safe to delete
//! ```
//!
//! Format 1 was the single `.splice` JSON file; opening one upgrades it into
//! a project folder next to it and leaves the old file as it was. Exported
//! projects (`.spliceproj2`, see `export`) unpack into a new folder.
//! Every text file is written to a temporary file and renamed over the old
//! one, and the library is written in one transaction, so a crash never
//! leaves a half-written file. See `docs/project-format/`.

pub mod backups;
pub mod document;
pub mod export;
pub mod library;
pub mod lock;
pub mod marks;
pub mod ticks;
mod v1;

use crate::Project;
use std::path::{Path, PathBuf};

pub const FORMAT_VERSION: u32 = 2;
/// The oldest format this version opens (and upgrades).
pub const OLDEST_VERSION: u32 = 1;
pub const PROJECT_FILE: &str = "project.ron";
pub const LIBRARY_FILE: &str = "library.db";
pub const LOCK_FILE: &str = "project.lock";
pub const TIMELINES_DIR: &str = "Timelines";
pub const BACKUPS_DIR: &str = "Backups";
pub const CACHE_DIR: &str = "Cache";
/// The thumbnail cache inside `Cache/`.
pub const CACHE_FILE: &str = "cache.db";
pub use crate::package::MEDIA_DIR;
/// Format 1: one JSON file.
pub const LEGACY_EXTENSION: &str = "splice";

/// Why a project couldn't be opened or saved.
#[derive(Debug)]
pub enum Error {
    /// Neither a project folder, `project.ron`, `.splice` nor `.spliceproj2`.
    NotAProject,
    /// Written by a newer Splice.
    TooNew(u32),
    /// Open in another Splice window on this computer.
    InUse(u32),
    /// The project file or library is damaged.
    Damaged(String),
    Io(std::io::Error),
}

impl std::fmt::Display for Error {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::NotAProject => write!(f, "not a Splice project"),
            Self::TooNew(v) => write!(f, "made with a newer version of Splice (project format {v})"),
            Self::InUse(pid) => write!(f, "already open in another Splice window (process {pid})"),
            Self::Damaged(e) => write!(f, "damaged: {e}"),
            Self::Io(e) => write!(f, "{e}"),
        }
    }
}

impl std::error::Error for Error {}

impl From<std::io::Error> for Error {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}

/// What `open` found and did.
pub struct Opened {
    pub project: Project,
    /// A format 1 file that was upgraded into `project.path`.
    pub upgraded_from: Option<PathBuf>,
    /// An exported project that was unpacked into `project.path`.
    pub unpacked_from: Option<PathBuf>,
    /// Splice closed without saving last time: the newest recovery copy was
    /// opened instead of the saved project (saved when the user saves).
    pub recovered: Option<std::time::SystemTime>,
    /// Open on another computer too (the lock names it).
    pub open_elsewhere: Option<String>,
}

/// The project folder `path` points at: the folder itself or its
/// `project.ron`.
fn folder_of(path: &Path) -> Option<PathBuf> {
    if path.is_dir() && path.join(PROJECT_FILE).is_file() {
        return Some(path.to_path_buf());
    }
    (path.file_name().is_some_and(|n| n == PROJECT_FILE)).then(|| path.parent().map(Path::to_path_buf)).flatten()
}

fn has_ext(path: &Path, ext: &str) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case(ext))
}

/// Reads a project without changing anything on disk (format 1 files are
/// read as they are; exported projects can't be read this way).
pub fn load(path: &Path) -> Result<Project, Error> {
    if let Some(folder) = folder_of(path) {
        return document::read(&folder);
    }
    if has_ext(path, LEGACY_EXTENSION) {
        return v1::read(path);
    }
    Err(Error::NotAProject)
}

/// Opens a project for editing: a project folder, its `project.ron`, a
/// format 1 `.splice` file (upgraded into a folder next to it) or an
/// exported `.spliceproj2` (unpacked into a folder next to it).
pub fn open(path: &Path) -> Result<Opened, Error> {
    if has_ext(path, export::EXTENSION) {
        let parent = path.parent().unwrap_or(Path::new("."));
        let folder = export::unpack(path, parent, &|_| {})?;
        return Ok(Opened { project: document::read(&folder)?, upgraded_from: None, unpacked_from: Some(path.to_path_buf()), recovered: None, open_elsewhere: None });
    }
    if has_ext(path, LEGACY_EXTENSION) {
        let mut project = v1::read(path)?;
        let stem = path.file_stem().map_or_else(|| project.name.clone(), |s| s.to_string_lossy().into_owned());
        let folder = free_folder(path.parent().unwrap_or(Path::new(".")), &stem);
        save(&mut project, &folder)?;
        return Ok(Opened { project, upgraded_from: Some(path.to_path_buf()), unpacked_from: None, recovered: None, open_elsewhere: None });
    }
    let Some(folder) = folder_of(path) else { return Err(Error::NotAProject) };
    let mut opened = Opened { project: document::read(&folder)?, upgraded_from: None, unpacked_from: None, recovered: None, open_elsewhere: None };
    match lock::inspect(&folder) {
        lock::LockState::Held(info) if info.pid != std::process::id() => return Err(Error::InUse(info.pid)),
        lock::LockState::Elsewhere(info) => opened.open_elsewhere = Some(info.host),
        // Closed without releasing the lock: a crash. Unsaved changes?
        lock::LockState::Stale(_) | lock::LockState::Unreadable => {
            if let Some(b) = backups::newer_than_saved(&folder) {
                match std::fs::read_to_string(&b.path).map_err(Error::Io).and_then(|t| document::decode(&t, &folder)) {
                    Ok(p) => {
                        opened.project = p;
                        opened.recovered = Some(b.modified);
                    }
                    Err(e) => log::warn!("recovery copy {} unreadable: {e}", b.path.display()),
                }
            }
        }
        _ => {}
    }
    Ok(opened)
}

/// Writes `project` as a project folder at `folder` and points it there.
pub fn save(project: &mut Project, folder: &Path) -> Result<(), Error> {
    for dir in [MEDIA_DIR, BACKUPS_DIR, CACHE_DIR, TIMELINES_DIR] {
        std::fs::create_dir_all(folder.join(dir))?;
    }
    document::write(project, folder)?;
    project.path = Some(folder.to_path_buf());
    Ok(())
}

/// `parent/name`, or `parent/name 2`, … if that exists already.
pub fn free_folder(parent: &Path, name: &str) -> PathBuf {
    (1..=10_000)
        .map(|n| if n == 1 { parent.join(name) } else { parent.join(format!("{name} {n}")) })
        .find(|p| !p.exists())
        .unwrap_or_else(|| parent.join(name))
}

/// Writes `text` to `path` through a temporary file.
pub(crate) fn write_atomic(path: &Path, text: &str) -> std::io::Result<()> {
    let tmp = path.with_extension("tmp");
    std::fs::write(&tmp, text)?;
    std::fs::rename(tmp, path)
}

#[cfg(test)]
mod tests;
