//! Program and source pictures for the GPUI viewers (GPUI version of
//! `crate::editor::compositor`). GPUI cannot draw textured quads, so the
//! program picture is composited on the CPU with the export rasterizer at
//! the viewer's size in device pixels and uploaded as one image. Nothing is
//! redone while the inputs (polygons, frames, size) stay the same.

use crate::editor::render::raster::{self, Image};
use crate::editor::fx_worker::FxWorker;
use crate::editor::Editor;
use gpui::{RenderImage, Window};
use splice_core::geom::{clip_picture, resolve, Affine, DrawPoly, Piece, Src};
use splice_core::{Clip, Fx, Layer, MediaInfo, TrackKind};
use splice_fx::Recipe;
use std::hash::{Hash, Hasher};
use splice_media::VideoFrame;
use std::sync::Arc;

/// The last program picture and what it was made from.
#[derive(Default)]
pub struct ProgramImage {
    rgb: Vec<u8>,
    size: (usize, usize),
    polys: Vec<(DrawPoly, Option<usize>)>,
    frames: Vec<Arc<Vec<u8>>>,
    image: Option<Arc<RenderImage>>,
}

/// The last source picture (one decoded frame or filmstrip tile).
#[derive(Default)]
pub struct SourceImage {
    frame: Option<Arc<Vec<u8>>>,
    image: Option<Arc<RenderImage>>,
}

/// Frame for `clip` at timeline frame `ff`: decoded frame (with the clip's
/// colour and effects plus `extra` from a transition, computed on the effects
/// thread), else the filmstrip tile, else none; plus whether it is the exact,
/// finished frame (egui `clip_texture`).
fn clip_frame(e: &mut Editor, clip: &Clip, info: &MediaInfo, ff: f64, extra: Vec<Fx>) -> (Option<VideoFrame>, bool) {
    let f = ff.floor() as i64;
    let rate = e.project.timeline.rate;
    let fps = rate.as_f64();
    let mf = e.engine.media_frame_index(info, clip.source_frame(f));
    let mut exact = e.engine.has_frame(clip.media, mf);
    let Some(frame) = e.engine.video_frame(clip.media, mf) else {
        let tile = e.assets.get(clip.media).and_then(|a| Some(a.frames[a.strip_index(rate.frame_to_secs(clip.source_frame(f).max(0)))?].clone()));
        return (tile, exact);
    };
    let recipe = Recipe::for_clip(clip, ff, fps, extra.clone());
    if recipe.is_empty() {
        return (Some((*frame).clone()), exact);
    }
    let key = |mf: i64, frame: &VideoFrame, r: &Recipe| {
        let mut h = std::collections::hash_map::DefaultHasher::new();
        (clip.media, mf, frame.width, r.key()).hash(&mut h);
        h.finish()
    };
    // The viewer redraws on its own while effects are pending (`exact` false).
    let worker = e.fx.get_or_insert_with(|| FxWorker::new(|| {}));
    let (shown, fresh) = worker.get(&format!("gx-{:?}", clip.id), key(mf, &frame, &recipe), &frame, recipe);
    if e.engine.is_playing() {
        let mf1 = e.engine.media_frame_index(info, clip.source_frame(f + 1));
        if let Some(next) = e.engine.video_frame(clip.media, mf1) {
            let r1 = Recipe::for_clip(clip, ff + 1.0, fps, extra);
            worker.ahead(key(mf1, &next, &r1), &next, r1);
        }
    }
    exact &= fresh;
    (Some((*shown.unwrap_or(frame)).clone()), exact)
}

