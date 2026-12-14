//! Clip painting: filmstrips for video, per-channel waveforms for audio,
//! fades, keyframe marks, transition bands (GPUI side of
//! `crate::editor::timeline::clips` and `animate::paint_marks`).

use crate::editor::assets::MediaAssets;
use gpui::{px, Corners, RenderImage, Rgba};
use splice_core::track::db_to_gain;
use splice_core::{ChannelLayout, Clip, FrameRate, MediaInfo, TrackKind};
use splice_ui::gp::brand::render_image;
use splice_ui::gp::paint::{bounds, Painter};
use splice_ui::gp::{fonts, theme, Align2, Pos2, Rect, Vec2};
use splice_ui::icons;
use std::collections::HashMap;
use std::sync::Arc;

pub struct ClipStyle {
    pub selected: bool,
    pub ghost: bool,
    pub highlight: bool,
    /// Settings: filmstrips on video clips, waveforms on audio clips.
    pub thumbs: bool,
    pub waves: bool,
}

/// egui `Color32::from_black_alpha`.
pub fn black(a: u8) -> Rgba {
    Rgba { r: 0.0, g: 0.0, b: 0.0, a: a as f32 / 255.0 }
}

/// egui `Color32::from_white_alpha`.
pub fn white(a: u8) -> Rgba {
    Rgba { r: 1.0, g: 1.0, b: 1.0, a: a as f32 / 255.0 }
}

/// Rect with only the top (`top = true`) or bottom corners rounded.
fn rect_half_round(p: &mut Painter, r: Rect, radius: f32, top: bool, color: impl Into<gpui::Background>) {
    let (t, b) = if top { (px(radius), px(0.0)) } else { (px(0.0), px(radius)) };
    let corners = Corners { top_left: t, top_right: t, bottom_right: b, bottom_left: b };
    p.window.paint_quad(gpui::fill(bounds(r), color).corner_radii(corners));
}

/// Everything a clip needs from the editor besides the clip itself.
pub struct ClipCtx<'a> {
    pub kind: TrackKind,
    pub media: Option<&'a MediaInfo>,
    pub assets: Option<&'a MediaAssets>,
    pub ppf: f32,
    pub rate: FrameRate,
}

/// Paints `clip` in `rect`; `clip_rect` is the visible tracks area.
pub fn paint(p: &mut Painter, thumbs: &mut HashMap<usize, Arc<RenderImage>>, clip_rect: Rect, clip: &Clip, rect: Rect, c: &ClipCtx, style: ClipStyle) {
    let visible = rect.intersect(clip_rect);
    if visible.width() <= 0.0 {
        return;
    }
    let r = rect.shrink2(Vec2::new(0.0, 1.0));
    let surround = c.media.is_some_and(|m| m.audio_layout().is_surround());
    let still = c.media.is_some_and(|m| m.kind == splice_core::MediaKind::Image);
    let (dark, light) = match c.kind {
        TrackKind::Video if still => (theme::alpha(theme::CLIP_STILL, 0.55), theme::hsla(theme::CLIP_STILL)),
        TrackKind::Video => (theme::hsla(theme::CLIP_VIDEO_DARK), theme::hsla(theme::CLIP_VIDEO)),
        TrackKind::Audio if surround => (theme::alpha(theme::CLIP_SURROUND, 0.45), theme::hsla(theme::CLIP_SURROUND)),
        TrackKind::Audio => (theme::hsla(theme::CLIP_AUDIO_DARK), theme::hsla(theme::CLIP_AUDIO)),
    };
    p.rect_filled(r, 3.0, dark);
    let label_h = 15.0;
    match c.kind {
        TrackKind::Video => {
            let strip = Rect::from_min_max(r.min, Pos2::new(r.right(), r.bottom() - label_h));
            if style.thumbs {
                paint_filmstrip(p, thumbs, clip_rect, clip, strip, c, dark);
            }
            let lr = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - label_h), r.max);
            rect_half_round(p, lr, 3.0, false, light);
            label(p, clip_rect, clip, lr, None);
        }
        TrackKind::Audio => {
            let lr = Rect::from_min_size(r.min, Vec2::new(r.width(), label_h));
            rect_half_round(p, lr, 3.0, true, light);
            let badge = c.media.map(|m| m.audio_layout()).filter(|l| *l != ChannelLayout::Stereo).map(|l| l.badge());
            label(p, clip_rect, clip, lr, badge.as_deref());
            let wave = Rect::from_min_max(Pos2::new(r.left(), lr.bottom()), r.max);
            if style.waves {
                paint_waveform(p, clip_rect, clip, wave, c);
            }
        }
    }
    paint_fades(p, clip, r, c.ppf);
    paint_marks(p, clip, r, c.ppf);
    if !clip.enabled || clip.audio.muted && c.kind == TrackKind::Audio {
        p.rect_filled(r, 3.0, black(130));
    }
    if style.selected {
        p.rect_stroke(r, 3.0, 2.0, theme::SELECT);
    } else if style.highlight {
        p.rect_stroke(r, 3.0, 2.0, theme::ACCENT);
    } else {
        p.rect_stroke(r, 3.0, 1.0, black(160));
    }
    if style.ghost {
        p.rect_filled(r, 3.0, white(22));
    }
}

