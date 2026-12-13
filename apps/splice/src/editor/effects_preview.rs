//! Tiny animated previews in the effects library: transitions play between
//! two coloured pictures, animations move a picture inside a frame.
//! The polygons ([`polys`]) are shared with the GPUI frontend.

use super::effects::Effect;
use egui::{Color32, CornerRadius, Mesh, Painter, Rect, Vec2};
use splice_core::geom::{resolve, Affine, DrawPoly, Picture, Src};
use splice_ui::theme;

const A: Color32 = Color32::from_rgb(52, 104, 140);
const B: Color32 = Color32::from_rgb(222, 132, 52);

/// Size of the frame the preview polygons are computed in.
pub const FRAME: (f32, f32) = (192.0, 108.0);

/// Polygons of the preview of `fx` at progress `t` in [`FRAME`] units, and
/// whether it is a transition (black background; else an animation on the
/// deep panel background). `None` = no preview for it.
pub fn polys(fx: Effect, t: f32) -> Option<(bool, Vec<DrawPoly>)> {
    let (w, h) = FRAME;
    match fx {
        Effect::Transition(kind) => {
            let pic = Picture { to_frame: Affine::scale(w, h), alpha: 1.0 };
            let tr = splice_core::Transition::new(kind, 30);
            let pieces = splice_core::shapes::pieces(kind, tr.ease.apply(t), w, h);
            Some((true, resolve(&pieces, Some(&pic), Some(&pic), (w, h))))
        }
        Effect::Animate(preset) => {
            let mut clip = splice_core::Clip::new(splice_core::MediaId::new(), splice_core::TrackId::new(), "", 0, 60);
            preset.apply(&mut clip, 36, 1920.0, 1080.0);
            let frames = clip.anim.frames();
            let (f0, f1) = (*frames.first().unwrap_or(&0), *frames.last().unwrap_or(&59));
            let local = f0 as f64 + (f1 - f0) as f64 * t as f64;
            let tf = clip.transform_at(local);
            let k = w / 1920.0;
            let m = Affine::translate(-0.5, -0.5)
                .then(Affine::scale(w * 0.6 * tf.zoom, h * 0.6 * tf.zoom))
                .then(Affine::rotate(tf.rotation))
                .then(Affine::translate(w * 0.5 + tf.x * k, h * 0.5 - tf.y * k));
            let pts = splice_core::geom::rect(0.0, 0.0, 1.0, 1.0).into_iter().map(|q| m.apply(q)).collect();
            Some((false, vec![DrawPoly { src: Src::B, pts, uv: Vec::new(), alpha: tf.opacity }]))
        }
        _ => None,
    }
}

/// Fill colour of a preview polygon as RGB (its opacity is `poly.alpha`).
pub fn poly_rgb(poly: &DrawPoly) -> [u8; 3] {
    match poly.src {
        Src::A => [A.r(), A.g(), A.b()],
        Src::B => [B.r(), B.g(), B.b()],
        Src::Color(c) => [(c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8],
    }
}

fn fill(p: &Painter, poly: &DrawPoly, r: Rect, s: f32) {
    let [cr, cg, cb] = poly_rgb(poly);
    let col = Color32::from_rgb(cr, cg, cb).gamma_multiply(poly.alpha);
    let mut mesh = Mesh::default();
    for q in &poly.pts {
        mesh.colored_vertex(r.min + Vec2::new(q[0] * s, q[1] * s), col);
    }
    for i in 1..poly.pts.len().saturating_sub(1) as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    p.add(mesh);
}

/// Paints the preview of `fx` at progress `t`. False = no preview for it.
pub fn paint(p: &Painter, r: Rect, fx: Effect, t: f32) -> bool {
    let Some((transition, polys)) = polys(fx, t) else {
        return false;
    };
    let s = r.width() / FRAME.0;
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    p.rect_filled(r, CornerRadius::ZERO, if transition { Color32::BLACK } else { theme::BG_DEEP });
    for poly in &polys {
        fill(&p, poly, r, s);
    }
    true
}
