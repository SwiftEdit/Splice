//! `library.db`: the media library (SQLite). Media paths are relative when
//! the file is inside the project folder. Schema version in
//! `PRAGMA user_version`; early format 2 folders had `library.ron`, which
//! is read once and replaced on the next save.

use super::{Error, LIBRARY_FILE};
use crate::MediaInfo;
use rusqlite::{params, Connection};
use serde::Deserialize;
use std::path::Path;

pub const SCHEMA_VERSION: i32 = 1;
/// The library of early format 2 folders.
const OLD_LIBRARY_FILE: &str = "library.ron";

const SCHEMA: &str = "
CREATE TABLE IF NOT EXISTS bins (
  position INTEGER PRIMARY KEY,
  name     TEXT NOT NULL UNIQUE
);
CREATE TABLE IF NOT EXISTS media (
  id      INTEGER PRIMARY KEY,
  path    TEXT    NOT NULL,   -- relative if inside the project folder
  managed INTEGER NOT NULL,   -- 1: under Media/ (the project owns the file)
  name    TEXT    NOT NULL,
  kind    TEXT    NOT NULL,   -- Video | Audio | Image
  bin     TEXT    NOT NULL,
  info    TEXT    NOT NULL    -- the full media info (RON)
);";

/// Bins and media as stored.
#[derive(Default, Deserialize)]
pub struct Library {
    #[serde(default)]
    pub bins: Vec<String>,
    #[serde(default)]
    pub media: Vec<MediaInfo>,
}

fn sql(e: rusqlite::Error) -> Error {
    Error::Damaged(format!("{LIBRARY_FILE}: {e}"))
}

fn open(folder: &Path) -> Result<Connection, Error> {
    let c = Connection::open(folder.join(LIBRARY_FILE)).map_err(sql)?;
    let v: i32 = c.query_row("PRAGMA user_version", [], |r| r.get(0)).map_err(sql)?;
    if v > SCHEMA_VERSION {
        return Err(Error::Damaged(format!("{LIBRARY_FILE} is from a newer version of Splice")));
    }
    c.execute_batch(SCHEMA).map_err(sql)?;
    c.pragma_update(None, "user_version", SCHEMA_VERSION).map_err(sql)?;
    Ok(c)
}

/// Replaces the library in `folder` (one transaction: all or nothing).
pub fn write(folder: &Path, lib: &Library) -> Result<(), Error> {
    let mut c = open(folder)?;
    let t = c.transaction().map_err(sql)?;
    t.execute_batch("DELETE FROM bins; DELETE FROM media;").map_err(sql)?;
    for (i, b) in lib.bins.iter().enumerate() {
        t.execute("INSERT OR IGNORE INTO bins (position, name) VALUES (?1, ?2)", params![i as i64, b]).map_err(sql)?;
    }
    for m in &lib.media {
        let info = crate::config_file::to_string(m).map_err(Error::Io)?;
        let path = m.path.to_string_lossy();
        let managed = path.starts_with(&format!("{}/", super::MEDIA_DIR));
        t.execute(
            "INSERT OR REPLACE INTO media (id, path, managed, name, kind, bin, info) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
            params![m.id.0 as i64, path, managed, m.name, format!("{:?}", m.kind), m.bin, info],
        )
        .map_err(sql)?;
    }
    t.commit().map_err(sql)?;
    // The early format 2 library is replaced.
    let _ = std::fs::remove_file(folder.join(OLD_LIBRARY_FILE));
    Ok(())
}

/// Reads the library of `folder` (none yet: empty).
pub fn read(folder: &Path) -> Result<Library, Error> {
    if !folder.join(LIBRARY_FILE).is_file() {
        return match std::fs::read_to_string(folder.join(OLD_LIBRARY_FILE)) {
            Ok(text) => ron::from_str(&text).map_err(|e| Error::Damaged(format!("{OLD_LIBRARY_FILE}: {e}"))),
            Err(_) => Ok(Library::default()),
        };
    }
    let c = open(folder)?;
    let bins = c
        .prepare("SELECT name FROM bins ORDER BY position")
        .and_then(|mut s| s.query_map([], |r| r.get::<_, String>(0))?.collect::<Result<Vec<_>, _>>())
        .map_err(sql)?;
    let rows = c
        .prepare("SELECT path, info FROM media ORDER BY id")
        .and_then(|mut s| s.query_map([], |r| Ok((r.get::<_, String>(0)?, r.get::<_, String>(1)?)))?.collect::<Result<Vec<_>, _>>())
        .map_err(sql)?;
    let mut media = Vec::with_capacity(rows.len());
    for (path, info) in rows {
        let mut m: MediaInfo = ron::from_str(&info).map_err(|e| Error::Damaged(format!("{LIBRARY_FILE}: {e}")))?;
        m.path = path.into();
        media.push(m);
    }
    Ok(Library { bins, media })
}
