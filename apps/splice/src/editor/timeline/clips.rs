//! Clip painting: filmstrips for video, per-channel waveforms for audio.

use super::super::assets::MediaAssets;
use egui::{Align2, Color32, CornerRadius, Painter, Pos2, Rect, Stroke, StrokeKind, Vec2};
use splice_core::track::db_to_gain;
use splice_core::{ChannelLayout, Clip, FrameRate, MediaInfo, TrackKind};
use splice_ui::{fonts, icons, theme};

pub struct ClipStyle {
    pub selected: bool,
    pub ghost: bool,
    pub highlight: bool,
    /// Settings: filmstrips on video clips, waveforms on audio clips.
    pub thumbs: bool,
    pub waves: bool,
}

pub fn paint(p: &Painter, clip: &Clip, rect: Rect, kind: TrackKind, media: Option<&MediaInfo>, assets: Option<&MediaAssets>, ppf: f32, rate: FrameRate, style: ClipStyle) {
    let visible = rect.intersect(p.clip_rect());
    if visible.width() <= 0.0 {
        return;
    }
    let r = rect.shrink2(Vec2::new(0.0, 1.0));
    let surround = media.is_some_and(|m| m.audio_layout().is_surround());
    let still = media.is_some_and(|m| m.kind == splice_core::MediaKind::Image);
    let (dark, light) = match kind {
        TrackKind::Video if still => (theme::CLIP_STILL.linear_multiply(0.55), theme::CLIP_STILL),
        TrackKind::Video => (theme::CLIP_VIDEO_DARK, theme::CLIP_VIDEO),
        TrackKind::Audio if surround => (theme::CLIP_SURROUND.linear_multiply(0.45), theme::CLIP_SURROUND),
        TrackKind::Audio => (theme::CLIP_AUDIO_DARK, theme::CLIP_AUDIO),
    };
    p.rect_filled(r, CornerRadius::same(3), dark);
    let label_h = 15.0;
    match kind {
        TrackKind::Video => {
            let strip = Rect::from_min_max(r.min, Pos2::new(r.right(), r.bottom() - label_h));
            if style.thumbs {
                paint_filmstrip(p, clip, strip, assets, ppf, rate);
            }
            let lr = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - label_h), r.max);
            p.rect_filled(lr, CornerRadius { nw: 0, ne: 0, sw: 3, se: 3 }, light);
            label(p, clip, lr, None);
        }
        TrackKind::Audio => {
            let lr = Rect::from_min_size(r.min, Vec2::new(r.width(), label_h));
            p.rect_filled(lr, CornerRadius { nw: 3, ne: 3, sw: 0, se: 0 }, light);
            let badge = media.map(|m| m.audio_layout()).filter(|l| *l != ChannelLayout::Stereo).map(|l| l.badge());
            label(p, clip, lr, badge.as_deref());
            let wave = Rect::from_min_max(Pos2::new(r.left(), lr.bottom()), r.max);
            if style.waves {
                paint_waveform(p, clip, wave, media, assets, ppf, rate);
            }
        }
    }
    paint_fades(p, clip, r, ppf);
    super::super::animate::paint_marks(p, clip, r, ppf);
    if !clip.enabled || clip.audio.muted && kind == TrackKind::Audio {
        p.rect_filled(r, CornerRadius::same(3), Color32::from_black_alpha(130));
    }
    let stroke = if style.selected {
        Stroke::new(2.0, theme::SELECT)
    } else if style.highlight {
        Stroke::new(2.0, theme::ACCENT)
    } else {
        Stroke::new(1.0, Color32::from_black_alpha(160))
    };
    p.rect_stroke(r, CornerRadius::same(3), stroke, StrokeKind::Inside);
    if style.ghost {
        p.rect_filled(r, CornerRadius::same(3), Color32::from_white_alpha(22));
    }
}

fn label(p: &Painter, clip: &Clip, r: Rect, badge: Option<&str>) {
    let pr = p.with_clip_rect(r.intersect(p.clip_rect()));
    let mut x = r.left() + 5.0;
    if clip.link.is_some() {
        pr.text(Pos2::new(x, r.center().y), Align2::LEFT_CENTER, icons::LINK, fonts::regular(10.0), Color32::from_white_alpha(200));
        x += 13.0;
    }
    if let Some(b) = badge {
        let br = pr.text(Pos2::new(x, r.center().y), Align2::LEFT_CENTER, b, fonts::semibold(9.5), Color32::WHITE);
        x = br.right() + 6.0;
    }
    pr.text(Pos2::new(x, r.center().y), Align2::LEFT_CENTER, &clip.name, fonts::regular(10.5), Color32::WHITE);
}

