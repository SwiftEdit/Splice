//! Tiny animated previews in the effects library: transitions play between
//! two coloured pictures, animations move a picture inside a frame.

use super::effects::Effect;
use egui::{Color32, CornerRadius, Mesh, Painter, Pos2, Rect, Vec2};
use splice_core::geom::{resolve, Affine, DrawPoly, Picture, Src};
use splice_ui::theme;

const A: Color32 = Color32::from_rgb(52, 104, 140);
const B: Color32 = Color32::from_rgb(222, 132, 52);

fn fill(p: &Painter, poly: &DrawPoly, r: Rect, s: f32) {
    let col = match poly.src {
        Src::A => A,
        Src::B => B,
        Src::Color(c) => Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8),
    }
    .gamma_multiply(poly.alpha);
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
    let (w, h) = (192.0, 108.0);
    let s = r.width() / w;
    let p = p.with_clip_rect(r.intersect(p.clip_rect()));
    match fx {
        Effect::Transition(kind) => {
            p.rect_filled(r, CornerRadius::ZERO, Color32::BLACK);
            let pic = Picture { to_frame: Affine::scale(w, h), alpha: 1.0 };
            let tr = splice_core::Transition::new(kind, 30);
            let pieces = splice_core::shapes::pieces(kind, tr.ease.apply(t), w, h);
            for poly in resolve(&pieces, Some(&pic), Some(&pic), (w, h)) {
                fill(&p, &poly, r, s);
            }
            true
        }
        Effect::Animate(preset) => {
            p.rect_filled(r, CornerRadius::ZERO, theme::BG_DEEP);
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
            fill(&p, &DrawPoly { src: Src::B, pts, uv: Vec::new(), alpha: tf.opacity }, r, s);
            let _ = Pos2::ZERO;
            true
        }
        _ => false,
    }
}
