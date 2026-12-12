use crate::{ChannelLayout, TrackId};
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub enum TrackKind {
    Video,
    Audio,
}

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Track {
    pub id: TrackId,
    pub kind: TrackKind,
    pub name: String,
    /// Channel layout for audio tracks (ignored for video).
    pub layout: ChannelLayout,
    pub muted: bool,
    pub solo: bool,
    pub locked: bool,
    /// Video tracks: visible in the viewer.
    pub enabled: bool,
    pub gain_db: f32,
}

impl Track {
    pub fn new(kind: TrackKind, name: impl Into<String>, layout: ChannelLayout) -> Self {
        Self {
            id: TrackId::new(),
            kind,
            name: name.into(),
            layout,
            muted: false,
            solo: false,
            locked: false,
            enabled: true,
            gain_db: 0.0,
        }
    }
}

/// Converts decibels to a linear gain factor (−96 dB and below = silence).
pub fn db_to_gain(db: f32) -> f32 {
    if db <= -96.0 {
        0.0
    } else {
        10f32.powf(db / 20.0)
    }
}

pub fn gain_to_db(g: f32) -> f32 {
    if g <= 1e-5 {
        -96.0
    } else {
        20.0 * g.log10()
    }
}
