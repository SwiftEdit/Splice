//! User preferences (Settings window). Saved with the app settings.

use serde::{Deserialize, Serialize};

/// The UI toolkit that draws the windows.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq, Serialize, Deserialize)]
pub enum Graphics {
    #[default]
    Gpui,
    Egui,
}

impl Graphics {
    pub const ALL: [Graphics; 2] = [Graphics::Gpui, Graphics::Egui];

    pub fn label(self) -> &'static str {
        match self {
            Graphics::Gpui => "GPUI",
            Graphics::Egui => "egui",
        }
    }

    /// `SPLICE_GRAPHICS=egui|gpui` overrides the saved choice.
    pub fn from_env() -> Option<Self> {
        match std::env::var("SPLICE_GRAPHICS").ok()?.to_ascii_lowercase().as_str() {
            "gpui" => Some(Graphics::Gpui),
            "egui" => Some(Graphics::Egui),
            _ => None,
        }
    }
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
#[serde(default)]
pub struct Prefs {
    // General
    pub open_maximized: bool,
    /// Minutes between automatic saves of saved projects (0 = off).
    pub autosave_minutes: u32,
    // Interface
    /// UI toolkit used at start-up (takes effect after a restart).
    pub graphics: Graphics,
    /// Size of all text and controls (1.0 = 100 %).
    pub ui_scale: f32,
    pub header_width: f32,
    pub status_info: bool,
    // Timeline
    pub video_track_h: f32,
    pub audio_track_h: f32,
    pub surround_track_h: f32,
    pub thumbnails: bool,
    pub waveforms: bool,
    pub snapping: bool,
    pub follow_playhead: bool,
    pub cache_line: bool,
    // Viewer
    pub viewer_snap: bool,
    pub safe_areas: bool,
    // Playback
    pub cache_gb: f32,
    pub lookahead_secs: f32,
    /// Preview picture height (540, 720 or 1080).
    pub preview_height: u32,
    /// 0 = automatic.
    pub decode_threads: u32,
    // Audio
    pub scrub_audio: bool,
}

impl Default for Prefs {
    fn default() -> Self {
        Self {
            open_maximized: true,
            autosave_minutes: 5,
            graphics: Graphics::default(),
            ui_scale: 1.0,
            header_width: 206.0,
            status_info: true,
            video_track_h: 60.0,
            audio_track_h: 60.0,
            surround_track_h: 72.0,
            thumbnails: true,
            waveforms: true,
            snapping: true,
            follow_playhead: true,
            cache_line: true,
            viewer_snap: true,
            safe_areas: false,
            cache_gb: 2.0,
            lookahead_secs: 4.0,
            preview_height: 540,
            decode_threads: 0,
            scrub_audio: true,
        }
    }
}

impl Prefs {
    /// Engine settings for a project that is being opened.
    pub fn engine(&self) -> splice_engine::EngineSettings {
        let mut s = splice_engine::EngineSettings {
            cache_bytes: (crate::ram::clamp(self.cache_gb) * (1u64 << 30) as f32) as usize,
            lookahead_secs: self.lookahead_secs as f64,
            ..Default::default()
        };
        if self.decode_threads > 0 {
            s.decode_threads = self.decode_threads as usize;
        }
        let h = self.preview_height.clamp(360, 2160);
        s.proxy_max = (h * 16 / 9, h);
        s
    }
}
