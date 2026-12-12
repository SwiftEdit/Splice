//! Channel layouts: any combination of speakers (ear level, height, subs).

pub use crate::pan::SurroundPan;

use crate::speaker::{Speaker, SPEAKERS};
use serde::{Deserialize, Serialize};

/// Set of speakers as an FFmpeg-compatible channel mask.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, Serialize, Deserialize)]
pub struct ChannelLayout(pub u64);

#[allow(non_upper_case_globals)]
impl ChannelLayout {
    pub const Mono: Self = Self::of(&["FC"]);
    pub const Stereo: Self = Self::of(&["FL", "FR"]);
    pub const Surround51: Self = Self::of(&["FL", "FR", "FC", "LFE", "SL", "SR"]);
    pub const Surround71: Self = Self::of(&["FL", "FR", "FC", "LFE", "BL", "BR", "SL", "SR"]);
    pub const Surround714: Self = Self(Self::Surround71.0 | Self::of(&["TFL", "TFR", "TBL", "TBR"]).0);
    /// The quick choices offered in menus.
    pub const ALL: [Self; 4] = [Self::Mono, Self::Stereo, Self::Surround51, Self::Surround71];

    /// Builds a mask from FFmpeg channel names (const so presets stay consts).
    pub const fn of(names: &[&str]) -> Self {
        let mut mask = 0u64;
        let mut i = 0;
        while i < names.len() {
            let mut j = 0;
            while j < SPEAKERS.len() {
                if const_eq(SPEAKERS[j].ff, names[i]) {
                    mask |= 1 << SPEAKERS[j].bit;
                }
                j += 1;
            }
            i += 1;
        }
        Self(mask)
    }

    pub fn speakers(self) -> Vec<Speaker> {
        SPEAKERS.iter().copied().filter(|s| self.has(*s)).collect()
    }

    pub fn has(self, s: Speaker) -> bool {
        self.0 & s.mask() != 0
    }

    pub fn toggled(self, s: Speaker) -> Self {
        Self(self.0 ^ s.mask())
    }

    pub fn channels(self) -> usize {
        self.0.count_ones() as usize
    }

    pub fn is_empty(self) -> bool {
        self.0 == 0
    }
}

const fn const_eq(a: &str, b: &str) -> bool {
    let (a, b) = (a.as_bytes(), b.as_bytes());
    if a.len() != b.len() {
        return false;
    }
    let mut i = 0;
    while i < a.len() {
        if a[i] != b[i] {
            return false;
        }
        i += 1;
    }
    true
}
