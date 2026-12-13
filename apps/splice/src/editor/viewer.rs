//! Source and program (timeline) viewers with transport controls.

use super::compositor;
use super::media_pool::DragMedia;
use super::Editor;
use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use splice_core::{MediaKind, Timecode};
use splice_ui::widgets::icon_button_sized;
use splice_ui::{fonts, icons, theme};

const HEADER: f32 = 28.0;
const SCRUB: f32 = 16.0;
const TRANSPORT: f32 = 34.0;

pub fn show_dual(e: &mut Editor, ui: &mut Ui) {
    // egui panels remember the size their content used: claim the whole panel.
    ui.expand_to_include_rect(ui.max_rect());
    let r = ui.max_rect();
    let left = Rect::from_min_max(r.min, Pos2::new(r.center().x - 1.0, r.bottom()));
    let right = Rect::from_min_max(Pos2::new(r.center().x + 1.0, r.top()), r.max);
    ui.painter().rect_filled(Rect::from_min_max(left.right_top(), right.left_bottom()), CornerRadius::ZERO, theme::LINE);
    ui.scope_builder(egui::UiBuilder::new().max_rect(left), |ui| source_viewer(e, ui));
    ui.scope_builder(egui::UiBuilder::new().max_rect(right), |ui| program_viewer(e, ui));
}

pub fn show_single(e: &mut Editor, ui: &mut Ui, source: bool) {
    // egui panels remember the size their content used: claim the whole panel.
    ui.expand_to_include_rect(ui.max_rect());
    if source {
        source_viewer(e, ui)
    } else {
        program_viewer(e, ui)
    }
}

/// In/out range of the source viewer (timeline frames), if marked.
pub fn source_range(e: &Editor) -> Option<(i64, i64)> {
    let info = e.project.media(e.source.media?)?;
    let max = info.default_frames(e.project.timeline.rate);
    let a = e.source.mark_in.unwrap_or(0).clamp(0, max - 1);
    let b = e.source.mark_out.unwrap_or(max).clamp(a + 1, max);
    (e.source.mark_in.is_some() || e.source.mark_out.is_some()).then_some((a, b - a))
}

struct Areas {
    header: Rect,
    image: Rect,
    scrub: Rect,
    transport: Rect,
}

fn areas(r: Rect) -> Areas {
    let header = Rect::from_min_size(r.min, Vec2::new(r.width(), HEADER));
    let transport = Rect::from_min_max(Pos2::new(r.left(), r.bottom() - TRANSPORT), r.max);
    let scrub = Rect::from_min_max(Pos2::new(r.left(), transport.top() - SCRUB), Pos2::new(r.right(), transport.top()));
    let image = Rect::from_min_max(Pos2::new(r.left(), header.bottom()), Pos2::new(r.right(), scrub.top()));
    Areas { header, image, scrub, transport }
}

fn paint_header(ui: &Ui, rect: Rect, title: &str, tc: &str, tc_color: Color32) {
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::ZERO, theme::BG_HEADER);
    let tcr = p.text(rect.right_center() - Vec2::new(10.0, 0.0), Align2::RIGHT_CENTER, tc, fonts::mono(13.0), tc_color);
    // Room for the cache dot left of the timecode.
    let room = tcr.left() - rect.left() - 36.0;
    splice_ui::widgets::text_fit(p, rect.left_center() + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, title, fonts::regular(12.0), theme::TEXT, room);
}

fn canvas_for(image: Rect, w: f32, h: f32) -> Rect {
    let area = image.shrink(10.0);
    let fit = (area.width() / w).min(area.height() / h);
    Rect::from_center_size(area.center(), Vec2::new(w, h) * fit)
}