fn label(p: &mut Painter, clip_rect: Rect, clip: &Clip, r: Rect, badge: Option<&str>) {
    p.clip(r.intersect(clip_rect), |p| {
        let y = r.center().y;
        let mut x = r.left() + 5.0;
        if clip.link.is_some() {
            p.text(Pos2::new(x, y), Align2::LEFT_CENTER, icons::LINK, &fonts::regular(10.0), white(200));
            x += 13.0;
        }
        if let Some(b) = badge {
            let br = p.text(Pos2::new(x, y), Align2::LEFT_CENTER, b.to_string(), &fonts::semibold(9.5), white(255));
            x = br.right() + 6.0;
        }
        p.text(Pos2::new(x, y), Align2::LEFT_CENTER, clip.name.clone(), &fonts::regular(10.5), white(255));
    });
}

/// Filmstrip tiles across the clip; each tile is uploaded once and cached.
fn paint_filmstrip(p: &mut Painter, thumbs: &mut HashMap<usize, Arc<RenderImage>>, clip_rect: Rect, clip: &Clip, r: Rect, c: &ClipCtx, dark: gpui::Hsla) {
    let Some(a) = c.assets.filter(|a| !a.frames.is_empty()) else { return };
    let f0 = &a.frames[0];
    let tile_w = (r.height() * f0.width as f32 / f0.height.max(1) as f32).max(8.0);
    let vis = r.intersect(clip_rect);
    p.clip(vis, |p| {
        let first = ((vis.left() - r.left()) / tile_w).floor().max(0.0) as i32;
        let mut i = first;
        loop {
            let x = r.left() + i as f32 * tile_w;
            if x > vis.right() || x > r.right() {
                break;
            }
            let frames = (x - r.left()) / c.ppf;
            let secs = c.rate.frame_to_secs(clip.source_in + frames as i64);
            if let Some(f) = a.strip_index(secs).map(|i| &a.frames[i]) {
                let key = Arc::as_ptr(&f.rgba) as usize;
                let img = thumbs.entry(key).or_insert_with(|| render_image(f.width, f.height, &f.rgba)).clone();
                let tr = Rect::from_min_size(Pos2::new(x, r.top()), Vec2::new(tile_w, r.height()));
                p.image(&img, tr, 0.0);
                // egui tints the tiles with white at alpha 235: the clip colour shows through a little.
                p.rect_filled(tr, 0.0, gpui::Hsla { a: dark.a * 20.0 / 255.0, ..dark });
            }
            i += 1;
        }
    });
}

