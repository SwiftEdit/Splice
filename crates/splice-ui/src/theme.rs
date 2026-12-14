//! Dark, neutral grading-suite palette with a Splice orange accent.

use egui::{Color32, CornerRadius, Stroke, Visuals};

pub const BG_DEEP: Color32 = Color32::from_rgb(0x14, 0x14, 0x16);
pub const BG: Color32 = Color32::from_rgb(0x1b, 0x1b, 0x1e);
pub const BG_PANEL: Color32 = Color32::from_rgb(0x20, 0x20, 0x24);
pub const BG_HEADER: Color32 = Color32::from_rgb(0x26, 0x26, 0x2b);
pub const BG_WIDGET: Color32 = Color32::from_rgb(0x2e, 0x2e, 0x34);
pub const BG_HOVER: Color32 = Color32::from_rgb(0x38, 0x38, 0x40);
pub const LINE: Color32 = Color32::from_rgb(0x0e, 0x0e, 0x10);
pub const LINE_SOFT: Color32 = Color32::from_rgb(0x33, 0x33, 0x3a);

pub const TEXT: Color32 = Color32::from_rgb(0xd8, 0xd8, 0xdc);
pub const TEXT_DIM: Color32 = Color32::from_rgb(0x8e, 0x8e, 0x97);
pub const TEXT_FAINT: Color32 = Color32::from_rgb(0x5f, 0x5f, 0x68);

pub const ACCENT: Color32 = Color32::from_rgb(0xff, 0x6a, 0x2b);
pub const ACCENT_HOT: Color32 = Color32::from_rgb(0xe8, 0x24, 0x6f);
pub const ACCENT_SOFT: Color32 = Color32::from_rgb(0xff, 0xb3, 0x47);
pub const PLAYHEAD: Color32 = Color32::from_rgb(0xff, 0x45, 0x3a);
/// Timeline markers.
pub const MARKER: Color32 = Color32::from_rgb(0x5a, 0xb0, 0xff);
pub const SELECT: Color32 = Color32::from_rgb(0xff, 0x9f, 0x2e);

pub const CLIP_VIDEO: Color32 = Color32::from_rgb(0x3d, 0x63, 0x96);
pub const CLIP_VIDEO_DARK: Color32 = Color32::from_rgb(0x27, 0x41, 0x63);
pub const CLIP_AUDIO: Color32 = Color32::from_rgb(0x2f, 0x6e, 0x4b);
pub const CLIP_AUDIO_DARK: Color32 = Color32::from_rgb(0x1f, 0x4a, 0x33);
pub const CLIP_SURROUND: Color32 = Color32::from_rgb(0x5a, 0x4a, 0x9a);
pub const CLIP_STILL: Color32 = Color32::from_rgb(0x8a, 0x6a, 0x3a);
pub const WAVE: Color32 = Color32::from_rgb(0x9b, 0xe0, 0xb4);
pub const CACHE_READY: Color32 = Color32::from_rgb(0x3c, 0xc8, 0x6e);
pub const CACHE_MISSING: Color32 = Color32::from_rgb(0xc8, 0x3c, 0x3c);

pub const METER_LOW: Color32 = Color32::from_rgb(0x3c, 0xc8, 0x6e);
pub const METER_MID: Color32 = Color32::from_rgb(0xe8, 0xc8, 0x3a);
pub const METER_HIGH: Color32 = Color32::from_rgb(0xff, 0x45, 0x3a);

pub const MUTE: Color32 = Color32::from_rgb(0xd6, 0x3a, 0x3a);
pub const SOLO: Color32 = Color32::from_rgb(0xe8, 0xb8, 0x2a);

pub fn apply(ctx: &egui::Context) {
    let mut v = Visuals::dark();
    v.panel_fill = BG_PANEL;
    v.window_fill = BG_HEADER;
    v.window_stroke = Stroke::new(1.0, LINE_SOFT);
    v.window_corner_radius = CornerRadius::same(8);
    v.menu_corner_radius = CornerRadius::same(6);
    v.extreme_bg_color = BG_DEEP;
    v.faint_bg_color = BG;
    v.override_text_color = None;
    v.hyperlink_color = ACCENT;
    v.selection.bg_fill = ACCENT.linear_multiply(0.55);
    v.selection.stroke = Stroke::new(1.0, ACCENT);
    v.slider_trailing_fill = true;
    let r = CornerRadius::same(4);
    let w = &mut v.widgets;
    w.noninteractive.bg_fill = BG_PANEL;
    w.noninteractive.weak_bg_fill = BG_PANEL;
    w.noninteractive.bg_stroke = Stroke::new(1.0, LINE_SOFT);
    w.noninteractive.fg_stroke = Stroke::new(1.0, TEXT);
    w.noninteractive.corner_radius = r;
    for (wv, bg) in [(&mut w.inactive, BG_WIDGET), (&mut w.hovered, BG_HOVER), (&mut w.active, BG_HOVER), (&mut w.open, BG_WIDGET)] {
        wv.bg_fill = bg;
        wv.weak_bg_fill = bg;
        wv.corner_radius = r;
        wv.bg_stroke = Stroke::NONE;
        wv.fg_stroke = Stroke::new(1.0, TEXT);
        wv.expansion = 0.0;
    }
    w.hovered.bg_stroke = Stroke::new(1.0, LINE_SOFT);
    w.active.bg_stroke = Stroke::new(1.0, ACCENT);
    w.inactive.fg_stroke = Stroke::new(1.0, TEXT);
    ctx.set_visuals(v);
    ctx.global_style_mut(|s| {
        s.spacing.item_spacing = egui::vec2(6.0, 5.0);
        s.spacing.button_padding = egui::vec2(8.0, 3.0);
        s.spacing.interact_size.y = 20.0;
        s.spacing.slider_rail_height = 3.0;
        s.interaction.tooltip_delay = 0.4;
    });
}

/// Meter colour for a linear peak value.
pub fn meter_color(level: f32) -> Color32 {
    if level > 0.89 {
        METER_HIGH
    } else if level > 0.5 {
        METER_MID
    } else {
        METER_LOW
    }
}