fn source_viewer(e: &mut Editor, ui: &mut Ui) {
    let a = areas(ui.max_rect());
    let rate = e.project.timeline.rate;
    let info = e.source.media.and_then(|m| e.project.media(m)).cloned();
    let title = info.as_ref().map(|i| i.name.clone()).unwrap_or_else(|| "Source".into());
    let tc = Timecode::format(e.source.frame, rate, 0);
    paint_header(ui, a.header, &title, &tc, theme::TEXT);
    ui.painter().rect_filled(a.image, CornerRadius::ZERO, theme::BG_DEEP);
    let Some(info) = info else {
        ui.painter().text(a.image.center(), Align2::CENTER_CENTER, "Select a clip in the Media Pool", fonts::regular(12.0), theme::TEXT_FAINT);
        e.engine.set_source_interest(None);
        transport_placeholder(ui, a.transport);
        return;
    };
    let max = info.default_frames(rate);
    e.source.frame = e.source.frame.clamp(0, max - 1);
    if info.has_video() {
        let canvas = canvas_for(a.image, info.width as f32, info.height as f32);
        ui.painter().rect_filled(canvas, CornerRadius::ZERO, Color32::BLACK);
        let mf = e.engine.media_frame_index(&info, e.source.frame);
        e.engine.set_source_interest(Some((info.id, mf)));
        let tex = match e.engine.video_frame(info.id, mf) {
            Some(f) => Some(e.layers.upload(ui.ctx(), "source", &f)),
            None => e.assets.get(info.id).and_then(|a| a.strip_at(rate.frame_to_secs(e.source.frame))).map(|t| t.id()),
        };
        if let Some(t) = tex {
            compositor::paint_frame(ui.painter(), canvas, t, Vec2::new(info.width as f32, info.height as f32));
        }
    } else {
        e.engine.set_source_interest(None);
        paint_big_waveform(e, ui, a.image, &info);
    }
    // Drag the picture onto the timeline.
    let resp = ui.interact(a.image, ui.scope_id().with("source-drag"), Sense::drag());
    if resp.drag_started() {
        resp.dnd_set_drag_payload(DragMedia { media: info.id, range: source_range(e) });
    }
    if resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    let mut frame = e.source.frame;
    scrub_bar(ui, a.scrub, &mut frame, max, (e.source.mark_in, e.source.mark_out), "source-scrub");
    e.source.frame = frame;
    // Transport
    ui.scope_builder(egui::UiBuilder::new().max_rect(a.transport.shrink2(Vec2::new(8.0, 5.0))), |ui| {
        ui.horizontal_centered(|ui| {
            if icon_button_sized(ui, icons::SKIP_BACK, "Go to start", false, 24.0, 15.0).clicked() {
                e.source.frame = 0;
            }
            if icon_button_sized(ui, "{", "Mark in (I)", e.source.mark_in.is_some(), 24.0, 15.0).clicked() {
                e.source.mark_in = Some(e.source.frame);
            }
            if icon_button_sized(ui, "}", "Mark out (O)", e.source.mark_out.is_some(), 24.0, 15.0).clicked() {
                e.source.mark_out = Some(e.source.frame);
            }
            if icon_button_sized(ui, icons::SKIP_FORWARD, "Go to end", false, 24.0, 15.0).clicked() {
                e.source.frame = max - 1;
            }
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button(format!("{} Append", icons::ARROW_RIGHT)).on_hover_text("Append to timeline end (F12)").clicked() {
                    let r = source_range(e);
                    e.append_media(info.id, r);
                }
                if ui.button(format!("{} Insert", icons::PLUS)).on_hover_text("Overwrite at playhead (F9)").clicked() {
                    let r = source_range(e);
                    let ph = e.playhead();
                    e.insert_media(info.id, None, ph, r);
                }
                let kind = match info.kind {
                    MediaKind::Video => format!("{} · {} fps", info.resolution_label(), info.fps.map(|f| f.label()).unwrap_or_default()),
                    MediaKind::Image => format!("Still · {}", info.resolution_label()),
                    MediaKind::Audio => format!("Audio · {}", info.audio_layout().name()),
                };
                // Only when it fits next to the buttons; never squeezed.
                if ui.available_width() > 150.0 {
                    ui.add(egui::Label::new(egui::RichText::new(kind).font(fonts::regular(11.0)).color(theme::TEXT_FAINT)).truncate());
                }
            });
        });
    });
}

