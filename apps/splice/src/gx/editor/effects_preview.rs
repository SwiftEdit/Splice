//! Tiny animated previews in the effects library (GPUI version of
//! `crate::editor::effects_preview`): the same polygons, filled as paths.

use crate::editor::effects::Effect;
use crate::editor::effects_preview::{poly_rgb, polys, FRAME};
use gpui::Rgba;
use splice_ui::gp::paint::Painter;
use splice_ui::gp::{theme, Pos2, Rect, Vec2};
use std::sync::OnceLock;
use std::time::Instant;

/// Seconds since the first call (egui `input.time`), for UI animations.
pub fn now() -> f64 {
    static START: OnceLock<Instant> = OnceLock::new();
    START.get_or_init(Instant::now).elapsed().as_secs_f64()
}

/// Paints the preview of `fx` at progress `t`. False = no preview for it.
pub fn paint(p: &mut Painter, r: Rect, fx: Effect, t: f32) -> bool {
    let Some((transition, polys)) = polys(fx, t) else {
        return false;
    };
    let s = r.width() / FRAME.0;
    p.clip(r, |p| {
        let bg: gpui::Hsla = if transition { gpui::black() } else { theme::BG_DEEP.into() };
        p.rect_filled(r, 0.0, bg);
        for poly in &polys {
            let [cr, cg, cb] = poly_rgb(poly);
            let col = Rgba { r: cr as f32 / 255.0, g: cg as f32 / 255.0, b: cb as f32 / 255.0, a: 1.0 };
            let pts: Vec<Pos2> = poly.pts.iter().map(|q| r.min + Vec2::new(q[0] * s, q[1] * s)).collect();
            p.convex_polygon(&pts, theme::alpha(col, poly.alpha));
        }
    });
    true
}