/// Program picture at the playhead, `w`×`h` device pixels, transitions and
/// keyframes included (same layers as `compositor::paint_program`). Returns
/// the image (`None` = nothing to show) and whether every layer showed its
/// exact frame.
pub fn program(e: &mut Editor, st: &mut ProgramImage, w: usize, h: usize, window: &mut Window) -> (Option<Arc<RenderImage>>, bool) {
    let tl = e.project.timeline.clone();
    let ff = e.engine.playhead_f64();
    let size = (tl.width as f32, tl.height as f32);
    let to_device = Affine::scale(w as f32 / size.0, h as f32 / size.1);
    let mut exact = true;
    let mut frames: Vec<VideoFrame> = Vec::new();
    let mut polys: Vec<(DrawPoly, Option<usize>)> = Vec::new();
    for track in tl.tracks_of(TrackKind::Video) {
        if !track.enabled {
            continue;
        }
        let (pieces, a, b, (fx_a, fx_b)) = match tl.layer_at(track.id, ff) {
            Some(Layer::Clip(c)) => (vec![Piece { src: Src::A, clip: None, m: Affine::IDENTITY, alpha: 1.0 }], Some(c), None, (vec![], vec![])),
            Some(Layer::Mix { a, b, kind, t }) => (splice_core::shapes::pieces(kind, t, size.0, size.1), a, Some(b), splice_core::transition_fx::source_fx(kind, t)),
            None => continue,
        };
        let mut layer = |c: Option<&Clip>, extra: Vec<Fx>| {
            let c = c?;
            let info = e.project.media(c.media).filter(|m| m.has_video())?.clone();
            let (frame, ok) = clip_frame(e, c, &info, ff, extra);
            exact &= ok;
            let idx = frame.map(|fr| {
                frames.push(fr);
                frames.len() - 1
            });
            Some((clip_picture(c, &info, size, ff), idx))
        };
        let pa = layer(a, fx_a);
        let pb = layer(b, fx_b);
        for mut poly in resolve(&pieces, pa.as_ref().map(|p| &p.0), pb.as_ref().map(|p| &p.0), size) {
            let owner = match poly.src {
                Src::A => pa.as_ref().and_then(|p| p.1),
                Src::B => pb.as_ref().and_then(|p| p.1),
                Src::Color(_) => None,
            };
            if owner.is_none() && !matches!(poly.src, Src::Color(_)) {
                continue;
            }
            poly.pts.iter_mut().for_each(|p| *p = to_device.apply(*p));
            polys.push((poly, owner));
        }
    }
    if w == 0 || h == 0 || polys.is_empty() {
        replace(&mut st.image, None, window);
        st.polys.clear();
        st.frames.clear();
        return (None, exact);
    }
    let same = st.image.is_some()
        && st.size == (w, h)
        && st.frames.len() == frames.len()
        && st.frames.iter().zip(&frames).all(|(a, b)| Arc::ptr_eq(a, &b.rgba))
        && st.polys.len() == polys.len()
        && st.polys.iter().zip(&polys).all(|(a, b)| a.1 == b.1 && same_poly(&a.0, &b.0));
    if !same {
        st.rgb.resize(w * h * 3, 0);
        st.rgb.fill(0);
        let drawn: Vec<(DrawPoly, Option<Image>)> = polys
            .iter()
            .map(|(p, o)| (p.clone(), o.map(|i| Image { w: frames[i].width as usize, h: frames[i].height as usize, rgba: &frames[i].rgba })))
            .collect();
        raster::draw(&mut st.rgb, w, h, &drawn);
        let mut bgra = vec![255u8; w * h * 4];
        for (d, s) in bgra.as_chunks_mut::<4>().0.iter_mut().zip(st.rgb.as_chunks::<3>().0) {
            *d = [s[2], s[1], s[0], 255];
        }
        replace(&mut st.image, Some(bgra_image(w as u32, h as u32, bgra)), window);
        st.size = (w, h);
        st.polys = polys;
        st.frames = frames.into_iter().map(|f| f.rgba).collect();
    }
    (st.image.clone(), exact)
}

/// Image of one source frame, re-uploaded only when the frame changes.
pub fn source(st: &mut SourceImage, frame: &VideoFrame, window: &mut Window) -> Option<Arc<RenderImage>> {
    let (w, h) = (frame.width as usize, frame.height as usize);
    if w == 0 || h == 0 || frame.rgba.len() < w * h * 4 {
        return None;
    }
    if !st.frame.as_ref().is_some_and(|f| Arc::ptr_eq(f, &frame.rgba)) || st.image.is_none() {
        let mut bgra = frame.rgba[..w * h * 4].to_vec();
        for px in bgra.as_chunks_mut::<4>().0 {
            px.swap(0, 2);
        }
        replace(&mut st.image, Some(bgra_image(w as u32, h as u32, bgra)), window);
        st.frame = Some(frame.rgba.clone());
    }
    st.image.clone()
}

/// Forgets the source picture (no media selected).
pub fn clear_source(st: &mut SourceImage, window: &mut Window) {
    replace(&mut st.image, None, window);
    st.frame = None;
}

fn same_poly(a: &DrawPoly, b: &DrawPoly) -> bool {
    a.src == b.src && a.alpha == b.alpha && a.pts == b.pts && a.uv == b.uv
}

/// GPUI image from BGRA pixels (what `brand::render_image` makes from RGBA,
/// without the extra copy).
fn bgra_image(w: u32, h: u32, bgra: Vec<u8>) -> Arc<RenderImage> {
    let buf = image::RgbaImage::from_raw(w, h, bgra).expect("pixel buffer matches size");
    Arc::new(RenderImage::new(vec![image::Frame::new(buf)]))
}

/// Stores `new` and frees the GPU memory of the image it replaces.
fn replace(slot: &mut Option<Arc<RenderImage>>, new: Option<Arc<RenderImage>>, window: &mut Window) {
    if let Some(old) = std::mem::replace(slot, new) {
        let _ = window.drop_image(old);
    }
}
