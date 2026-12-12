//! Position of a clip in the surround field plus LFE send.

use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct SurroundPan {
    /// -1 = hard left, +1 = hard right.
    pub x: f32,
    /// -1 = back, +1 = front.
    pub y: f32,
    /// Height: 0 = ear level, 1 = overhead (needs height speakers).
    #[serde(default)]
    pub z: f32,
    /// Stereo width for multi-channel sources (0 = mono, 1 = full).
    pub width: f32,
    /// LFE (subwoofer) send level, linear 0..=1.
    pub lfe: f32,
}

impl Default for SurroundPan {
    fn default() -> Self {
        Self { x: 0.0, y: 1.0, z: 0.0, width: 1.0, lfe: 0.0 }
    }
}

impl SurroundPan {
    pub fn is_default(&self) -> bool {
        *self == Self::default()
    }
}
