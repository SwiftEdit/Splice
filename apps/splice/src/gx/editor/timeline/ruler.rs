//! Ruler with timecodes and the buffer line, the big playhead timecode in
//! the corner, and the playhead (GPUI side of `crate::editor::timeline::ruler`).

use super::super::{editor_canvas, EditorView};
use crate::editor::timeline::ruler::{ruler_ready, tick_step};
use crate::editor::timeline::layout::Geometry;
use gpui::{Canvas, Entity};
use splice_core::Timecode;
use splice_ui::gp::paint::Painter;
use splice_ui::gp::{fonts, theme, vec2, Align2, Pos2, Rect};

pub fn paint(v: &EditorView, p: &mut Painter, g: &Geometry) {
    let e = &v.e;
    let tl = &e.project.timeline;
    let view = &e.tl_view;
    p.clip(g.ruler, |p| {
        p.rect_filled(g.ruler, 0.0, theme::BG_HEADER);
        let fps = tl.rate.nominal();
        let step = tick_step(view.ppf, fps);
        let minor = (step / 5).max(1);
        let first = (view.frame_at(g.ruler.left(), g.ruler.left()) as i64 / minor) * minor;
        let last = view.frame_at(g.ruler.right(), g.ruler.left()) as i64 + minor;
        let mono = fonts::mono(10.0);
        let mut f = first.max(0);
        while f <= last {
            let x = view.x(f as f64, g.ruler.left());
            let major = f % step == 0;
            let h = if major { 10.0 } else { 4.0 };
            p.line_segment([Pos2::new(x, g.ruler.bottom() - h), Pos2::new(x, g.ruler.bottom())], 1.0, if major { theme::TEXT_DIM } else { theme::TEXT_FAINT });
            if major {
                p.text(Pos2::new(x + 4.0, g.ruler.top() + 9.0), Align2::LEFT_CENTER, Timecode::format(f, tl.rate, 1), &mono, theme::TEXT_DIM);
            }
            f += minor;
        }
        for m in &tl.markers {
            let pts = crate::editor::timeline::ruler::marker_shape(view.x(m.frame as f64, g.ruler.left()), g.ruler.bottom());
            p.convex_polygon(&pts, theme::MARKER);
        }
        // Buffer line: green = decoded and ready to play, red = still to decode.
        if e.prefs.cache_line {
            let ready = ruler_ready(e, g, view);
            let x0 = g.ruler.left();
            let cache_y = g.ruler.bottom() - 2.0;
            for (c, r) in ready.iter().enumerate() {
                let col = match r {
                    Some(true) => theme::hsla(theme::CACHE_READY),
                    Some(false) => theme::alpha(theme::CACHE_MISSING, 0.7),
                    None => continue,
                };
                let x = x0 + c as f32 * 3.0;
                p.rect_filled(Rect::from_min_max(Pos2::new(x, cache_y - 1.0), Pos2::new(x + 3.0, cache_y + 1.0)), 0.0, col);
            }
        }
    });
    p.line_segment([g.ruler.left_bottom(), g.ruler.right_bottom()], 1.0, theme::LINE);
}

/// Held on the ruler = scrub: the picture follows the mouse, the audio glides after it.
pub fn scrub(v: &mut EditorView, g: &Geometry, x: f32) {
    let frame = v.e.tl_view.frame_at(x, g.ruler.left()).round().max(0.0) as i64;
    v.e.engine.scrub(frame);
}

/// The playhead across ruler and tracks.
pub fn paint_playhead(v: &EditorView, p: &mut Painter, g: &Geometry) {
    let x = v.e.tl_view.x(v.e.engine.playhead() as f64, g.tracks.left());
    if x < g.tracks.left() - 1.0 || x > g.tracks.right() {
        return;
    }
    let top = g.ruler.top();
    p.line_segment([Pos2::new(x, top + 8.0), Pos2::new(x, g.tracks.bottom())], 1.0, theme::PLAYHEAD);
    let head = [
        Pos2::new(x - 6.0, top + 6.0),
        Pos2::new(x + 6.0, top + 6.0),
        Pos2::new(x + 6.0, top + 14.0),
        Pos2::new(x, top + 20.0),
        Pos2::new(x - 6.0, top + 14.0),
    ];
    p.convex_polygon(&head, theme::PLAYHEAD);
}

/// Big timecode in the corner above the headers (like a pro NLE).
pub fn corner(view: &Entity<EditorView>) -> Canvas<()> {
    editor_canvas(view, |v, p, r| {
        p.rect_filled(r, 0.0, theme::BG_HEADER);
        let tc = Timecode::format(v.e.engine.playhead(), v.e.project.timeline.rate, 1);
        p.text(r.left_center() + vec2(12.0, 0.0), Align2::LEFT_CENTER, tc, &fonts::mono(19.0), theme::TEXT);
        p.line_segment([r.left_bottom(), r.right_bottom()], 1.0, theme::LINE);
    })
}
