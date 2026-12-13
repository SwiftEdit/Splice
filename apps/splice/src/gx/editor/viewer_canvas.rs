//! The drawn part of the viewers: header, picture, scrub bar, and the
//! program viewer's picture overlay (GPUI version of the drawing in
//! `crate::editor::viewer`).

use super::viewer::{HEADER, SCRUB};
use super::{compositor, interactive_canvas, CanvasEvent, EditorView, Pointer};
use crate::editor::compositor::clip_quad;
use crate::editor::Editor;
use gpui::{Canvas, CursorStyle, Entity, Hitbox, MouseButton};
use splice_core::{ClipId, MediaInfo, Timecode, TrackKind, Transform};
use splice_ui::gp::paint::Painter;
use splice_ui::gp::{fonts, theme, Align2, Pos2, Rect, Vec2};

/// Header, image and scrub bar of a viewer canvas.
struct Areas {
    header: Rect,
    image: Rect,
    scrub: Rect,
}

fn areas(r: Rect) -> Areas {
    let header = Rect::from_min_size(r.min, Vec2::new(r.width(), HEADER));
    let scrub = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - SCRUB), r.max);
    let image = Rect::from_min_max(Pos2::new(r.left(), header.bottom()), Pos2::new(r.right(), scrub.top()));
    Areas { header, image, scrub }
}

fn canvas_for(image: Rect, w: f32, h: f32) -> Rect {
    let area = image.shrink(10.0);
    let fit = (area.width() / w).min(area.height() / h);
    Rect::from_center_size(area.center(), Vec2::new(w, h) * fit)
}

fn paint_header(p: &mut Painter, rect: Rect, title: &str, tc: String) {
    p.rect_filled(rect, 0.0, theme::BG_HEADER);
    let tcr = p.text(rect.right_center() - Vec2::new(10.0, 0.0), Align2::RIGHT_CENTER, tc, &fonts::mono(13.0), theme::TEXT);
    // Room for the cache dot left of the timecode.
    let room = tcr.left() - rect.left() - 36.0;
    p.text_fit(rect.left_center() + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, title, &fonts::regular(12.0), theme::TEXT, room);
}

// ---------------------------------------------------------------- source

pub fn source(view: &Entity<EditorView>) -> Canvas<Hitbox> {
    interactive_canvas(view, paint_source, |v, ev, rect, _, _| {
        let len = v.e.source.media.and_then(|m| v.e.project.media(m)).map(|i| i.default_frames(v.e.project.timeline.rate));
        let Some(len) = len else { return false };
        match scrub_input(&mut v.viewer.scrub, false, ev, areas(rect).scrub, len) {
            Some(f) => {
                v.e.source.frame = f;
                true
            }
            None => false,
        }
    })
}

fn paint_source(v: &mut EditorView, p: &mut Painter, rect: Rect, _: Pointer) {
    if (v.viewer.source_w - rect.width()).abs() > 0.5 {
        // The transport row decides from this width whether the media kind fits.
        v.viewer.source_w = rect.width();
        p.window.request_animation_frame();
    }
    if v.viewer.source_drag {
        if p.cx.has_active_drag() {
            p.window.set_window_cursor_style(CursorStyle::ClosedHand);
        } else {
            v.viewer.source_drag = false;
        }
    }
    let a = areas(rect);
    let e = &mut v.e;
    let rate = e.project.timeline.rate;
    let info = e.source.media.and_then(|m| e.project.media(m)).cloned();
    let title = info.as_ref().map(|i| i.name.clone()).unwrap_or_else(|| "Source".into());
    paint_header(p, a.header, &title, Timecode::format(e.source.frame, rate, 0));
    p.rect_filled(a.image, 0.0, theme::BG_DEEP);
    let Some(info) = info else {
        p.text(a.image.center(), Align2::CENTER_CENTER, "Select a clip in the Media Pool", &fonts::regular(12.0), theme::TEXT_FAINT);
        e.engine.set_source_interest(None);
        compositor::clear_source(&mut v.viewer.source, p.window);
        return;
    };
    let max = info.default_frames(rate);
    e.source.frame = e.source.frame.clamp(0, max - 1);
    if info.has_video() {
        let canvas = canvas_for(a.image, info.width as f32, info.height as f32);
        p.rect_filled(canvas, 0.0, gpui::black());
        let mf = e.engine.media_frame_index(&info, e.source.frame);
        e.engine.set_source_interest(Some((info.id, mf)));
        let frame = match e.engine.video_frame(info.id, mf) {
            Some(f) => Some((*f).clone()),
            None => e.assets.get(info.id).and_then(|a| Some(a.frames[a.strip_index(rate.frame_to_secs(e.source.frame))?].clone())),
        };
        if let Some(img) = frame.and_then(|f| compositor::source(&mut v.viewer.source, &f, p.window)) {
            // Letterboxed like `compositor::paint_frame`.
            let size = Vec2::new(info.width as f32, info.height as f32);
            let fit = (canvas.width() / size.x).min(canvas.height() / size.y);
            p.image(&img, Rect::from_center_size(canvas.center(), size * fit), 0.0);
        }
    } else {
        e.engine.set_source_interest(None);
        compositor::clear_source(&mut v.viewer.source, p.window);
        paint_big_waveform(e, p, a.image, &info);
    }
    paint_scrub(p, a.scrub, e.source.frame, max, (e.source.mark_in, e.source.mark_out));
}

