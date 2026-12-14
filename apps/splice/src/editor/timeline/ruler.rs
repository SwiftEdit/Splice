use super::super::Editor;
use super::layout::Geometry;
use egui::{Align2, CornerRadius, Pos2, Rect, Sense, Stroke, Ui};
use splice_core::Timecode;
use splice_ui::{fonts, theme};

/// Major tick spacing in frames for the current zoom.
pub(crate) fn tick_step(ppf: f32, fps: i64) -> i64 {
    let candidates = [1, 2, 5, 10, fps, 2 * fps, 5 * fps, 10 * fps, 15 * fps, 30 * fps, 60 * fps, 120 * fps, 300 * fps, 600 * fps, 1800 * fps];
    candidates.into_iter().find(|s| *s as f32 * ppf >= 96.0).unwrap_or(3600 * fps)
}

pub fn show(e: &mut Editor, ui: &mut Ui, g: &Geometry) {
    let tl = &e.project.timeline;
    let view = &e.tl_view;
    let p = ui.painter().with_clip_rect(g.ruler);
    p.rect_filled(g.ruler, CornerRadius::ZERO, theme::BG_HEADER);
    let fps = tl.rate.nominal();
    let step = tick_step(view.ppf, fps);
    let minor = (step / 5).max(1);
    let first = (view.frame_at(g.ruler.left(), g.ruler.left()) as i64 / minor) * minor;
    let last = view.frame_at(g.ruler.right(), g.ruler.left()) as i64 + minor;
    let mut f = first.max(0);
    while f <= last {
        let x = view.x(f as f64, g.ruler.left());
        let major = f % step == 0;
        let h = if major { 10.0 } else { 4.0 };
        p.line_segment([Pos2::new(x, g.ruler.bottom() - h), Pos2::new(x, g.ruler.bottom())], Stroke::new(1.0, if major { theme::TEXT_DIM } else { theme::TEXT_FAINT }));
        if major {
            p.text(Pos2::new(x + 4.0, g.ruler.top() + 9.0), Align2::LEFT_CENTER, Timecode::format(f, tl.rate, 1), fonts::mono(10.0), theme::TEXT_DIM);
        }
        f += minor;
    }
    // Buffer line: green = decoded and ready to play, red = still to decode.
    let ready = if e.prefs.cache_line { ruler_ready(e, g, view) } else { Vec::new() };
    let x0 = g.ruler.left();
    let cache_y = g.ruler.bottom() - 2.0;
    for (c, r) in ready.iter().enumerate() {
        let col = match r {
            Some(true) => theme::CACHE_READY,
            Some(false) => theme::CACHE_MISSING.linear_multiply(0.7),
            None => continue,
        };
        let x = x0 + c as f32 * 3.0;
        p.rect_filled(Rect::from_min_max(Pos2::new(x, cache_y - 1.0), Pos2::new(x + 3.0, cache_y + 1.0)), CornerRadius::ZERO, col);
    }
    ui.painter().line_segment([g.ruler.left_bottom(), g.ruler.right_bottom()], Stroke::new(1.0, theme::LINE));
    for m in &tl.markers {
        let pts = marker_shape(view.x(m.frame as f64, g.ruler.left()), g.ruler.bottom());
        ui.painter().with_clip_rect(g.ruler).add(egui::Shape::convex_polygon(pts.to_vec(), theme::MARKER, Stroke::NONE));
    }
    // Scrub
    let resp = ui.interact(g.ruler, ui.scope_id().with("ruler"), Sense::click_and_drag());
    // Held = scrub: the picture follows the mouse, the audio glides after it.
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.is_pointer_button_down_on()) {
        let frame = e.tl_view.frame_at(pos.x, g.ruler.left()).round().max(0.0) as i64;
        e.engine.scrub(frame);
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
    }
    // Big timecode in the corner (like a pro NLE).
    let p = ui.painter();
    p.rect_filled(g.corner, CornerRadius::ZERO, theme::BG_HEADER);
    p.text(g.corner.left_center() + egui::vec2(12.0, 0.0), Align2::LEFT_CENTER, Timecode::format(e.engine.playhead(), tl.rate, 1), fonts::mono(19.0), theme::TEXT);
    p.line_segment([g.corner.left_bottom(), g.corner.right_bottom()], Stroke::new(1.0, theme::LINE));
}

pub(crate) fn ruler_ready(e: &Editor, g: &Geometry, view: &super::TimelineView) -> Vec<Option<bool>> {
    let x0 = g.ruler.left();
    let cols = (g.ruler.width() / 3.0) as usize;
    e.engine.ready_map((0..cols).map(|c| view.frame_at(x0 + c as f32 * 3.0, x0).floor() as i64))
}

/// A marker: a small pennant standing on the ruler's bottom edge (both
/// frontends draw this shape).
pub(crate) fn marker_shape(x: f32, bottom: f32) -> [Pos2; 5] {
    [Pos2::new(x - 4.0, bottom - 12.0), Pos2::new(x + 4.0, bottom - 12.0), Pos2::new(x + 4.0, bottom - 6.0), Pos2::new(x, bottom - 2.0), Pos2::new(x - 4.0, bottom - 6.0)]
}
