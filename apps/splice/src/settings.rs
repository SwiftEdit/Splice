//! Persistent user settings: preferences in `settings.ron`, recent
//! projects in `recent.db` (SQLite, see `crate::recent`).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecentProject {
    pub name: String,
    pub path: PathBuf,
    pub opened: u64,
}

#[derive(Clone, Debug, Default, Serialize, Deserialize)]
pub struct AppSettings {
    /// Recent projects, newest first: a copy of `recent.db`. Older
    /// versions kept them in the settings file; they move to the database
    /// on load and are not written back.
    #[serde(default, skip_serializing)]
    pub recent: Vec<RecentProject>,
    #[serde(default)]
    pub prefs: crate::prefs::Prefs,
    /// Random installation ID for staged rollouts; never leaves this
    /// computer (see `crate::rollout`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub rollout_id: Option<uuid::Uuid>,
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("SwiftEdit").join("Splice")
}

/// Where generated media (titles, solids) and new projects live.
pub fn documents_dir() -> PathBuf {
    dirs::document_dir().unwrap_or_else(std::env::temp_dir).join("Splice Projects")
}

impl AppSettings {
    /// `settings.ron` (an old `settings.json` is migrated).
    pub fn load() -> Self {
        let mut s: Self = splice_core::config_file::load(&config_dir(), "settings").unwrap_or_default();
        let db = crate::recent::db();
        if !s.recent.is_empty() {
            db.import(&s.recent);
            s.save();
        }
        s.recent = db.list();
        s
    }

    pub fn save(&self) {
        let _ = splice_core::config_file::save(&config_dir(), "settings", self);
    }

    pub fn touch_recent(&mut self, name: &str, path: PathBuf) {
        let db = crate::recent::db();
        db.touch(name, &path);
        self.recent = db.list();
    }

    /// Drops a project from Recent Projects (it moved or was upgraded).
    pub fn forget_recent(&mut self, path: &std::path::Path) {
        let db = crate::recent::db();
        db.remove(path);
        self.recent = db.list();
    }
}
