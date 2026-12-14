//! Draws the program picture: every visible video layer is a textured quad,
//! so transforms, opacity and fades are composited on the GPU for free.

use super::Editor;
use egui::{Color32, ColorImage, Mesh, Painter, Pos2, Rect, TextureHandle, TextureId, TextureOptions, Vec2};
use splice_core::geom::{clip_picture, resolve, Affine, DrawPoly, Picture, Piece, Src};
use super::fx_worker::FxWorker;
use splice_core::{Clip, Fx, Layer, MediaInfo, TrackKind, Transform};
use splice_fx::Recipe;
use std::hash::{Hash, Hasher};
use splice_media::VideoFrame;
use std::collections::HashMap;
use std::sync::Arc;

/// One GPU texture per layer slot, re-uploaded only when the frame changes.
#[derive(Default)]
pub struct LayerTextures {
    slots: HashMap<String, (TextureHandle, usize)>,
}

impl LayerTextures {
    pub fn upload(&mut self, ctx: &egui::Context, slot: &str, frame: &Arc<VideoFrame>) -> TextureId {
        let key = Arc::as_ptr(&frame.rgba) as usize;
        let make = || ColorImage::from_rgba_unmultiplied([frame.width as usize, frame.height as usize], &frame.rgba);
        match self.slots.get_mut(slot) {
            Some((tex, shown)) => {
                if *shown != key {
                    tex.set(make(), TextureOptions::LINEAR);
                    *shown = key;
                }
                tex.id()
            }
            None => {
                let tex = ctx.load_texture(format!("layer-{slot}"), make(), TextureOptions::LINEAR);
                let id = tex.id();
                self.slots.insert(slot.to_string(), (tex, key));
                id
            }
        }
    }
}

/// Screen-space corners of a picture with transform `t` inside `canvas`.
pub fn clip_quad(t: &Transform, info: &MediaInfo, tl_w: f32, tl_h: f32, canvas: Rect) -> [Pos2; 4] {
    let pic = Picture::new(t, info, (tl_w, tl_h), 1.0);
    let s = canvas.width() / tl_w;
    [[0.0, 0.0], [1.0, 0.0], [1.0, 1.0], [0.0, 1.0]].map(|uv| {
        let p = pic.to_frame.apply(uv);
        canvas.min + Vec2::new(p[0] * s, p[1] * s)
    })
}

/// Turns resolved polygons into one egui mesh each.
pub fn poly_mesh(poly: &DrawPoly, tex: Option<TextureId>, canvas: Rect, scale: f32) -> Mesh {
    let tint = match poly.src {
        Src::Color(c) => Color32::from_rgb((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8),
        _ => Color32::WHITE,
    }
    .gamma_multiply(poly.alpha);
    let mut mesh = match tex {
        Some(t) => Mesh::with_texture(t),
        None => Mesh::default(),
    };
    for (p, uv) in poly.pts.iter().zip(&poly.uv) {
        let pos = canvas.min + Vec2::new(p[0] * scale, p[1] * scale);
        mesh.vertices.push(egui::epaint::Vertex { pos, uv: Pos2::new(uv[0], uv[1]), color: tint });
    }
    for i in 1..poly.pts.len().saturating_sub(1) as u32 {
        mesh.add_triangle(0, i, i + 1);
    }
    mesh
}

/// Texture for `clip` at timeline frame `f` (cache, else filmstrip, else
/// none), with its colour and effects (plus `extra` from a transition).
fn clip_texture(e: &mut Editor, ctx: &egui::Context, clip: &Clip, info: &MediaInfo, ff: f64, slot: &str, extra: Vec<Fx>) -> (Option<TextureId>, bool) {
    let f = ff.floor() as i64;
    let tl_rate = e.project.timeline.rate;
    let fps = tl_rate.as_f64();
    let mf = e.engine.media_frame_index(info, clip.source_frame(f));
    let mut exact = e.engine.has_frame(clip.media, mf);
    let Some(frame) = e.engine.video_frame(clip.media, mf) else {
        let strip = e.assets.get(clip.media).and_then(|a| a.strip_at(tl_rate.frame_to_secs(clip.source_frame(f).max(0)))).map(|t| t.id());
        return (strip, exact);
    };
    let recipe = Recipe::for_clip(clip, ff, fps, extra.clone());
    if recipe.is_empty() {
        return (Some(e.layers.upload(ctx, slot, &frame)), exact);
    }
    let key = |mf: i64, frame: &VideoFrame, r: &Recipe| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (clip.media, mf, frame.width, r.key()).hash(&mut h);
        h.finish()
    };
    let worker = e.fx.get_or_insert_with(|| {
        let ctx = ctx.clone();
        FxWorker::new(move || ctx.request_repaint())
    });
    let (shown, fresh) = worker.get(&format!("{slot}-{:?}", clip.id), key(mf, &frame, &recipe), &frame, recipe);
    if e.engine.is_playing() {
        let mf1 = e.engine.media_frame_index(info, clip.source_frame(f + 1));
        if let Some(next) = e.engine.video_frame(clip.media, mf1) {
            let r1 = Recipe::for_clip(clip, ff + 1.0, fps, extra);
            worker.ahead(key(mf1, &next, &r1), &next, r1);
        }
    }
    exact &= fresh;
    (Some(e.layers.upload(ctx, slot, shown.as_ref().unwrap_or(&frame))), exact)
}

