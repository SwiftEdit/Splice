//! Persistent user settings: recent projects and preferences.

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
    #[serde(default)]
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
        splice_core::config_file::load(&config_dir(), "settings").unwrap_or_default()
    }

    pub fn save(&self) {
        let _ = splice_core::config_file::save(&config_dir(), "settings", self);
    }

    pub fn touch_recent(&mut self, name: &str, path: PathBuf) {
        self.recent.retain(|r| r.path != path);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        self.recent.insert(0, RecentProject { name: name.into(), path, opened: now });
        self.recent.truncate(12);
        self.save();
    }
}
