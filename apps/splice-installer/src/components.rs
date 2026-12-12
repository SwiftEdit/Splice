//! Installable parts and which payload files belong to each.

use crate::payload::{Entry, Payload};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Part {
    Editor,
    Ffmpeg,
    Demo,
}

impl Part {
    pub fn of(e: &Entry) -> Part {
        if e.rel.starts_with("bin/") {
            Part::Ffmpeg
        } else if e.rel.starts_with("demo-media/") {
            Part::Demo
        } else {
            Part::Editor
        }
    }
}

pub struct Choices {
    pub ffmpeg: bool,
    pub demo: bool,
    pub desktop_shortcut: bool,
    pub menu_entry: bool,
    pub associate: bool,
    pub launch_after: bool,
}

impl Default for Choices {
    fn default() -> Self {
        Self { ffmpeg: true, demo: true, desktop_shortcut: true, menu_entry: true, associate: true, launch_after: true }
    }
}

impl Choices {
    pub fn wants(&self, e: &Entry) -> bool {
        match Part::of(e) {
            Part::Editor => true,
            Part::Ffmpeg => self.ffmpeg,
            Part::Demo => self.demo,
        }
    }

    pub fn total(&self, p: &Payload) -> u64 {
        p.size_of(|e| self.wants(e))
    }
}

pub fn mb(bytes: u64) -> String {
    if bytes >= 1 << 30 {
        format!("{:.2} GB", bytes as f64 / (1u64 << 30) as f64)
    } else {
        format!("{:.1} MB", bytes as f64 / (1u64 << 20) as f64)
    }
}

/// Per-user install folder (no administrator rights needed).
pub fn default_dir() -> std::path::PathBuf {
    if cfg!(windows) {
        dirs::data_local_dir().unwrap_or_default().join("Programs").join("Splice")
    } else if cfg!(target_os = "macos") {
        dirs::home_dir().unwrap_or_default().join("Applications").join("Splice")
    } else {
        dirs::data_local_dir().unwrap_or_default().join("splice")
    }
}

pub const EXE: &str = if cfg!(windows) { "splice.exe" } else { "splice" };
