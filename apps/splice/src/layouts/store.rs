//! User speaker-layout presets, stored in `speaker-layouts.json`.

use crate::settings::config_dir;
use serde::{Deserialize, Serialize};
use splice_core::ChannelLayout;
use std::sync::Mutex;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct UserLayout {
    pub name: String,
    pub layout: ChannelLayout,
}

static STORE: Mutex<Option<Vec<UserLayout>>> = Mutex::new(None);

fn with<T>(f: impl FnOnce(&mut Vec<UserLayout>) -> T) -> T {
    let mut guard = STORE.lock().unwrap_or_else(|e| e.into_inner());
    let list = guard.get_or_insert_with(|| {
        std::fs::read_to_string(config_dir().join("speaker-layouts.json"))
            .ok()
            .and_then(|t| serde_json::from_str(&t).ok())
            .unwrap_or_default()
    });
    f(list)
}

fn persist(list: &[UserLayout]) {
    let _ = std::fs::create_dir_all(config_dir());
    if let Ok(json) = serde_json::to_string_pretty(list) {
        let _ = std::fs::write(config_dir().join("speaker-layouts.json"), json);
    }
}

pub fn user_layouts() -> Vec<UserLayout> {
    with(|l| l.clone())
}

/// Adds or replaces (same name) a user preset.
pub fn save_user(name: &str, layout: ChannelLayout) {
    with(|l| {
        l.retain(|u| u.name != name);
        l.push(UserLayout { name: name.to_string(), layout });
        persist(l);
    });
}

pub fn remove_user(name: &str) {
    with(|l| {
        l.retain(|u| u.name != name);
        persist(l);
    });
}

/// User preset name if one matches, else the built-in / generic name.
pub fn display_name(layout: ChannelLayout) -> String {
    if let Some(n) = layout.preset_name() {
        return n.to_string();
    }
    with(|l| l.iter().find(|u| u.layout == layout).map(|u| u.name.clone())).unwrap_or_else(|| layout.name())
}