fn paint_big_waveform(e: &Editor, p: &mut Painter, rect: Rect, info: &MediaInfo) {
    let Some(wave) = e.assets.get(info.id).and_then(|a| a.waveform.clone()) else { return };
    let n = wave.channels.len().max(1);
    let lane_h = (rect.height() - 20.0) / n as f32;
    let labels = info.audio_layout().labels();
    for ch in 0..n {
        let lane = Rect::from_min_size(Pos2::new(rect.left() + 30.0, rect.top() + 10.0 + ch as f32 * lane_h), Vec2::new(rect.width() - 40.0, lane_h - 2.0));
        p.rect_filled(lane, 2.0, theme::alpha(theme::CLIP_AUDIO_DARK, 0.6));
        p.text(Pos2::new(rect.left() + 8.0, lane.center().y), Align2::LEFT_CENTER, labels.get(ch).copied().unwrap_or("?"), &fonts::mono(10.0), theme::TEXT_DIM);
        let cols = lane.width().max(0.0) as usize;
        for x in 0..cols {
            let t0 = info.duration * x as f64 / cols as f64;
            let t1 = info.duration * (x + 1) as f64 / cols as f64;
            let hh = wave.peak(ch, t0, t1).min(1.0) * lane.height() * 0.48;
            let xx = lane.left() + x as f32;
            p.line_segment([Pos2::new(xx, lane.center().y - hh), Pos2::new(xx, lane.center().y + hh)], 1.0, theme::WAVE);
        }
    }
    let x = rect.left() + 30.0 + (rect.width() - 40.0) * (e.source.frame as f32 / info.default_frames(e.project.timeline.rate).max(1) as f32);
    p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], 1.5, theme::PLAYHEAD);
}

// ---------------------------------------------------------------- program

/// Picture drag in the program viewer.
pub struct XformDrag {
    clip: ClipId,
    /// Transform position when the drag began (snapping works on the raw position).
    start: (f32, f32),
    down: Pos2,
    /// Past egui's 6 px drag threshold: the picture follows the mouse.
    moving: bool,
    /// Snap lines shown while dragging (frame pixels).
    guides: (Option<f32>, Option<f32>),
}

pub fn program(view: &Entity<EditorView>) -> Canvas<Hitbox> {
    interactive_canvas(view, paint_program, program_input)
}

fn paint_program(v: &mut EditorView, p: &mut Painter, rect: Rect, pointer: Pointer) {
    let a = areas(rect);
    let e = &mut v.e;
    let ph = e.playhead();
    let (tw, th, rate, len) = (e.project.timeline.width as f32, e.project.timeline.height as f32, e.project.timeline.rate, e.project.timeline.duration().max(1));
    paint_header(p, a.header, &e.project.timeline.name, Timecode::format(ph, rate, 1));
    p.rect_filled(a.image, 0.0, theme::BG_DEEP);
    let canvas = canvas_for(a.image, tw, th);
    p.rect_filled(canvas, 0.0, gpui::black());
    let scale = p.window.scale_factor();
    let (w, h) = ((canvas.width() * scale).round().max(0.0) as usize, (canvas.height() * scale).round().max(0.0) as usize);
    let (img, exact) = compositor::program(e, &mut v.viewer.program, w, h, p.window);
    if let Some(img) = img {
        p.image(&img, canvas, 0.0);
    }
    if e.prefs.safe_areas {
        // Action safe (93 %) and title safe (90 %).
        for (k, alpha) in [(0.93, 0.55), (0.90, 0.35)] {
            p.rect_stroke(Rect::from_center_size(canvas.center(), canvas.size() * k), 0.0, 1.0, gpui::Hsla { a: alpha, ..gpui::white() });
        }
    }
    paint_overlay(v, p, canvas, pointer);
    // Playback health: green = frame from cache, amber = decoder catching up.
    let dot = if exact { theme::CACHE_READY } else { theme::METER_MID };
    p.circle_filled(a.header.right_center() - Vec2::new(122.0, 0.0), 3.5, dot);
    // The engine wants `scrub` every frame while the button is held.
    if let Some((true, f)) = v.viewer.scrub {
        v.e.engine.scrub(f);
    }
    paint_scrub(p, a.scrub, ph, len, (None, None));
}