fn paint_filmstrip(p: &Painter, clip: &Clip, r: Rect, assets: Option<&MediaAssets>, ppf: f32, rate: FrameRate) {
    let Some(a) = assets.filter(|a| !a.strip.is_empty()) else { return };
    let tex_size = a.strip[0].resolution_vec2();
    let tile_w = (r.height() * tex_size.x / tex_size.y).max(8.0);
    let clip_rect = r.intersect(p.clip_rect());
    let pr = p.with_clip_rect(clip_rect);
    let first = ((clip_rect.left() - r.left()) / tile_w).floor().max(0.0) as i32;
    let mut i = first;
    loop {
        let x = r.left() + i as f32 * tile_w;
        if x > clip_rect.right() || x > r.right() {
            break;
        }
        let frames = (x - r.left()) / ppf;
        let secs = rate.frame_to_secs(clip.source_in + frames as i64);
        if let Some(t) = a.strip_at(secs) {
            let tr = Rect::from_min_size(Pos2::new(x, r.top()), Vec2::new(tile_w, r.height()));
            pr.image(t.id(), tr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::from_white_alpha(235));
        }
        i += 1;
    }
}

fn paint_waveform(p: &Painter, clip: &Clip, r: Rect, media: Option<&MediaInfo>, assets: Option<&MediaAssets>, ppf: f32, rate: FrameRate) {
    let Some(w) = assets.and_then(|a| a.waveform.as_ref()) else { return };
    // Only the channels this clip plays (split onto speaker tracks).
    let chans: Vec<usize> = (0..w.channels.len()).filter(|c| clip.channels.is_none_or(|m| *c >= 32 || m & (1 << c) != 0)).collect();
    let n = chans.len().max(1);
    let lanes = if r.height() / n as f32 >= 7.0 { n } else { 1 };
    let lane_h = r.height() / lanes as f32;
    let gain = db_to_gain(clip.audio.gain_db).min(4.0);
    let vis = r.intersect(p.clip_rect());
    if vis.width() <= 0.0 {
        return;
    }
    let step = 2.0;
    let px_secs = rate.frame_to_secs(1) * (step / ppf) as f64;
    let src0 = rate.frame_to_secs(clip.source_in);
    let _ = media;
    let mut x = vis.left();
    while x < vis.right() {
        let t0 = src0 + rate.frame_to_secs(0) + ((x - r.left()) / ppf) as f64 * rate.frame_to_secs(1);
        let t1 = t0 + px_secs;
        for lane in 0..lanes {
            let pk = if lanes == 1 { chans.iter().map(|c| w.peak(*c, t0, t1)).fold(0.0, f32::max) } else { w.peak(chans[lane], t0, t1) };
            let fade = clip.fade_gain(clip.start as f64 + ((x - r.left()) / ppf) as f64);
            let hh = (pk * gain * fade).min(1.0) * (lane_h * 0.46);
            let cy = r.top() + lane_h * (lane as f32 + 0.5);
            if hh > 0.3 {
                p.line_segment([Pos2::new(x, cy - hh), Pos2::new(x, cy + hh)], Stroke::new(step - 0.4, theme::WAVE.linear_multiply(0.9)));
            }
        }
        x += step;
    }
    if lanes > 1 {
        for lane in 1..lanes {
            let y = r.top() + lane_h * lane as f32;
            p.line_segment([Pos2::new(vis.left(), y), Pos2::new(vis.right(), y)], Stroke::new(1.0, Color32::from_black_alpha(70)));
        }
    }
}

fn paint_fades(p: &Painter, clip: &Clip, r: Rect, ppf: f32) {
    let shade = Color32::from_black_alpha(110);
    let line = Stroke::new(1.0, Color32::from_white_alpha(170));
    if clip.fade_in > 0 {
        let w = (clip.fade_in as f32 * ppf).min(r.width());
        let pts = vec![r.left_top(), Pos2::new(r.left() + w, r.top()), r.left_bottom()];
        p.add(egui::Shape::convex_polygon(pts, shade, Stroke::NONE));
        p.line_segment([r.left_bottom(), Pos2::new(r.left() + w, r.top())], line);
    }
    if clip.fade_out > 0 {
        let w = (clip.fade_out as f32 * ppf).min(r.width());
        let pts = vec![Pos2::new(r.right() - w, r.top()), r.right_top(), r.right_bottom()];
        p.add(egui::Shape::convex_polygon(pts, shade, Stroke::NONE));
        p.line_segment([Pos2::new(r.right() - w, r.top()), r.right_bottom()], line);
    }
}
