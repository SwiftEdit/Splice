//! The Splice palette for GPUI: the same colours as `crate::theme` (egui).

use gpui::{Hsla, Rgba};

const fn hex(v: u32) -> Rgba {
    Rgba { r: ((v >> 16) & 0xff) as f32 / 255.0, g: ((v >> 8) & 0xff) as f32 / 255.0, b: (v & 0xff) as f32 / 255.0, a: 1.0 }
}

pub const BG_DEEP: Rgba = hex(0x141416);
pub const BG: Rgba = hex(0x1b1b1e);
pub const BG_PANEL: Rgba = hex(0x202024);
pub const BG_HEADER: Rgba = hex(0x26262b);
pub const BG_WIDGET: Rgba = hex(0x2e2e34);
pub const BG_HOVER: Rgba = hex(0x383840);
pub const LINE: Rgba = hex(0x0e0e10);
pub const LINE_SOFT: Rgba = hex(0x33333a);
pub const TEXT: Rgba = hex(0xd8d8dc);
pub const TEXT_DIM: Rgba = hex(0x8e8e97);
pub const TEXT_FAINT: Rgba = hex(0x5f5f68);
pub const ACCENT: Rgba = hex(0xff6a2b);
pub const ACCENT_HOT: Rgba = hex(0xe8246f);
pub const ACCENT_SOFT: Rgba = hex(0xffb347);
pub const PLAYHEAD: Rgba = hex(0xff453a);
/// Timeline markers.
pub const MARKER: Rgba = hex(0x5ab0ff);
pub const SELECT: Rgba = hex(0xff9f2e);
pub const CLIP_VIDEO: Rgba = hex(0x3d6396);
pub const CLIP_VIDEO_DARK: Rgba = hex(0x274163);
pub const CLIP_AUDIO: Rgba = hex(0x2f6e4b);
pub const CLIP_AUDIO_DARK: Rgba = hex(0x1f4a33);
pub const CLIP_SURROUND: Rgba = hex(0x5a4a9a);
pub const CLIP_STILL: Rgba = hex(0x8a6a3a);
pub const WAVE: Rgba = hex(0x9be0b4);
pub const CACHE_READY: Rgba = hex(0x3cc86e);
pub const CACHE_MISSING: Rgba = hex(0xc83c3c);
pub const METER_LOW: Rgba = hex(0x3cc86e);
pub const METER_MID: Rgba = hex(0xe8c83a);
pub const METER_HIGH: Rgba = hex(0xff453a);
pub const MUTE: Rgba = hex(0xd63a3a);
pub const SOLO: Rgba = hex(0xe8b82a);

/// `c` with its opacity multiplied by `f` (egui `linear_multiply` / `gamma_multiply`).
pub fn alpha(c: Rgba, f: f32) -> Hsla {
    Rgba { a: c.a * f.clamp(0.0, 1.0), ..c }.into()
}

/// Plain colour as `Hsla`.
pub fn hsla(c: Rgba) -> Hsla {
    c.into()
}

/// Meter colour for a linear peak value.
pub fn meter_color(level: f32) -> Rgba {
    if level > 0.89 {
        METER_HIGH
    } else if level > 0.5 {
        METER_MID
    } else {
        METER_LOW
    }
}
