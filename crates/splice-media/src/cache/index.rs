//! `cache.db` (SQLite): which version of which source file each cache entry
//! was made from (path, size, change time).

use splice_db::{Db, Value};
use std::path::Path;

fn open(dir: &Path) -> Option<Db> {
    std::fs::create_dir_all(dir).ok()?;
    let c = Db::open(&dir.join(super::INDEX_FILE)).ok()?;
    c.busy_timeout(std::time::Duration::from_secs(2)).ok()?;
    c.batch(
        "CREATE TABLE IF NOT EXISTS entries (
           kind     TEXT    NOT NULL,   -- strip | peaks
           media    INTEGER NOT NULL,
           source   TEXT    NOT NULL,
           size     INTEGER NOT NULL,
           modified INTEGER NOT NULL,   -- source change time, Unix ms
           made     INTEGER NOT NULL,   -- Unix seconds
           PRIMARY KEY (kind, media)
         );
         PRAGMA user_version = 1;",
    )
    .ok()?;
    Some(c)
}

/// (size, change time in ms) of a file.
fn stamp(source: &Path) -> Option<(i64, i64)> {
    let m = std::fs::metadata(source).ok()?;
    let t = m.modified().ok()?.duration_since(std::time::UNIX_EPOCH).ok()?.as_millis() as i64;
    Some((m.len() as i64, t))
}

pub fn is_fresh(dir: &Path, kind: &str, media: u64, source: &Path) -> bool {
    let (Some(c), Some(now)) = (open(dir), stamp(source)) else { return false };
    let Ok(Some(row)) = c.query_row("SELECT source, size, modified FROM entries WHERE kind = ?1 AND media = ?2", &[kind.into(), (media as i64).into()]) else {
        return false;
    };
    match (row[0].text(), row[1].int(), row[2].int()) {
        (Some(s), Some(size), Some(modified)) => Path::new(s) == source && (size, modified) == now,
        _ => false,
    }
}

pub fn record(dir: &Path, kind: &str, media: u64, source: &Path) {
    let (Some(c), Some((size, modified))) = (open(dir), stamp(source)) else { return };
    let made = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(0, |d| d.as_secs() as i64);
    let _ = c.execute(
        "INSERT OR REPLACE INTO entries (kind, media, source, size, modified, made) VALUES (?1, ?2, ?3, ?4, ?5, ?6)",
        &[kind.into(), (media as i64).into(), Value::from(source.to_string_lossy().into_owned()), size.into(), modified.into(), made.into()],
    );
}
