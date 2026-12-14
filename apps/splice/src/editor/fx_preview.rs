//! Effects library previews rendered with the real effect code: two small
//! sample pictures, transitions playing between them, effects and filters
//! applied to them. Hovered items move; the rest are cached thumbnails.

use super::effects::Effect;
use super::render::raster::{self, Image};
use super::Editor;
use egui::{Color32, ColorImage, Painter, Pos2, Rect, TextureHandle, TextureOptions};
use splice_core::geom::{resolve, Affine, Picture};
use splice_core::{Fx, Look};
use splice_fx::Recipe;
use std::collections::HashMap;

pub(crate) const W: usize = 128;
pub(crate) const H: usize = 72;
/// New thumbnails per frame (the rest follow in the next frames).
const PER_FRAME: usize = 6;

#[derive(Default)]
pub struct Thumbs {
    tex: HashMap<String, TextureHandle>,
    live: Option<TextureHandle>,
    samples: Option<(Vec<u8>, Vec<u8>)>,
    pass: (u64, usize),
}

fn smooth(a: f32, b: f32, x: f32) -> f32 {
    let t = ((x - a) / (b - a)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Mountain lake in the morning (picture A).
fn sample_a() -> Vec<u8> {
    let mut px = Vec::with_capacity(W * H * 4);
    for y in 0..H {
        for x in 0..W {
            let (u, v) = (x as f32 / W as f32, y as f32 / H as f32);
            let sky = |v: f32| [0.25 + 0.6 * v, 0.45 + 0.4 * v, 0.78 - 0.1 * v];
            let sun = (1.0 - ((u - 0.72) * 1.78).hypot(v - 0.28) / 0.09).clamp(0.0, 1.0);
            let mut c = sky(v / 0.6);
            c = c.map(|k| k + sun * 0.6);
            let far = 0.40 + 0.07 * (u * 7.0).sin() + 0.04 * (u * 17.0 + 1.0).sin();
            let near = 0.50 + 0.05 * (u * 5.0 + 2.0).sin();
            if v > far {
                c = [0.22, 0.32, 0.42];
            }
            if v > near {
                c = [0.12, 0.22, 0.18];
            }
            if v > 0.62 {
                let m = sky((1.24 - v) / 0.6);
                let ripple = 0.04 * ((v * 90.0).sin() * (u * 8.0).cos());
                c = [m[0] * 0.55 + ripple, m[1] * 0.62 + ripple, m[2] * 0.75 + ripple];
            }
            if v > 0.86 + 0.03 * (u * 23.0).sin() {
                c = [0.16, 0.34, 0.14];
            }
            px.extend(c.map(|k| (k.clamp(0.0, 1.0) * 255.0) as u8));
            px.push(255);
        }
    }
    px
}

/// Sunset over the sea with a skyline (picture B).
fn sample_b() -> Vec<u8> {
    let mut px = Vec::with_capacity(W * H * 4);
    for y in 0..H {
        for x in 0..W {
            let (u, v) = (x as f32 / W as f32, y as f32 / H as f32);
            let k = v / 0.6;
            let mut c = [0.55 + 0.45 * k, 0.2 + 0.45 * k, 0.45 - 0.2 * k];
            let d = ((u - 0.35) * 1.78).hypot(v - 0.5);
            c = c.map(|q| q + (1.0 - d / 0.12).clamp(0.0, 1.0) * 0.8 + (1.0 - d / 0.4).clamp(0.0, 1.0) * 0.15);
            let block = (u * 16.0) as i64;
            let tall = 0.38 + 0.18 * splice_fx::buf::hash(block, 3, 5);
            if v > tall && v < 0.6 && u > 0.55 {
                c = [0.12, 0.08, 0.16];
                if splice_fx::buf::hash((u * 64.0) as i64, (v * 40.0) as i64, 9) > 0.8 {
                    c = [0.95, 0.8, 0.4];
                }
            }
            if v >= 0.6 {
                let glint = (1.0 - ((u - 0.35).abs() / (0.05 + (v - 0.6))).min(1.0)) * smooth(0.0, 1.0, ((v * 120.0).sin() + 1.0) * 0.5);
                c = [0.1 + 0.6 * glint, 0.14 + 0.45 * glint, 0.24 + 0.2 * glint];
            }
            px.extend(c.map(|k| (k.clamp(0.0, 1.0) * 255.0) as u8));
            px.push(255);
        }
    }
    px
}

/// The two sample pictures (A, B).
pub(crate) fn samples() -> (Vec<u8>, Vec<u8>) {
    (sample_a(), sample_b())
}

/// Pixels over a dark checkerboard (shows keyed or cropped areas).
fn over_checker(rgba: &[u8]) -> Vec<u8> {
    let mut out = Vec::with_capacity(W * H * 4);
    for (i, p) in rgba.chunks(4).enumerate() {
        let (x, y) = (i % W, i / W);
        let bg = if (x / 8 + y / 8) % 2 == 0 { 40.0 } else { 62.0 };
        let a = p[3] as f32 / 255.0;
        out.extend((0..3).map(|c| (p[c] as f32 * a + bg * (1.0 - a)) as u8));
        out.push(255);
    }
    out
}

/// Preview of `fx` as W × H RGBA (None: no rendered preview for it).
pub(crate) fn render(a: &[u8], b: &[u8], fx: Effect, phase: f32, wipe: Option<f32>) -> Option<Vec<u8>> {
    let recipe = |fx: Vec<Fx>, look: Option<Look>| Recipe { fx, look, time: phase * 2.0, frame: (phase * 50.0) as i64, ..Default::default() };
    let processed = match fx {
        Effect::Video(kind) => splice_fx::apply(a, W, H, &recipe(vec![Fx::new(kind)], None)),
        Effect::Filter(kind) => splice_fx::apply(a, W, H, &recipe(vec![], Some(Look { kind, amount: 1.0 }))),
        Effect::Transition(kind) => {
            let t = splice_core::Transition::new(kind, 30).ease.apply(phase);
            let (fa, fb) = splice_core::transition_fx::source_fx(kind, t);
            let r = |fx| Recipe { fx, time: phase, frame: (phase * 24.0) as i64, ..Default::default() };
            let (ia, ib) = (splice_fx::apply(a, W, H, &r(fa)), splice_fx::apply(b, W, H, &r(fb)));
            let (wf, hf) = (W as f32, H as f32);
            let pic = Picture { to_frame: Affine::scale(wf, hf), alpha: 1.0 };
            let pieces = splice_core::shapes::pieces(kind, t, wf, hf);
            let polys: Vec<_> = resolve(&pieces, Some(&pic), Some(&pic), (wf, hf))
                .into_iter()
                .map(|p| {
                    let img = match p.src {
                        splice_core::geom::Src::A => Some(Image { w: W, h: H, rgba: &ia }),
                        splice_core::geom::Src::B => Some(Image { w: W, h: H, rgba: &ib }),
                        _ => None,
                    };
                    (p, img)
                })
                .collect();
            let mut rgb = vec![0u8; W * H * 3];
            raster::draw(&mut rgb, W, H, &polys);
            return Some(rgb.chunks(3).flat_map(|c| [c[0], c[1], c[2], 255]).collect());
        }
        _ => return None,
    };
    let mut out = processed;
    if let Some(split) = wipe {
        let edge = (split * W as f32) as usize;
        for y in 0..H {
            let row = y * W * 4;
            out[row..row + edge.min(W) * 4].copy_from_slice(&a[row..row + edge.min(W) * 4]);
            if edge < W {
                out[row + edge * 4..row + edge * 4 + 4].copy_from_slice(&[255, 255, 255, 255]);
            }
        }
    }
    Some(over_checker(&out))
}

/// Paints the preview of `fx` into `r`. False = no rendered preview for it.
pub fn paint(e: &mut Editor, ctx: &egui::Context, p: &Painter, r: Rect, fx: Effect, hovered: bool) -> bool {
    if !matches!(fx, Effect::Transition(_) | Effect::Filter(_) | Effect::Video(_)) {
        return false;
    }
    let th = &mut e.thumbs;
    let (a, b) = th.samples.get_or_insert_with(samples).clone();
    let uv = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    if hovered {
        let time = ctx.input(|i| i.time) as f32;
        let (phase, wipe) = match fx {
            Effect::Transition(_) => (((time % 1.6) / 1.2).min(1.0), None),
            Effect::Video(k) if k.animated() => ((time * 0.5) % 1.0, None),
            _ => (0.5, Some(0.5 + 0.45 * (time * 2.0).sin())),
        };
        if let Some(img) = render(&a, &b, fx, phase, wipe).map(|px| ColorImage::from_rgba_unmultiplied([W, H], &px)) {
            let tex = th.live.get_or_insert_with(|| ctx.load_texture("fx-live", img.clone(), TextureOptions::LINEAR));
            tex.set(img, TextureOptions::LINEAR);
            p.image(tex.id(), r, uv, Color32::WHITE);
        }
        ctx.request_repaint();
        return true;
    }
    let key = format!("{fx:?}");
    if !th.tex.contains_key(&key) {
        let pass = ctx.cumulative_pass_nr();
        if th.pass.0 != pass {
            th.pass = (pass, 0);
        }
        if th.pass.1 >= PER_FRAME {
            ctx.request_repaint();
            p.rect_filled(r, 2.0, Color32::from_gray(30));
            return true;
        }
        th.pass.1 += 1;
        let phase = if matches!(fx, Effect::Transition(_)) { 0.42 } else { 0.4 };
        if let Some(img) = render(&a, &b, fx, phase, None).map(|px| ColorImage::from_rgba_unmultiplied([W, H], &px)) {
            th.tex.insert(key.clone(), ctx.load_texture(format!("fx-{key}"), img, TextureOptions::LINEAR));
        }
    }
    if let Some(t) = th.tex.get(&key) {
        p.image(t.id(), r, uv, Color32::WHITE);
    }
    true
}
