//! Curve picker for fades, keyframes and transitions: preset tiles plus an
//! editor with two handles (like a CSS cubic bezier). Dragging a handle turns
//! the curve into a custom one.

use egui::{Color32, CornerRadius, Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use splice_core::{Bezier, Ease};
use splice_ui::{fonts, theme};

/// Curve area inside `r`, leaving room for overshoot above and below.
fn map(r: Rect, x: f32, y: f32) -> Pos2 {
    let inner = r.shrink2(Vec2::new(r.width() * 0.08, r.height() * 0.2));
    Pos2::new(inner.left() + x * inner.width(), inner.bottom() - y * inner.height())
}

fn unmap(r: Rect, p: Pos2) -> (f32, f32) {
    let inner = r.shrink2(Vec2::new(r.width() * 0.08, r.height() * 0.2));
    ((p.x - inner.left()) / inner.width(), (inner.bottom() - p.y) / inner.height())
}

pub fn paint_curve(p: &egui::Painter, r: Rect, ease: Ease, color: Color32, width: f32) {
    let pts: Vec<Pos2> = (0..=40).map(|i| i as f32 / 40.0).map(|t| map(r, t, ease.apply(t))).collect();
    p.add(Shape::line(pts, Stroke::new(width, color)));
}

/// Preset tiles. Returns the picked curve.
pub fn presets(ui: &mut Ui, current: Ease) -> Option<Ease> {
    let mut out = None;
    ui.horizontal_wrapped(|ui| {
        ui.spacing_mut().item_spacing = Vec2::new(4.0, 4.0);
        for e in Ease::PRESETS {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(46.0, 40.0), Sense::click());
            let on = std::mem::discriminant(&e) == std::mem::discriminant(&current);
            let p = ui.painter();
            p.rect_filled(r, CornerRadius::same(4), if on { theme::BG_WIDGET } else if resp.hovered() { theme::BG_HOVER } else { theme::BG_DEEP });
            if on {
                p.rect_stroke(r, CornerRadius::same(4), Stroke::new(1.0, theme::ACCENT), egui::StrokeKind::Inside);
            }
            let curve = Rect::from_min_size(r.min, Vec2::new(r.width(), r.height() - 11.0));
            paint_curve(p, curve, e, if on { theme::ACCENT } else { theme::TEXT_DIM }, 1.4);
            p.text(Pos2::new(r.center().x, r.bottom() - 6.0), egui::Align2::CENTER_CENTER, e.name(), fonts::regular(8.5), theme::TEXT_DIM);
            if resp.on_hover_text(e.name()).clicked() {
                out = Some(e);
            }
        }
    });
    out
}

/// Large editable curve. Returns the new curve while a handle is dragged.
pub fn editor(ui: &mut Ui, id: &str, ease: Ease) -> Option<Ease> {
    let w = ui.available_width().min(260.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(w, w * 0.62), Sense::hover());
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::same(4), theme::BG_DEEP);
    let (a, b) = (map(r, 0.0, 0.0), map(r, 1.0, 1.0));
    let grid = Stroke::new(1.0, theme::LINE);
    p.line_segment([a, Pos2::new(b.x, a.y)], grid);
    p.line_segment([Pos2::new(a.x, b.y), b], grid);
    p.line_segment([a, b], Stroke::new(1.0, theme::LINE.linear_multiply(0.6)));
    let bz = ease.bezier();
    let h1 = map(r, bz.x1, bz.y1);
    let h2 = map(r, bz.x2, bz.y2);
    let handles = matches!(ease, Ease::Custom(_) | Ease::Linear | Ease::In | Ease::Out | Ease::InOut | Ease::Sharp | Ease::Back);
    if handles {
        let s = Stroke::new(1.0, theme::TEXT_FAINT);
        p.line_segment([a, h1], s);
        p.line_segment([b, h2], s);
    }
    paint_curve(&p, r, ease, theme::ACCENT, 2.0);
    if !handles {
        p.text(r.center_bottom() - Vec2::new(0.0, 8.0), egui::Align2::CENTER_CENTER, "Drag a handle to make it editable", fonts::regular(9.5), theme::TEXT_FAINT);
    }
    let mut out = None;
    for (k, hp) in [(0, h1), (1, h2)] {
        let hit = Rect::from_center_size(hp, Vec2::splat(16.0));
        let resp = ui.interact(hit, ui.scope_id().with((id, k)), Sense::drag());
        let col = if resp.hovered() || resp.dragged() { theme::ACCENT_HOT } else { theme::TEXT };
        p.circle_filled(hp, 5.0, col);
        if resp.dragged() {
            if let Some(pos) = resp.interact_pointer_pos() {
                let (x, y) = unmap(r, pos);
                let (x, y) = (x.clamp(0.0, 1.0), y.clamp(-0.6, 1.6));
                let mut nb = bz;
                if k == 0 {
                    (nb.x1, nb.y1) = (x, y);
                } else {
                    (nb.x2, nb.y2) = (x, y);
                }
                out = Some(Ease::Custom(Bezier::new(nb.x1, nb.y1, nb.x2, nb.y2)));
            }
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Grab);
        }
    }
    out
}

/// Presets and the editor together.
pub fn picker(ui: &mut Ui, id: &str, ease: Ease) -> Option<Ease> {
    let a = presets(ui, ease);
    ui.add_space(4.0);
    let b = editor(ui, id, a.unwrap_or(ease));
    b.or(a)
}
