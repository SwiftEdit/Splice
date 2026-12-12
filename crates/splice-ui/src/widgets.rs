//! Small reusable widgets in the Splice style.

use crate::{fonts, theme};
use egui::{Align2, Color32, CornerRadius, Response, Sense, Stroke, StrokeKind, Ui, Vec2};

/// Square icon button. `active` draws it highlighted (toggle state).
pub fn icon_button(ui: &mut Ui, icon: &str, tooltip: &str, active: bool) -> Response {
    icon_button_sized(ui, icon, tooltip, active, 22.0, 14.0)
}

pub fn icon_button_sized(ui: &mut Ui, icon: &str, tooltip: &str, active: bool, size: f32, glyph: f32) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::splat(size), Sense::click());
    let hovered = resp.hovered();
    if active || hovered {
        let fill = if active { theme::ACCENT.linear_multiply(0.22) } else { theme::BG_HOVER };
        ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
    }
    let color = if active {
        theme::ACCENT
    } else if hovered {
        theme::TEXT
    } else {
        theme::TEXT_DIM
    };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, icon, fonts::regular(glyph), color);
    if tooltip.is_empty() {
        resp
    } else {
        resp.on_hover_text(tooltip)
    }
}

/// Toolbar toggle with icon + label (e.g. "Media Pool" in the top bar).
pub fn tab_toggle(ui: &mut Ui, icon: &str, label: &str, active: bool) -> Response {
    let text = format!("{icon}  {label}");
    let galley = ui.painter().layout_no_wrap(text, fonts::regular(12.0), theme::TEXT);
    let size = galley.size() + egui::vec2(16.0, 8.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    if active || resp.hovered() {
        let fill = if active { theme::BG_WIDGET } else { theme::BG_HOVER };
        ui.painter().rect_filled(rect, CornerRadius::same(4), fill);
    }
    let color = if active { theme::TEXT } else { theme::TEXT_DIM };
    ui.painter().galley(rect.min + egui::vec2(8.0, 4.0), galley, color);
    resp
}

/// Small rounded tag like `5.1` or `2.0`.
pub fn badge(ui: &mut Ui, text: &str, color: Color32) -> Response {
    let galley = ui.painter().layout_no_wrap(text.to_string(), fonts::mono(9.5), color);
    let (rect, resp) = ui.allocate_exact_size(galley.size() + egui::vec2(8.0, 2.0), Sense::hover());
    ui.painter().rect_stroke(rect, CornerRadius::same(3), Stroke::new(1.0, color.linear_multiply(0.6)), StrokeKind::Inside);
    ui.painter().galley(rect.min + egui::vec2(4.0, 1.0), galley, color);
    resp
}

/// Tiny square toggle with a letter (M / S / R on track headers).
pub fn letter_toggle(ui: &mut Ui, letter: &str, on: bool, on_color: Color32, tip: &str) -> Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(18.0, 16.0), Sense::click());
    let fill = if on { on_color } else if resp.hovered() { theme::BG_HOVER } else { theme::BG_WIDGET };
    ui.painter().rect_filled(rect, CornerRadius::same(3), fill);
    let fg = if on { Color32::BLACK } else { theme::TEXT_DIM };
    ui.painter().text(rect.center(), Align2::CENTER_CENTER, letter, fonts::semibold(10.0), fg);
    resp.on_hover_text(tip)
}

/// Inspector-style section header with the coloured "enabled" dot.
pub fn section_header(ui: &mut Ui, title: &str, open: &mut bool, enabled: bool) {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 24.0), Sense::click());
    if resp.clicked() {
        *open = !*open;
    }
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::ZERO, if resp.hovered() { theme::BG_HOVER } else { theme::BG_HEADER });
    let dot = if enabled { theme::ACCENT } else { theme::TEXT_FAINT };
    p.circle_filled(rect.left_center() + egui::vec2(10.0, 0.0), 3.5, dot);
    p.text(rect.left_center() + egui::vec2(20.0, 0.0), Align2::LEFT_CENTER, title, fonts::semibold(12.0), theme::TEXT);
    let chev = if *open { crate::icons::CHEVRON_DOWN } else { crate::icons::CHEVRON_RIGHT };
    p.text(rect.right_center() - egui::vec2(10.0, 0.0), Align2::RIGHT_CENTER, chev, fonts::regular(12.0), theme::TEXT_DIM);
}

/// Vertical peak meter (linear level 0..=1, drawn on a dB scale).
pub fn paint_meter(p: &egui::Painter, rect: egui::Rect, level: f32) {
    p.rect_filled(rect, CornerRadius::same(1), theme::BG_DEEP);
    let db = if level <= 1e-5 { -60.0 } else { 20.0 * level.log10() };
    let norm = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
    let segs = ((rect.height() / 3.0) as usize).max(1);
    let lit = (norm * segs as f32).round() as usize;
    for i in 0..lit {
        let y1 = rect.bottom() - i as f32 * 3.0;
        let seg = egui::Rect::from_min_max(egui::pos2(rect.left(), y1 - 2.0), egui::pos2(rect.right(), y1));
        let frac = i as f32 / segs as f32;
        let c = if frac > 0.9 { theme::METER_HIGH } else if frac > 0.7 { theme::METER_MID } else { theme::METER_LOW };
        p.rect_filled(seg, CornerRadius::ZERO, c);
    }
}

/// Label + value row used throughout the inspector.
pub fn prop_row(ui: &mut Ui, label: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        let (rect, _) = ui.allocate_exact_size(Vec2::new(104.0, 20.0), Sense::hover());
        text_fit(ui.painter(), rect.left_center() + egui::vec2(12.0, 0.0), Align2::LEFT_CENTER, label, fonts::regular(11.5), theme::TEXT_DIM, rect.width() - 18.0);
        add(ui);
    });
}

/// Paints `text` on one line, cut with "…" so it never exceeds `max_width`.
/// Returns the painted rect.
pub fn text_fit(p: &egui::Painter, pos: egui::Pos2, align: Align2, text: impl ToString, font: egui::FontId, color: Color32, max_width: f32) -> egui::Rect {
    let galley = fit_galley(p, text.to_string(), font, color, max_width);
    let rect = align.anchor_size(pos, galley.size());
    p.galley(rect.min, galley, color);
    rect
}

/// One-line galley elided to `max_width`.
pub fn fit_galley(p: &egui::Painter, text: String, font: egui::FontId, color: Color32, max_width: f32) -> std::sync::Arc<egui::Galley> {
    let mut job = egui::text::LayoutJob::simple_singleline(text, font, color);
    job.wrap = egui::text::TextWrapping { max_width: max_width.max(1.0), max_rows: 1, break_anywhere: true, overflow_character: Some('…') };
    p.layout_job(job)
}
