//! Recent projects, kept in an SQLite database next to the settings
//! (`<config>/SwiftEdit/Splice/recent.db`, Roaming on Windows). Entries
//! from older versions (the `recent` list in settings) move in once.

use crate::settings::RecentProject;
use rusqlite::{params, Connection};
use std::path::{Path, PathBuf};

/// How many projects the start window lists.
pub const LIMIT: usize = 12;

/// The database in the settings folder (opened on first use).
pub fn db() -> std::sync::MutexGuard<'static, RecentDb> {
    static DB: std::sync::OnceLock<std::sync::Mutex<RecentDb>> = std::sync::OnceLock::new();
    DB.get_or_init(|| std::sync::Mutex::new(RecentDb::open(&crate::settings::config_dir()))).lock().unwrap_or_else(|e| e.into_inner())
}

pub struct RecentDb {
    conn: Option<Connection>,
}

fn now() -> u64 {
    std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0)
}

impl RecentDb {
    /// Opens (or creates) the database in `dir`. Without it, recent
    /// projects are simply not remembered.
    pub fn open(dir: &Path) -> Self {
        let conn = std::fs::create_dir_all(dir).ok().and_then(|_| Connection::open(dir.join("recent.db")).ok());
        let conn = conn.filter(|c| {
            c.execute_batch(
                "CREATE TABLE IF NOT EXISTS recent (
                    path   TEXT PRIMARY KEY NOT NULL,
                    name   TEXT NOT NULL,
                    opened INTEGER NOT NULL
                 );
                 CREATE INDEX IF NOT EXISTS recent_opened ON recent (opened DESC);",
            )
            .map_err(|e| log::warn!("recent projects database: {e}"))
            .is_ok()
        });
        Self { conn }
    }

    /// The most recently opened projects, newest first.
    pub fn list(&self) -> Vec<RecentProject> {
        let Some(c) = &self.conn else { return Vec::new() };
        let Ok(mut stmt) = c.prepare("SELECT name, path, opened FROM recent ORDER BY opened DESC LIMIT ?1") else { return Vec::new() };
        stmt.query_map(params![LIMIT as i64], |r| {
            Ok(RecentProject { name: r.get(0)?, path: PathBuf::from(r.get::<_, String>(1)?), opened: r.get::<_, i64>(2)? as u64 })
        })
        .map(|rows| rows.filter_map(Result::ok).collect())
        .unwrap_or_default()
    }

    /// Records that `path` was opened or saved now.
    pub fn touch(&self, name: &str, path: &Path) {
        self.put(name, path, now());
    }

    fn put(&self, name: &str, path: &Path, opened: u64) {
        if let Some(c) = &self.conn {
            let sql = "INSERT INTO recent (path, name, opened) VALUES (?1, ?2, ?3)
                       ON CONFLICT(path) DO UPDATE SET name = excluded.name, opened = excluded.opened";
            if let Err(e) = c.execute(sql, params![path.to_string_lossy(), name, opened as i64]) {
                log::warn!("recent projects database: {e}");
            }
            // Keep the table small.
            let _ = c.execute("DELETE FROM recent WHERE path NOT IN (SELECT path FROM recent ORDER BY opened DESC LIMIT 100)", []);
        }
    }

    /// Forgets `path` (a project that moved, e.g. after an upgrade).
    pub fn remove(&self, path: &Path) {
        if let Some(c) = &self.conn {
            let _ = c.execute("DELETE FROM recent WHERE path = ?1", params![path.to_string_lossy()]);
        }
    }

    /// Moves entries of the old settings list in, keeping their times.
    pub fn import(&self, old: &[RecentProject]) {
        for r in old {
            self.put(&r.name, &r.path, r.opened);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn touch_list_remove() {
        let dir = std::env::temp_dir().join(format!("splice-recent-{}", std::process::id()));
        let db = RecentDb::open(&dir);
        db.import(&[RecentProject { name: "Old".into(), path: "C:/a".into(), opened: 5 }]);
        db.touch("New", Path::new("C:/b"));
        db.touch("Renamed", Path::new("C:/a"));
        let l = db.list();
        assert_eq!(l.len(), 2);
        assert_eq!(l.iter().find(|r| r.path == Path::new("C:/a")).unwrap().name, "Renamed");
        db.remove(Path::new("C:/a"));
        assert_eq!(db.list().len(), 1);
        drop(db);
        let _ = std::fs::remove_dir_all(&dir);
    }
}
