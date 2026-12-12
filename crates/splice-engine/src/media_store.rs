use splice_core::{FrameRate, MediaId, MediaInfo, MediaKind};
use splice_media::{proxy_size, AudioBuffer};
use std::collections::HashMap;
use std::sync::Arc;

/// Engine-side view of a media file.
#[derive(Clone)]
pub struct MediaEntry {
    pub info: MediaInfo,
    pub audio: Option<Arc<AudioBuffer>>,
    pub proxy: (u32, u32),
}

impl MediaEntry {
    pub fn new(info: MediaInfo, audio: Option<Arc<AudioBuffer>>, max: (u32, u32)) -> Self {
        let proxy = proxy_size(info.width, info.height, max);
        Self { info, audio, proxy }
    }

    pub fn fps(&self) -> f64 {
        self.info.fps.map(|f| f.as_f64()).unwrap_or(25.0)
    }

    pub fn is_still(&self) -> bool {
        self.info.kind == MediaKind::Image
    }
}

pub type MediaMap = HashMap<MediaId, MediaEntry>;

/// Converts a source position (timeline frames) into the media's own
/// frame index at its native frame rate.
pub fn media_frame_index(info: &MediaInfo, source_tl_frame: i64, rate: FrameRate) -> i64 {
    if info.kind == MediaKind::Image {
        return 0;
    }
    let secs = rate.frame_to_secs(source_tl_frame.max(0));
    let fps = info.fps.map(|f| f.as_f64()).unwrap_or(25.0);
    let last = ((info.duration * fps).ceil() as i64 - 1).max(0);
    ((secs * fps + 1e-4).floor() as i64).min(last)
}