fn paint_big_waveform(e: &Editor, ui: &Ui, rect: Rect, info: &splice_core::MediaInfo) {
    let p = ui.painter();
    let Some(wave) = e.assets.get(info.id).and_then(|a| a.waveform.clone()) else { return };
    let n = wave.channels.len().max(1);
    let lane_h = (rect.height() - 20.0) / n as f32;
    let labels = info.audio_layout().labels();
    for ch in 0..n {
        let lane = Rect::from_min_size(Pos2::new(rect.left() + 30.0, rect.top() + 10.0 + ch as f32 * lane_h), Vec2::new(rect.width() - 40.0, lane_h - 2.0));
        p.rect_filled(lane, CornerRadius::same(2), theme::CLIP_AUDIO_DARK.linear_multiply(0.6));
        p.text(Pos2::new(rect.left() + 8.0, lane.center().y), Align2::LEFT_CENTER, labels.get(ch).copied().unwrap_or("?"), fonts::mono(10.0), theme::TEXT_DIM);
        let cols = lane.width() as usize;
        for x in 0..cols {
            let t0 = info.duration * x as f64 / cols as f64;
            let t1 = info.duration * (x + 1) as f64 / cols as f64;
            let pk = wave.peak(ch, t0, t1).min(1.0);
            let hh = pk * lane.height() * 0.48;
            let xx = lane.left() + x as f32;
            p.line_segment([Pos2::new(xx, lane.center().y - hh), Pos2::new(xx, lane.center().y + hh)], Stroke::new(1.0, theme::WAVE));
        }
    }
    let x = rect.left() + 30.0 + (rect.width() - 40.0) * (e.source.frame as f32 / info.default_frames(e.project.timeline.rate).max(1) as f32);
    p.line_segment([Pos2::new(x, rect.top()), Pos2::new(x, rect.bottom())], Stroke::new(1.5, theme::PLAYHEAD));
}

fn program_viewer(e: &mut Editor, ui: &mut Ui) {
    let a = areas(ui.max_rect());
    let tl = e.project.timeline.clone();
    let ph = e.playhead();
    let tc = Timecode::format(ph, tl.rate, 1);
    paint_header(ui, a.header, &tl.name, &tc, theme::TEXT);
    let p = ui.painter().clone();
    p.rect_filled(a.image, CornerRadius::ZERO, theme::BG_DEEP);
    let canvas = canvas_for(a.image, tl.width as f32, tl.height as f32);
    p.rect_filled(canvas, CornerRadius::ZERO, Color32::BLACK);
    let exact = compositor::paint_program(e, ui.ctx(), &p.with_clip_rect(canvas), canvas);
    if e.prefs.safe_areas {
        paint_safe_areas(&p, canvas);
    }
    transform_overlay(e, ui, canvas);
    // Playback health: green = frame from cache, amber = decoder catching up.
    let dot = if exact { theme::CACHE_READY } else { theme::METER_MID };
    p.circle_filled(a.header.right_center() - Vec2::new(122.0, 0.0), 3.5, dot);
    let mut frame = ph;
    let before = frame;
    if scrub_bar(ui, a.scrub, &mut frame, tl.duration().max(1), (None, None), "program-scrub") {
        e.engine.scrub(frame);
    } else if frame != before {
        e.engine.seek(frame);
    }
    ui.scope_builder(egui::UiBuilder::new().max_rect(a.transport.shrink2(Vec2::new(8.0, 4.0))), |ui| {
        ui.horizontal_centered(|ui| {
            let total = ui.available_width();
            ui.add_space((total / 2.0 - 120.0).max(0.0));
            let playing = e.engine.is_playing();
            let speed = e.engine.speed();
            if icon_button_sized(ui, icons::SKIP_BACK, "Go to start (Home)", false, 26.0, 16.0).clicked() {
                e.engine.seek(0);
            }
            if icon_button_sized(ui, icons::PREV, "Previous edit (↑)", false, 26.0, 16.0).clicked() {
                let pts = tl.snap_points(&[]);
                if let Some(p) = pts.iter().rev().find(|p| **p < ph) {
                    e.engine.seek(*p);
                }
            }
            if icon_button_sized(ui, icons::STOP, "Stop (K)", false, 26.0, 16.0).clicked() {
                e.engine.pause();
            }
            let icon = if playing && speed > 0 { icons::PAUSE } else { icons::PLAY };
            if icon_button_sized(ui, icon, "Play / Pause (Space)", playing && speed > 0, 26.0, 18.0).clicked() {
                e.engine.toggle();
            }
            if icon_button_sized(ui, icons::NEXT, "Next edit (↓)", false, 26.0, 16.0).clicked() {
                let pts = tl.snap_points(&[]);
                if let Some(p) = pts.iter().find(|p| **p > ph) {
                    e.engine.seek(*p);
                }
            }
            if icon_button_sized(ui, icons::SKIP_FORWARD, "Go to end (End)", false, 26.0, 16.0).clicked() {
                e.engine.seek(tl.duration());
            }
            if speed.abs() > 1 && playing {
                ui.label(egui::RichText::new(format!("{speed}×")).font(fonts::mono(11.0)).color(theme::ACCENT));
            }
        });
    });
}

