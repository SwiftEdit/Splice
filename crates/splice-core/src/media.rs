use crate::{ChannelLayout, FrameRate, MediaId};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize)]
pub enum MediaKind {
    Video,
    Audio,
    Image,
}

/// Everything the editor knows about an imported file.
#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct MediaInfo {
    pub id: MediaId,
    pub path: PathBuf,
    pub name: String,
    pub kind: MediaKind,
    /// Duration in seconds (images: 0).
    pub duration: f64,
    pub width: u32,
    pub height: u32,
    pub fps: Option<FrameRate>,
    pub audio_channels: u32,
    pub video_codec: String,
    pub audio_codec: String,
    pub file_size: u64,
    /// Bin (folder) in the media pool.
    #[serde(default = "default_bin")]
    pub bin: String,
}

fn default_bin() -> String {
    "Master".into()
}

/// Default length of a still image dropped on the timeline.
pub const STILL_SECONDS: f64 = 5.0;

impl MediaInfo {
    pub fn has_video(&self) -> bool {
        self.kind != MediaKind::Audio && self.width > 0
    }

    pub fn has_audio(&self) -> bool {
        self.audio_channels > 0
    }

    pub fn audio_layout(&self) -> ChannelLayout {
        ChannelLayout::from_channels(self.audio_channels as usize)
    }

    /// Length in timeline frames (`None` = unlimited, e.g. stills).
    pub fn max_frames(&self, rate: FrameRate) -> Option<i64> {
        (self.kind != MediaKind::Image).then(|| rate.secs_to_frame(self.duration).max(1))
    }

    /// Default length when placed on a timeline.
    pub fn default_frames(&self, rate: FrameRate) -> i64 {
        self.max_frames(rate).unwrap_or_else(|| rate.secs_to_frame(STILL_SECONDS))
    }

    pub fn resolution_label(&self) -> String {
        if self.has_video() {
            format!("{}×{}", self.width, self.height)
        } else {
            "none".into()
        }
    }
}
