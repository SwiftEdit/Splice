use crate::speaker::{Speaker, SPEAKERS};
use crate::{ChannelLayout, PanMatrix, SurroundPan, TrackId};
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
    /// Audio tracks: send everything on this track to one speaker
    /// (FFmpeg channel bit). `None` = normal panning.
    #[serde(default)]
    pub speaker: Option<u8>,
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
            speaker: None,
        }
    }

    /// The speaker this track feeds, if it exists in `master`.
    pub fn routed(&self, master: ChannelLayout) -> Option<Speaker> {
        let bit = self.speaker?;
        SPEAKERS.iter().copied().find(|s| s.bit == bit).filter(|s| master.has(*s))
    }

    /// Layout the track mixes into before the master: surround tracks keep
    /// their own bus; everything else goes straight to the master.
    pub fn bus(&self, master: ChannelLayout) -> ChannelLayout {
        if self.layout.is_surround() && self.speaker.is_none() {
            self.layout
        } else {
            master
        }
    }

    /// How a clip with `src` channels lands on the track's bus. `channels`
    /// limits the source channels that play (bit i = channel i).
    pub fn clip_matrix(&self, src: ChannelLayout, bus: ChannelLayout, pan: &SurroundPan, channels: Option<u32>) -> PanMatrix {
        let Some(sp) = self.routed(bus) else { return PanMatrix::build(src, bus, pan).keep_sources(channels) };
        let n = src.channels();
        let on = |s: usize| channels.is_none_or(|m| s >= 32 || m & (1 << s) != 0);
        let mut m = PanMatrix::zero(n, bus.channels());
        let idx = bus.speakers().iter().position(|s| *s == sp).unwrap_or(0);
        let g = 1.0 / ((0..n).filter(|s| on(*s)).count().max(1) as f32).sqrt();
        for s in (0..n).filter(|s| on(*s)) {
            m.gains[idx * m.src + s] = g;
        }
        m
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
