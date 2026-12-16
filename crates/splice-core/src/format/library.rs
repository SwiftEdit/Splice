//! `library.db`: the media library (SQLite). Media paths are relative when
//! the file is inside the project folder. Schema version in
//! `PRAGMA user_version`; early format 2 folders had `library.ron`, which
//! is read once and replaced on the next save.

use super::{Error, LIBRARY_FILE};
use crate::MediaInfo;
use splice_db::{Db, Value};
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

fn sql(e: splice_db::Error) -> Error {
    Error::Damaged(format!("{LIBRARY_FILE}: {e}"))
}

fn open(folder: &Path) -> Result<Db, Error> {
    let c = Db::open(&folder.join(LIBRARY_FILE)).map_err(sql)?;
    let v = c.query_row("PRAGMA user_version", &[]).map_err(sql)?.and_then(|r| r.first().and_then(Value::int)).unwrap_or(0);
    if v > SCHEMA_VERSION as i64 {
        return Err(Error::Damaged(format!("{LIBRARY_FILE} is from a newer version of Splice")));
    }
    c.batch(SCHEMA).map_err(sql)?;
    c.batch(&format!("PRAGMA user_version = {SCHEMA_VERSION}")).map_err(sql)?;
    Ok(c)
}

/// Replaces the library in `folder` (one transaction: all or nothing).
pub fn write(folder: &Path, lib: &Library) -> Result<(), Error> {
    let c = open(folder)?;
    let mut infos = Vec::with_capacity(lib.media.len());
    for m in &lib.media {
        infos.push(crate::config_file::to_string(m).map_err(Error::Io)?);
    }
    c.transaction(|t| {
        t.batch("DELETE FROM bins; DELETE FROM media;")?;
        for (i, b) in lib.bins.iter().enumerate() {
            t.execute("INSERT OR IGNORE INTO bins (position, name) VALUES (?1, ?2)", &[(i as i64).into(), b.as_str().into()])?;
        }
        for (m, info) in lib.media.iter().zip(infos) {
            let path = m.path.to_string_lossy().into_owned();
            let managed = path.starts_with(&format!("{}/", super::MEDIA_DIR));
            t.execute(
                "INSERT OR REPLACE INTO media (id, path, managed, name, kind, bin, info) VALUES (?1, ?2, ?3, ?4, ?5, ?6, ?7)",
                &[(m.id.0 as i64).into(), path.into(), managed.into(), m.name.as_str().into(), format!("{:?}", m.kind).into(), m.bin.as_str().into(), info.into()],
            )?;
        }
        Ok(())
    })
    .map_err(sql)?;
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
    let text = |v: &Value| v.text().map(str::to_string).ok_or_else(|| Error::Damaged(format!("{LIBRARY_FILE}: text expected")));
    let bins = c.query("SELECT name FROM bins ORDER BY position", &[]).map_err(sql)?.iter().map(|r| text(&r[0])).collect::<Result<Vec<_>, _>>()?;
    let rows = c.query("SELECT path, info FROM media ORDER BY id", &[]).map_err(sql)?;
    let mut media = Vec::with_capacity(rows.len());
    for r in rows {
        let (path, info) = (text(&r[0])?, text(&r[1])?);
        let mut m: MediaInfo = ron::from_str(&info).map_err(|e| Error::Damaged(format!("{LIBRARY_FILE}: {e}")))?;
        m.path = path.into();
        media.push(m);
    }
    Ok(Library { bins, media })
}