/// Paints all layers at the playhead, transitions and keyframes included.
/// Returns `true` if every layer showed its exact frame (false = a frame was
/// late and a neighbour was held).
pub fn paint_program(e: &mut Editor, ctx: &egui::Context, painter: &Painter, canvas: Rect) -> bool {
    let tl = e.project.timeline.clone();
    let ff = e.engine.playhead_f64();
    let size = (tl.width as f32, tl.height as f32);
    let scale = canvas.width() / size.0;
    let mut exact = true;
    for (slot, track) in tl.tracks_of(TrackKind::Video).enumerate() {
        if !track.enabled {
            continue;
        }
        let (pieces, a, b, (fx_a, fx_b)) = match tl.layer_at(track.id, ff) {
            Some(Layer::Clip(c)) => (vec![Piece { src: Src::A, clip: None, m: Affine::IDENTITY, alpha: 1.0 }], Some(c), None, (vec![], vec![])),
            Some(Layer::Mix { a, b, kind, t }) => (splice_core::shapes::pieces(kind, t, size.0, size.1), a, Some(b), splice_core::transition_fx::source_fx(kind, t)),
            None => continue,
        };
        let mut layer = |c: Option<&Clip>, role: &str, extra: Vec<Fx>| -> Option<(Picture, Option<TextureId>)> {
            let c = c?;
            let info = e.project.media(c.media).filter(|m| m.has_video())?.clone();
            let (tex, ok) = clip_texture(e, ctx, c, &info, ff, &format!("p{slot}{role}"), extra);
            exact &= ok;
            Some((clip_picture(c, &info, size, ff), tex))
        };
        let pa = layer(a, "a", fx_a);
        let pb = layer(b, "b", fx_b);
        for poly in resolve(&pieces, pa.as_ref().map(|p| &p.0), pb.as_ref().map(|p| &p.0), size) {
            let tex = match poly.src {
                Src::A => pa.as_ref().and_then(|p| p.1),
                Src::B => pb.as_ref().and_then(|p| p.1),
                Src::Color(_) => None,
            };
            if tex.is_some() || matches!(poly.src, Src::Color(_)) {
                painter.add(poly_mesh(&poly, tex, canvas, scale));
            }
        }
    }
    exact
}

/// Draws a single (source) frame letterboxed into `rect`.
pub fn paint_frame(painter: &Painter, rect: Rect, tex: TextureId, size: Vec2) {
    let fit = (rect.width() / size.x).min(rect.height() / size.y);
    let r = Rect::from_center_size(rect.center(), size * fit);
    painter.image(tex, r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
}
