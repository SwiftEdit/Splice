//! Persistent user settings (recent projects, cache size …).

use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct RecentProject {
    pub name: String,
    pub path: PathBuf,
    pub opened: u64,
}

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct AppSettings {
    pub recent: Vec<RecentProject>,
    pub cache_gb: f32,
    pub lookahead_secs: f32,
    #[serde(default = "yes")]
    pub viewer_snap: bool,
}

fn yes() -> bool {
    true
}

impl Default for AppSettings {
    fn default() -> Self {
        Self { recent: Vec::new(), cache_gb: 2.0, lookahead_secs: 4.0, viewer_snap: true }
    }
}

pub fn config_dir() -> PathBuf {
    dirs::config_dir().unwrap_or_else(std::env::temp_dir).join("SwiftEdit").join("Splice")
}

/// Where generated media (titles, solids) and new projects live.
pub fn documents_dir() -> PathBuf {
    dirs::document_dir().unwrap_or_else(std::env::temp_dir).join("Splice Projects")
}

impl AppSettings {
    pub fn load() -> Self {
        std::fs::read_to_string(config_dir().join("settings.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    }

    pub fn save(&self) {
        let dir = config_dir();
        let _ = std::fs::create_dir_all(&dir);
        if let Ok(json) = serde_json::to_string_pretty(self) {
            let _ = std::fs::write(dir.join("settings.json"), json);
        }
    }

    pub fn touch_recent(&mut self, name: &str, path: PathBuf) {
        self.recent.retain(|r| r.path != path);
        let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(0);
        self.recent.insert(0, RecentProject { name: name.into(), path, opened: now });
        self.recent.truncate(12);
        self.save();
    }
}