/// The selected video clip under the playhead: id, transform at the
/// playhead, media, screen corners.
fn selected(e: &Editor, canvas: Rect) -> Option<(ClipId, Transform, MediaInfo, [Pos2; 4])> {
    let id = *e.selection.first()?;
    let tl = &e.project.timeline;
    let clip = tl.clip(id).filter(|c| c.contains(e.engine.playhead()))?;
    if tl.track(clip.track).is_none_or(|t| t.kind != TrackKind::Video) {
        return None;
    }
    let info = e.project.media(clip.media)?.clone();
    // Keyframed clips are shown (and moved) where they are at the playhead.
    let cur = clip.transform_at(e.engine.playhead_f64() - clip.start as f64);
    let q = clip_quad(&cur, &info, tl.width as f32, tl.height as f32, canvas);
    Some((id, cur, info, q))
}

/// Selected clip outline, corner handles and snap guides.
fn paint_overlay(v: &mut EditorView, p: &mut Painter, canvas: Rect, pointer: Pointer) {
    let Some((_, _, _, q)) = selected(&v.e, canvas) else { return };
    p.clip(canvas.expand(2.0), |p| {
        for i in 0..4 {
            p.line_segment([q[i], q[(i + 1) % 4]], 1.2, theme::SELECT);
            p.rect_filled(Rect::from_center_size(q[i], Vec2::splat(6.0)), 0.0, theme::SELECT);
        }
    });
    let k = canvas.width() / v.e.project.timeline.width as f32;
    if let Some(d) = &v.viewer.xform {
        if let Some(gx) = d.guides.0 {
            let sx = canvas.left() + gx * k;
            p.line_segment([Pos2::new(sx, canvas.top()), Pos2::new(sx, canvas.bottom())], 1.0, theme::ACCENT_HOT);
        }
        if let Some(gy) = d.guides.1 {
            let sy = canvas.top() + gy * k;
            p.line_segment([Pos2::new(canvas.left(), sy), Pos2::new(canvas.right(), sy)], 1.0, theme::ACCENT_HOT);
        }
        p.window.set_window_cursor_style(CursorStyle::ClosedHand);
    } else if pointer.over(Rect::from_points(&q).intersect(canvas)) {
        p.window.set_window_cursor_style(CursorStyle::OpenHand);
    }
}

fn program_input(v: &mut EditorView, ev: CanvasEvent, rect: Rect, _: &mut gpui::Window, _: &mut gpui::Context<EditorView>) -> bool {
    let a = areas(rect);
    let len = v.e.project.timeline.duration().max(1);
    let was_scrubbing = matches!(v.viewer.scrub, Some((true, _)));
    if let Some(f) = scrub_input(&mut v.viewer.scrub, true, ev, a.scrub, len) {
        v.e.engine.scrub(f);
        return true;
    }
    if was_scrubbing && v.viewer.scrub.is_none() {
        v.e.engine.end_scrub();
        return true;
    }
    let canvas = canvas_for(a.image, v.e.project.timeline.width as f32, v.e.project.timeline.height as f32);
    match ev {
        CanvasEvent::Down { pos, button: MouseButton::Left, .. } => {
            let Some((clip, cur, _, q)) = selected(&v.e, canvas) else { return false };
            if !Rect::from_points(&q).intersect(canvas).contains(pos) {
                return false;
            }
            v.viewer.xform = Some(XformDrag { clip, start: (cur.x, cur.y), down: pos, moving: false, guides: (None, None) });
            true
        }
        CanvasEvent::Move { pos, pressed: Some(MouseButton::Left), mods, .. } if v.viewer.xform.is_some() => {
            let d = v.viewer.xform.as_mut().expect("checked");
            // egui starts a drag only after the pointer moved 6 px.
            d.moving |= (pos - d.down).length() > 6.0;
            if d.moving {
                drag_picture(v, canvas, pos, mods.alt);
            }
            true
        }
        CanvasEvent::Up { button: MouseButton::Left, .. } => v.viewer.xform.take().is_some(),
        // Redraw for the hand cursor over the selected picture.
        CanvasEvent::Move { hovered: true, .. } => selected(&v.e, canvas).is_some(),
        _ => false,
    }
}

