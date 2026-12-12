//! Individual loudspeakers. Bit numbers follow FFmpeg's channel masks, so a
//! layout's channel order (ascending bit) is exactly FFmpeg's native order.

#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Speaker {
    pub bit: u8,
    /// Short label shown in meters and lanes.
    pub label: &'static str,
    /// FFmpeg channel name used for export.
    pub ff: &'static str,
    pub name: &'static str,
    /// Azimuth in degrees (0 = front, negative = left). `None` for LFE.
    pub azimuth: Option<f32>,
    /// Height (top / overhead) speaker.
    pub top: bool,
}

const fn sp(bit: u8, label: &'static str, ff: &'static str, name: &'static str, az: Option<f32>, top: bool) -> Speaker {
    Speaker { bit, label, ff, name, azimuth: az, top }
}

/// Every speaker Splice can route to, in channel order.
pub const SPEAKERS: [Speaker; 23] = [
    sp(0, "L", "FL", "Front Left", Some(-30.0), false),
    sp(1, "R", "FR", "Front Right", Some(30.0), false),
    sp(2, "C", "FC", "Center", Some(0.0), false),
    sp(3, "LFE", "LFE", "Subwoofer (LFE)", None, false),
    sp(4, "Lb", "BL", "Back Left", Some(-150.0), false),
    sp(5, "Rb", "BR", "Back Right", Some(150.0), false),
    sp(6, "Lc", "FLC", "Front Left Center", Some(-15.0), false),
    sp(7, "Rc", "FRC", "Front Right Center", Some(15.0), false),
    sp(8, "Cb", "BC", "Back Center", Some(180.0), false),
    sp(9, "Ls", "SL", "Surround Left", Some(-100.0), false),
    sp(10, "Rs", "SR", "Surround Right", Some(100.0), false),
    sp(11, "Tc", "TC", "Top Center", Some(0.0), true),
    sp(12, "Ltf", "TFL", "Top Front Left", Some(-45.0), true),
    sp(13, "Ctf", "TFC", "Top Front Center", Some(0.0), true),
    sp(14, "Rtf", "TFR", "Top Front Right", Some(45.0), true),
    sp(15, "Ltr", "TBL", "Top Rear Left", Some(-135.0), true),
    sp(16, "Ctr", "TBC", "Top Rear Center", Some(180.0), true),
    sp(17, "Rtr", "TBR", "Top Rear Right", Some(135.0), true),
    sp(29, "Lw", "WL", "Wide Left", Some(-60.0), false),
    sp(30, "Rw", "WR", "Wide Right", Some(60.0), false),
    sp(35, "LFE2", "LFE2", "Subwoofer 2 (LFE2)", None, false),
    sp(36, "Lts", "TSL", "Top Side Left", Some(-90.0), true),
    sp(37, "Rts", "TSR", "Top Side Right", Some(90.0), true),
];

impl Speaker {
    pub fn by_ff(name: &str) -> Option<Speaker> {
        SPEAKERS.iter().copied().find(|s| s.ff == name)
    }

    pub fn mask(self) -> u64 {
        1 << self.bit
    }

    pub fn is_lfe(self) -> bool {
        self.azimuth.is_none()
    }
}
