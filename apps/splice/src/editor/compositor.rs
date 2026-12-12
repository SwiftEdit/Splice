//! Draws the program picture: every visible video layer is a textured quad,
//! so transforms, opacity and fades are composited on the GPU for free.

use super::Editor;
use egui::{Color32, ColorImage, Mesh, Painter, Pos2, Rect, TextureHandle, TextureId, TextureOptions, Vec2};
use splice_core::{Clip, MediaInfo, TrackKind};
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

/// Screen-space corners of a clip's picture inside `canvas`.
pub fn clip_quad(clip: &Clip, info: &MediaInfo, tl_w: f32, tl_h: f32, canvas: Rect) -> [Pos2; 4] {
    let (w, h) = (info.width.max(1) as f32, info.height.max(1) as f32);
    let fit = (tl_w / w).min(tl_h / h);
    let s = canvas.width() / tl_w;
    let t = &clip.transform;
    let half = Vec2::new(w * fit * t.zoom * s * 0.5, h * fit * t.zoom * s * 0.5);
    let center = canvas.center() + Vec2::new(t.x * s, -t.y * s);
    let rot = egui::emath::Rot2::from_angle(t.rotation.to_radians());
    [(-1.0, -1.0), (1.0, -1.0), (1.0, 1.0), (-1.0, 1.0)].map(|(sx, sy)| center + rot * Vec2::new(sx * half.x, sy * half.y))
}

fn quad_mesh(tex: TextureId, corners: [Pos2; 4], flip: (bool, bool), tint: Color32) -> Mesh {
    let (u0, u1) = if flip.0 { (1.0, 0.0) } else { (0.0, 1.0) };
    let (v0, v1) = if flip.1 { (1.0, 0.0) } else { (0.0, 1.0) };
    let uvs = [Pos2::new(u0, v0), Pos2::new(u1, v0), Pos2::new(u1, v1), Pos2::new(u0, v1)];
    let mut mesh = Mesh::with_texture(tex);
    for (p, uv) in corners.iter().zip(uvs) {
        mesh.vertices.push(egui::epaint::Vertex { pos: *p, uv, color: tint });
    }
    mesh.add_triangle(0, 1, 2);
    mesh.add_triangle(0, 2, 3);
    mesh
}

/// Paints all layers at the playhead. Returns `true` if every layer showed
/// its exact frame (false = a frame was late and a neighbour was held).
pub fn paint_program(e: &mut Editor, ctx: &egui::Context, painter: &Painter, canvas: Rect) -> bool {
    let tl = e.project.timeline.clone();
    let f = e.engine.playhead();
    let ff = e.engine.playhead_f64();
    let mut exact = true;
    for (slot, track) in tl.tracks_of(TrackKind::Video).enumerate() {
        if !track.enabled {
            continue;
        }
        let Some(clip) = tl.clip_at(track.id, f).filter(|c| c.enabled) else { continue };
        let Some(info) = e.project.media(clip.media).filter(|m| m.has_video()) else { continue };
        let mf = e.engine.media_frame_index(info, clip.source_frame(f));
        exact &= e.engine.has_frame(clip.media, mf);
        let tex = match e.engine.video_frame(clip.media, mf) {
            Some(frame) => Some(e.layers.upload(ctx, &format!("p{slot}"), &frame)),
            None => e.assets.get(clip.media).and_then(|a| a.strip_at(tl.rate.frame_to_secs(clip.source_frame(f)))).map(|t| t.id()),
        };
        let Some(tex) = tex else { continue };
        let alpha = clip.transform.opacity * clip.fade_gain(ff);
        let corners = clip_quad(clip, info, tl.width as f32, tl.height as f32, canvas);
        let flip = (clip.transform.flip_h, clip.transform.flip_v);
        painter.add(quad_mesh(tex, corners, flip, Color32::WHITE.gamma_multiply(alpha)));
    }
    exact
}

/// Draws a single (source) frame letterboxed into `rect`.
pub fn paint_frame(painter: &Painter, rect: Rect, tex: TextureId, size: Vec2) {
    let fit = (rect.width() / size.x).min(rect.height() / size.y);
    let r = Rect::from_center_size(rect.center(), size * fit);
    painter.image(tex, r, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
}