/// Moves the dragged picture with the mouse, snapping its edges and centre
/// to the frame edges and centre (unless Alt is held).
fn drag_picture(v: &mut EditorView, canvas: Rect, pos: Pos2, free: bool) {
    let Some(d) = v.viewer.xform.as_mut() else { return };
    let e = &mut v.e;
    let (w, h) = (e.project.timeline.width as f32, e.project.timeline.height as f32);
    let Some(clip) = e.project.timeline.clip(d.clip) else { return };
    let Some(info) = e.project.media(clip.media).cloned() else { return };
    let cur = clip.transform_at(e.engine.playhead_f64() - clip.start as f64);
    let s = w / canvas.width();
    let (mut x, mut y) = (d.start.0 + (pos.x - d.down.x) * s, d.start.1 - (pos.y - d.down.y) * s);
    d.guides = (None, None);
    if e.prefs.viewer_snap && !free {
        let moved = Transform { x, y, ..cur };
        let frame = Rect::from_min_size(Pos2::ZERO, Vec2::new(w, h));
        let b = Rect::from_points(&clip_quad(&moved, &info, w, h, frame));
        let threshold = 8.0 * s;
        if let Some((dx, at)) = crate::editor::viewer::snap_axis([b.left(), b.center().x, b.right()], [0.0, w / 2.0, w], threshold) {
            x += dx;
            d.guides.0 = Some(at);
        }
        if let Some((dy, at)) = crate::editor::viewer::snap_axis([b.top(), b.center().y, b.bottom()], [0.0, h / 2.0, h], threshold) {
            y -= dy; // frame y points down, transform y points up
            d.guides.1 = Some(at);
        }
    }
    let (id, at) = (d.clip, e.playhead());
    e.edit_live("Move Picture", |tl| {
        if let Some(c) = tl.clip_mut(id) {
            c.set_param(splice_core::Param::X, at - c.start, x);
            c.set_param(splice_core::Param::Y, at - c.start, y);
        }
    });
}

// ---------------------------------------------------------------- scrub bar

fn paint_scrub(p: &mut Painter, rect: Rect, frame: i64, len: i64, marks: (Option<i64>, Option<i64>)) {
    p.rect_filled(rect, 0.0, theme::BG_HEADER);
    let track = rect.shrink2(Vec2::new(10.0, 6.0));
    p.rect_filled(track, 2.0, theme::BG_DEEP);
    let x_of = |f: i64| track.left() + track.width() * (f as f32 / len.max(1) as f32);
    if marks.0.is_some() || marks.1.is_some() {
        let (a, b) = (marks.0.unwrap_or(0), marks.1.unwrap_or(len));
        p.rect_filled(Rect::from_x_y_ranges(x_of(a)..=x_of(b), track.y_range()), 0.0, theme::alpha(theme::ACCENT, 0.35));
    }
    let x = x_of(frame);
    p.rect_filled(Rect::from_x_y_ranges(track.left()..=x, track.y_range()), 2.0, theme::BG_HOVER);
    p.rect_filled(Rect::from_center_size(Pos2::new(x, rect.center().y), Vec2::new(2.0, rect.height() - 4.0)), 0.0, theme::PLAYHEAD);
}

/// Scrub bar mouse handling: press on the bar and drag. Returns the frame
/// under the mouse while the bar is held by this viewer (`program`).
fn scrub_input(held: &mut Option<(bool, i64)>, program: bool, ev: CanvasEvent, rect: Rect, len: i64) -> Option<i64> {
    let track = rect.shrink2(Vec2::new(10.0, 6.0));
    let frame_at = |pos: Pos2| (((pos.x - track.left()) / track.width()).clamp(0.0, 1.0) * len as f32) as i64;
    let mine = held.is_some_and(|(p, _)| p == program);
    let pos = match ev {
        CanvasEvent::Down { pos, button: MouseButton::Left, .. } if rect.contains(pos) => pos,
        CanvasEvent::Move { pos, .. } if mine => pos,
        CanvasEvent::Up { button: MouseButton::Left, .. } if mine => {
            *held = None;
            return None;
        }
        _ => return None,
    };
    let f = frame_at(pos).min(len - 1).max(0);
    *held = Some((program, f));
    Some(f)
}