/// Peaks per 2 px column, only over the visible part of the clip.
fn paint_waveform(p: &mut Painter, clip_rect: Rect, clip: &Clip, r: Rect, c: &ClipCtx) {
    let Some(w) = c.assets.and_then(|a| a.waveform.as_ref()) else { return };
    // Only the channels this clip plays (split onto speaker tracks).
    let chans: Vec<usize> = (0..w.channels.len()).filter(|c| clip.channels.is_none_or(|m| *c >= 32 || m & (1 << c) != 0)).collect();
    let n = chans.len().max(1);
    let lanes = if r.height() / n as f32 >= 7.0 { n } else { 1 };
    let lane_h = r.height() / lanes as f32;
    let gain = db_to_gain(clip.audio.gain_db).min(4.0);
    let vis = r.intersect(clip_rect);
    if vis.width() <= 0.0 {
        return;
    }
    let (rate, ppf) = (c.rate, c.ppf);
    let step = 2.0;
    let px_secs = rate.frame_to_secs(1) * (step / ppf) as f64;
    let src0 = rate.frame_to_secs(clip.source_in);
    let color = theme::alpha(theme::WAVE, 0.9);
    let mut x = vis.left();
    while x < vis.right() {
        let t0 = src0 + rate.frame_to_secs(0) + ((x - r.left()) / ppf) as f64 * rate.frame_to_secs(1);
        let t1 = t0 + px_secs;
        let fade = clip.fade_gain(clip.start as f64 + ((x - r.left()) / ppf) as f64);
        for lane in 0..lanes {
            let pk = if lanes == 1 { chans.iter().map(|ch| w.peak(*ch, t0, t1)).fold(0.0, f32::max) } else { w.peak(chans[lane], t0, t1) };
            let hh = (pk * gain * fade).min(1.0) * (lane_h * 0.46);
            let cy = r.top() + lane_h * (lane as f32 + 0.5);
            if hh > 0.3 {
                p.line_segment([Pos2::new(x, cy - hh), Pos2::new(x, cy + hh)], step - 0.4, color);
            }
        }
        x += step;
    }
    for lane in 1..lanes {
        let y = r.top() + lane_h * lane as f32;
        p.line_segment([Pos2::new(vis.left(), y), Pos2::new(vis.right(), y)], 1.0, black(70));
    }
}

fn paint_fades(p: &mut Painter, clip: &Clip, r: Rect, ppf: f32) {
    if clip.fade_in > 0 {
        let w = (clip.fade_in as f32 * ppf).min(r.width());
        p.convex_polygon(&[r.left_top(), Pos2::new(r.left() + w, r.top()), r.left_bottom()], black(110));
        p.line_segment([r.left_bottom(), Pos2::new(r.left() + w, r.top())], 1.0, white(170));
    }
    if clip.fade_out > 0 {
        let w = (clip.fade_out as f32 * ppf).min(r.width());
        p.convex_polygon(&[Pos2::new(r.right() - w, r.top()), r.right_top(), r.right_bottom()], black(110));
        p.line_segment([Pos2::new(r.right() - w, r.top()), r.right_bottom()], 1.0, white(170));
    }
}

/// Keyframe marks along the bottom of a clip (egui `animate::paint_marks`).
fn paint_marks(p: &mut Painter, clip: &Clip, r: Rect, ppf: f32) {
    for f in clip.anim.frames() {
        let x = r.left() + f as f32 * ppf;
        if x < r.left() - 1.0 || x > r.right() + 1.0 {
            continue;
        }
        let c = Pos2::new(x, r.bottom() - 5.0);
        let d = 3.5;
        let pts = [Pos2::new(c.x, c.y - d), Pos2::new(c.x + d, c.y), Pos2::new(c.x, c.y + d), Pos2::new(c.x - d, c.y)];
        p.convex_polygon(&pts, theme::ACCENT_HOT);
        p.polyline(&[pts[0], pts[1], pts[2], pts[3], pts[0]], 1.0, black(160));
    }
}

/// Transition marks across the cuts: a bar over the overlap with its name.
pub fn paint_transitions<'a>(p: &mut Painter, clips: impl Iterator<Item = &'a Clip>, r: Rect, x_of: impl Fn(i64) -> f32) {
    for c in clips {
        let (Some(tr), Some((w0, w1))) = (c.transition, c.transition_window()) else { continue };
        let x0 = x_of(w0);
        let x1 = x_of(w1).max(x0 + 8.0);
        let band = Rect::from_min_max(Pos2::new(x0, r.top() + 3.0), Pos2::new(x1, r.top() + 17.0));
        p.rect(band, 3.0, theme::alpha(theme::ACCENT, 0.85), 1.0, black(150));
        let text = if band.width() > 70.0 { format!("{}  {}", icons::TRANSITION, tr.kind.name()) } else { icons::TRANSITION.to_string() };
        p.text_fit(band.center(), Align2::CENTER_CENTER, &text, &fonts::regular(9.5), gpui::black(), band.width() - 4.0);
    }
}
