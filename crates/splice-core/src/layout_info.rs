//! Names, badges, labels and speaker geometry of channel layouts.

use crate::layout::ChannelLayout as L;

/// Built-in presets (name, layout). Users can add their own on top.
pub const PRESETS: [(&str, L); 14] = [
    ("Mono", L::Mono),
    ("Stereo", L::Stereo),
    ("2.1", L::of(&["FL", "FR", "LFE"])),
    ("LCR", L::of(&["FL", "FR", "FC"])),
    ("Quad", L::of(&["FL", "FR", "BL", "BR"])),
    ("5.0 Surround", L::of(&["FL", "FR", "FC", "SL", "SR"])),
    ("5.1 Surround", L::Surround51),
    ("6.1 Surround", L::of(&["FL", "FR", "FC", "LFE", "BC", "SL", "SR"])),
    ("7.1 Surround", L::Surround71),
    ("5.1.2 Immersive", L::of(&["FL", "FR", "FC", "LFE", "SL", "SR", "TSL", "TSR"])),
    ("5.1.4 Immersive", L::of(&["FL", "FR", "FC", "LFE", "SL", "SR", "TFL", "TFR", "TBL", "TBR"])),
    ("7.1.2 Immersive", L::of(&["FL", "FR", "FC", "LFE", "BL", "BR", "SL", "SR", "TSL", "TSR"])),
    ("7.1.4 Immersive", L::Surround714),
    ("9.1.6 Immersive", L::of(&[
        "FL", "FR", "FC", "LFE", "BL", "BR", "SL", "SR", "WL", "WR", "TFL", "TFR", "TSL", "TSR", "TBL", "TBR",
    ])),
];

impl L {
    /// Best layout for a raw channel count coming from a media file
    /// (FFmpeg's default layouts).
    pub fn from_channels(n: usize) -> Self {
        let pick = |name: &str| PRESETS.iter().find(|p| p.0 == name).map(|p| p.1).unwrap_or(L::Stereo);
        match n {
            0 | 1 => L::Mono,
            2 => L::Stereo,
            3 => pick("2.1"),
            4 => pick("Quad"),
            5 => pick("5.0 Surround"),
            6 => L::Surround51,
            7 => pick("6.1 Surround"),
            8 | 9 => L::Surround71,
            10 | 11 => pick("5.1.4 Immersive"),
            12..=15 => L::Surround714,
            _ => pick("9.1.6 Immersive"),
        }
    }

    pub fn preset_name(self) -> Option<&'static str> {
        PRESETS.iter().find(|p| p.1 == self).map(|p| p.0)
    }

    pub fn name(self) -> String {
        self.preset_name().map(str::to_string).unwrap_or_else(|| format!("Custom {}", self.badge()))
    }

    /// `2.0`, `5.1`, `7.1.4` … (ear-level . subs . height)
    pub fn badge(self) -> String {
        let sp = self.speakers();
        let lfe = sp.iter().filter(|s| s.is_lfe()).count();
        let top = sp.iter().filter(|s| s.top).count();
        let ear = sp.len() - lfe - top;
        if top > 0 { format!("{ear}.{lfe}.{top}") } else { format!("{ear}.{lfe}") }
    }

    pub fn labels(self) -> Vec<&'static str> {
        if self == L::Mono {
            return vec!["M"];
        }
        self.speakers().iter().map(|s| s.label).collect()
    }

    /// FFmpeg layout string, e.g. `FL+FR+FC+LFE+SL+SR`.
    pub fn ff_name(self) -> String {
        self.speakers().iter().map(|s| s.ff).collect::<Vec<_>>().join("+")
    }

    pub fn lfe_indices(self) -> Vec<usize> {
        self.speakers().iter().enumerate().filter(|(_, s)| s.is_lfe()).map(|(i, _)| i).collect()
    }

    pub fn lfe_index(self) -> Option<usize> {
        self.lfe_indices().first().copied()
    }

    /// More than two channels: gets its own bus, panner and tall lanes.
    pub fn is_surround(self) -> bool {
        self.channels() > 2
    }

    pub fn has_height(self) -> bool {
        self.speakers().iter().any(|s| s.top)
    }

    /// Speaker positions `(x, y, z)`: x = left/right, y = back/front (both
    /// `-1..=1`), z = height (0 ear level, 1 overhead). LFE has none.
    pub fn speaker_positions_3d(self) -> Vec<Option<[f32; 3]>> {
        let has = |ff: &str| self.speakers().iter().any(|s| s.ff == ff);
        let (sides, backs) = (has("SL") || has("SR"), has("BL") || has("BR"));
        self.speakers()
            .iter()
            .map(|s| {
                let mut az = s.azimuth?;
                match s.ff {
                    "SL" | "SR" if !backs => az = az.signum() * 110.0,
                    "SL" | "SR" => az = az.signum() * 90.0,
                    "BL" | "BR" if !sides => az = az.signum() * 110.0,
                    _ => {}
                }
                let r = if s.top { if s.ff == "TC" { 0.0 } else { 0.62 } } else { 1.0 };
                let a = az.to_radians();
                Some([a.sin() * r, a.cos() * r, if s.top { 1.0 } else { 0.0 }])
            })
            .collect()
    }

    /// 2D positions for drawing (top view).
    pub fn speaker_positions(self) -> Vec<Option<(f32, f32)>> {
        self.speaker_positions_3d().into_iter().map(|p| p.map(|p| (p[0], p[1]))).collect()
    }
}
