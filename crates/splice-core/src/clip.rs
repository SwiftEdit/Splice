use crate::{ClipId, MediaId, SurroundPan, TrackId};
use serde::{Deserialize, Serialize};

/// Spatial transform of a video clip inside the timeline frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub zoom: f32,
    /// Offset in timeline pixels.
    pub x: f32,
    pub y: f32,
    /// Degrees, clockwise.
    pub rotation: f32,
    /// 0..=1
    pub opacity: f32,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl Default for Transform {
    fn default() -> Self {
        Self { zoom: 1.0, x: 0.0, y: 0.0, rotation: 0.0, opacity: 1.0, flip_h: false, flip_v: false }
    }
}

/// Per-clip audio settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipAudio {
    pub gain_db: f32,
    pub pan: SurroundPan,
    pub muted: bool,
}

impl Default for ClipAudio {
    fn default() -> Self {
        Self { gain_db: 0.0, pan: SurroundPan::default(), muted: false }
    }
}

/// A piece of media placed on a track. All positions are timeline frames.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub media: MediaId,
    pub track: TrackId,
    pub name: String,
    pub start: i64,
    pub duration: i64,
    /// Offset into the source media, in timeline frames.
    pub source_in: i64,
    /// Clips with the same link id (e.g. video + its audio) move together.
    pub link: Option<u64>,
    pub transform: Transform,
    pub audio: ClipAudio,
    pub fade_in: i64,
    pub fade_out: i64,
    pub enabled: bool,
}

impl Clip {
    pub fn new(media: MediaId, track: TrackId, name: impl Into<String>, start: i64, duration: i64) -> Self {
        Self {
            id: ClipId::new(),
            media,
            track,
            name: name.into(),
            start,
            duration: duration.max(1),
            source_in: 0,
            link: None,
            transform: Transform::default(),
            audio: ClipAudio::default(),
            fade_in: 0,
            fade_out: 0,
            enabled: true,
        }
    }

    pub fn end(&self) -> i64 {
        self.start + self.duration
    }

    pub fn contains(&self, frame: i64) -> bool {
        frame >= self.start && frame < self.end()
    }

    pub fn overlaps(&self, start: i64, end: i64) -> bool {
        self.start < end && start < self.end()
    }

    /// Position inside the source (timeline frames) for a timeline frame.
    pub fn source_frame(&self, frame: i64) -> i64 {
        self.source_in + (frame - self.start)
    }

    /// Fade envelope (0..=1) at a timeline frame, used for video and audio.
    pub fn fade_gain(&self, frame: f64) -> f32 {
        let local = frame - self.start as f64;
        let mut g = 1.0f64;
        if self.fade_in > 0 {
            g = g.min(local / self.fade_in as f64);
        }
        if self.fade_out > 0 {
            g = g.min((self.end() as f64 - frame) / self.fade_out as f64);
        }
        g.clamp(0.0, 1.0) as f32
    }
}