/// Selected clip outline + drag-to-position in the program viewer.
fn transform_overlay(e: &mut Editor, ui: &mut Ui, canvas: Rect) {
    let Some(id) = e.selection.first().copied() else { return };
    let tl = &e.project.timeline;
    let Some(clip) = tl.clip(id).filter(|c| c.contains(e.engine.playhead())).cloned() else { return };
    if tl.track(clip.track).is_none_or(|t| t.kind != splice_core::TrackKind::Video) {
        return;
    }
    let Some(info) = e.project.media(clip.media).cloned() else { return };
    // Keyframed clips are shown (and moved) where they are at the playhead.
    let local = e.engine.playhead_f64() - clip.start as f64;
    let cur = clip.transform_at(local);
    let q = compositor::clip_quad(&cur, &info, tl.width as f32, tl.height as f32, canvas);
    let stroke = Stroke::new(1.2, theme::SELECT);
    let p = ui.painter().with_clip_rect(canvas.expand(2.0));
    for i in 0..4 {
        p.line_segment([q[i], q[(i + 1) % 4]], stroke);
        p.rect_filled(Rect::from_center_size(q[i], Vec2::splat(6.0)), CornerRadius::ZERO, theme::SELECT);
    }
    let bounds = Rect::from_points(&q).intersect(canvas);
    let resp = ui.interact(bounds, ui.scope_id().with("xform"), Sense::drag());
    let key = ui.scope_id().with("xform-start");
    if resp.drag_started() {
        // Remember where the drag began so snapping works on the raw position.
        ui.data_mut(|d| d.insert_temp(key, [cur.x, cur.y, 0.0, 0.0]));
    }
    if resp.dragged() {
        let s = tl.width as f32 / canvas.width();
        let d = resp.drag_delta();
        let mut st: [f32; 4] = ui.data(|m| m.get_temp(key)).unwrap_or([cur.x, cur.y, 0.0, 0.0]);
        st[2] += d.x * s;
        st[3] -= d.y * s;
        ui.data_mut(|m| m.insert_temp(key, st));
        let (mut x, mut y) = (st[0] + st[2], st[1] + st[3]);
        let free = ui.input(|i| i.modifiers.alt);
        let mut guides = (None, None);
        if e.prefs.viewer_snap && !free {
            let moved = splice_core::Transform { x, y, ..cur };
            let (w, h) = (tl.width as f32, tl.height as f32);
            let frame = Rect::from_min_size(egui::Pos2::ZERO, Vec2::new(w, h));
            let b = Rect::from_points(&compositor::clip_quad(&moved, &info, w, h, frame));
            let threshold = 8.0 * s;
            if let Some((dx, at)) = snap_axis([b.left(), b.center().x, b.right()], [0.0, w / 2.0, w], threshold) {
                x += dx;
                guides.0 = Some(at);
            }
            if let Some((dy, at)) = snap_axis([b.top(), b.center().y, b.bottom()], [0.0, h / 2.0, h], threshold) {
                y -= dy; // frame y points down, transform y points up
                guides.1 = Some(at);
            }
        }
        let guide = Stroke::new(1.0, theme::ACCENT_HOT);
        let k = canvas.width() / tl.width as f32;
        if let Some(gx) = guides.0 {
            let sx = canvas.left() + gx * k;
            p.line_segment([egui::pos2(sx, canvas.top()), egui::pos2(sx, canvas.bottom())], guide);
        }
        if let Some(gy) = guides.1 {
            let sy = canvas.top() + gy * k;
            p.line_segment([egui::pos2(canvas.left(), sy), egui::pos2(canvas.right(), sy)], guide);
        }
        let at = e.playhead();
        e.edit_live("Move Picture", |tl| {
            if let Some(c) = tl.clip_mut(id) {
                c.set_param(splice_core::Param::X, at - c.start, x);
                c.set_param(splice_core::Param::Y, at - c.start, y);
            }
        });
    }
    if resp.hovered() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Move);
    }
}

/// Returns true while the mouse button is held on the bar.
fn scrub_bar(ui: &mut Ui, rect: Rect, frame: &mut i64, len: i64, marks: (Option<i64>, Option<i64>), id: &str) -> bool {
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::ZERO, theme::BG_HEADER);
    let track = rect.shrink2(Vec2::new(10.0, 6.0));
    p.rect_filled(track, CornerRadius::same(2), theme::BG_DEEP);
    let x_of = |f: i64| track.left() + track.width() * (f as f32 / len.max(1) as f32);
    if marks.0.is_some() || marks.1.is_some() {
        let a = marks.0.unwrap_or(0);
        let b = marks.1.unwrap_or(len);
        p.rect_filled(Rect::from_x_y_ranges(x_of(a)..=x_of(b), track.y_range()), CornerRadius::ZERO, theme::ACCENT.linear_multiply(0.35));
    }
    let x = x_of(*frame);
    p.rect_filled(Rect::from_x_y_ranges(track.left()..=x, track.y_range()), CornerRadius::same(2), theme::BG_HOVER);
    p.rect_filled(Rect::from_center_size(Pos2::new(x, rect.center().y), Vec2::new(2.0, rect.height() - 4.0)), CornerRadius::ZERO, theme::PLAYHEAD);
    let resp = ui.interact(rect, ui.scope_id().with(id), Sense::click_and_drag());
    let held = resp.is_pointer_button_down_on();
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| held || resp.clicked()) {
        let t = ((pos.x - track.left()) / track.width()).clamp(0.0, 1.0);
        *frame = ((t * len as f32) as i64).min(len - 1).max(0);
    }
    held
}

/// Action safe (93 %) and title safe (90 %) guides.
fn paint_safe_areas(p: &egui::Painter, canvas: Rect) {
    for (k, a) in [(0.93, 0.55), (0.90, 0.35)] {
        let r = Rect::from_center_size(canvas.center(), canvas.size() * k);
        p.rect_stroke(r, CornerRadius::ZERO, egui::Stroke::new(1.0, egui::Color32::WHITE.gamma_multiply(a)), egui::StrokeKind::Inside);
    }
}

fn transport_placeholder(ui: &Ui, rect: Rect) {
    ui.painter().rect_filled(rect, CornerRadius::ZERO, theme::BG_PANEL);
}

/// Closest edge-to-line distance within `threshold`: (offset, line).
pub(crate) fn snap_axis(edges: [f32; 3], lines: [f32; 3], threshold: f32) -> Option<(f32, f32)> {
    let mut best: Option<(f32, f32)> = None;
    for edge in edges {
        for line in lines {
            let d = line - edge;
            if d.abs() <= threshold && best.is_none_or(|(b, _)| d.abs() < b.abs()) {
                best = Some((d, line));
            }
        }
    }
    best
}
