//! Track area: paints rows/clips and handles select, move, trim, blade,
//! context menus and drag & drop from the media pool / effects library.

use super::super::effects::{self, DragEffect, Effect};
use super::super::media_pool::DragMedia;
use super::super::{Editor, Tool};
use super::clips::{self, ClipStyle};
use super::layout::{Drag, Geometry, Row};
use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use splice_core::{ChannelLayout, ClipId, MediaId, Timeline, TrackId, TrackKind};
use splice_ui::{fonts, icons, theme};

const EDGE: f32 = 6.0;
const SNAP_PX: f32 = 9.0;

pub(crate) struct Hit {
    pub clip: ClipId,
    pub edge: Option<bool>, // Some(true) = start edge, Some(false) = end edge
}

pub(crate) fn row_at(rows: &[Row], g: &Geometry, scroll_y: f32, y: f32) -> Option<usize> {
    rows.iter().position(|r| {
        let top = g.tracks.top() + r.y - scroll_y;
        y >= top && y < top + r.h
    })
}

pub(crate) fn hit_test(e: &Editor, rows: &[Row], g: &Geometry, pos: Pos2) -> Option<Hit> {
    let row = rows[row_at(rows, g, e.tl_view.scroll_y, pos.y)?];
    let v = &e.tl_view;
    let tl = &e.project.timeline;
    let clip = tl.clips_on(row.track).find(|c| {
        let (x0, x1) = (v.x(c.start as f64, g.tracks.left()), v.x(c.end() as f64, g.tracks.left()));
        pos.x >= x0 - 2.0 && pos.x <= x1 + 2.0
    })?;
    let (x0, x1) = (v.x(clip.start as f64, g.tracks.left()), v.x(clip.end() as f64, g.tracks.left()));
    let edge = if x1 - x0 > EDGE * 3.0 {
        if (pos.x - x0).abs() <= EDGE {
            Some(true)
        } else if (pos.x - x1).abs() <= EDGE {
            Some(false)
        } else {
            None
        }
    } else {
        None
    };
    Some(Hit { clip: clip.id, edge })
}

/// Snaps `frame` to the closest cut, marker or the playhead within a few pixels.
pub(crate) fn snap(e: &Editor, frame: i64, exclude: &[ClipId]) -> i64 {
    if !e.prefs.snapping {
        return frame;
    }
    let mut pts = e.project.timeline.snap_points(exclude);
    pts.push(e.engine.playhead());
    pts.extend(e.project.timeline.markers.iter().map(|m| m.frame));
    let tol = (SNAP_PX / e.tl_view.ppf).ceil() as i64;
    pts.into_iter().filter(|p| (p - frame).abs() <= tol).min_by_key(|p| (p - frame).abs()).unwrap_or(frame)
}

/// Applies an in-progress drag to a timeline (used for preview and commit).
pub(crate) fn apply_drag(e: &Editor, tl: &mut Timeline, drag: &Drag, rows: &[Row]) {
    match drag {
        Drag::Move { ids, anchor_row, delta, row_delta, .. } => {
            let mut map = Vec::new();
            if *row_delta != 0 {
                let kind = rows[*anchor_row].kind;
                let same: Vec<TrackId> = rows.iter().filter(|r| r.kind == kind).map(|r| r.track).collect();
                for id in ids {
                    let Some(c) = tl.clip(*id) else { continue };
                    if let Some(i) = same.iter().position(|t| *t == c.track) {
                        let j = i as i32 + row_delta;
                        if j >= 0 && (j as usize) < same.len() && !tl.is_track_locked(same[j as usize]) {
                            map.push((c.track, same[j as usize]));
                        }
                    }
                }
            }
            tl.move_clips(ids, *delta, &map);
        }
        Drag::Trim { ids, start_edge, edge, delta, .. } => {
            for id in ids {
                let Some(c) = tl.clip(*id).cloned() else { continue };
                let max = e.project.media(c.media).and_then(|m| m.max_frames(tl.rate));
                if *start_edge && c.start == *edge {
                    tl.trim_start(*id, edge + delta);
                } else if !*start_edge && c.end() == *edge {
                    tl.trim_end(*id, edge + delta, max);
                }
            }
        }
    }
}

pub fn tracks(e: &mut Editor, ui: &mut Ui, g: &Geometry, rows: &[Row]) {
    let resp = ui.interact(g.tracks, ui.scope_id().with("tracks"), Sense::click_and_drag());
    let pointer = ui.input(|i| i.pointer.hover_pos());
    let hover_hit = pointer.filter(|p| g.tracks.contains(*p)).and_then(|p| hit_test(e, rows, g, p));

    // ---- start / update / finish drags ----
    if resp.drag_started() && e.tool == Tool::Select {
        if let Some(origin) = ui.input(|i| i.pointer.press_origin()) {
            start_drag(e, rows, g, origin);
        }
    }
    if let Some(pos) = pointer {
        if resp.dragged() {
            update_drag(e, rows, g, pos);
        }
    }
    if resp.drag_stopped() {
        finish_drag(e, rows);
    }

    // ---- clicks ----
    if resp.clicked() {
        let shift = ui.input(|i| i.modifiers.shift);
        click(e, g, hover_hit.as_ref(), pointer, shift);
    }
    if resp.double_clicked() {
        double_click(e, hover_hit.as_ref());
    }
    if resp.secondary_clicked() {
        secondary_click(e, hover_hit.as_ref());
    }
    resp.context_menu(|ui| context_menu(e, ui));

    // ---- cursor ----
    if let Some(h) = &hover_hit {
        if e.tool == Tool::Blade {
            ui.ctx().set_cursor_icon(egui::CursorIcon::Crosshair);
        } else if h.edge.is_some() || matches!(e.tl_view.drag, Some(Drag::Trim { .. })) {
            ui.ctx().set_cursor_icon(egui::CursorIcon::ResizeHorizontal);
        }
    }

    // ---- paint ----
    let preview = preview(e, rows);
    let fx_hover = resp.dnd_hover_payload::<DragEffect>().and(hover_hit.as_ref().map(|h| h.clip));
    paint_rows(e, ui, g, rows, &preview, fx_hover);

    // Blade guide line
    if e.tool == Tool::Blade {
        if let Some(pos) = pointer.filter(|p| g.tracks.contains(*p)) {
            let x = blade_x(e, g, pos);
            ui.painter().line_segment([Pos2::new(x, g.tracks.top()), Pos2::new(x, g.tracks.bottom())], Stroke::new(1.0, theme::ACCENT));
        }
    }
    drop_targets(e, ui, g, rows, &resp, pointer);
}

fn paint_rows(e: &Editor, ui: &Ui, g: &Geometry, rows: &[Row], tl: &Timeline, fx_hover: Option<ClipId>) {
    let p = ui.painter().with_clip_rect(g.tracks);
    for (i, row) in rows.iter().enumerate() {
        let r = row.rect(g, e.tl_view.scroll_y);
        if !r.intersects(g.tracks) {
            continue;
        }
        let bg = if i % 2 == 0 { theme::BG } else { theme::BG.linear_multiply(0.92) };
        p.rect_filled(r, CornerRadius::ZERO, bg);
        p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, theme::LINE));
        let locked = tl.is_track_locked(row.track);
        for c in tl.clips_on(row.track) {
            let x0 = e.tl_view.x(c.start as f64, g.tracks.left());
            let x1 = e.tl_view.x(c.end() as f64, g.tracks.left());
            if x1 < g.tracks.left() || x0 > g.tracks.right() {
                continue;
            }
            let cr = Rect::from_min_max(Pos2::new(x0, r.top()), Pos2::new(x1.max(x0 + 2.0), r.bottom()));
            let style = ClipStyle {
                selected: e.selection.contains(&c.id),
                ghost: e.tl_view.drag.as_ref().is_some_and(|d| match d {
                    Drag::Move { ids, .. } | Drag::Trim { ids, .. } => ids.contains(&c.id),
                }),
                highlight: fx_hover == Some(c.id),
                thumbs: e.prefs.thumbnails,
                waves: e.prefs.waveforms,
            };
            clips::paint(&p, c, cr, row.kind, e.project.media(c.media), e.assets.get(c.media), e.tl_view.ppf, tl.rate, style);
        }
        paint_transitions(e, &p, g, tl, row.track, r);
        if locked {
            p.rect_filled(r, CornerRadius::ZERO, Color32::from_black_alpha(60));
        }
    }
}

fn context_menu(e: &mut Editor, ui: &mut Ui) {
    let Some(id) = e.tl_view.context_clip else {
        ui.label(egui::RichText::new("Timeline").color(theme::TEXT_DIM));
        super::headers::add_track_menu(e, ui);
        return;
    };
    let Some(clip) = e.project.timeline.clip(id).cloned() else { return };
    ui.label(egui::RichText::new(&clip.name).color(theme::TEXT_DIM));
    ui.separator();
    if ui.button(format!("{}  Split at Playhead", icons::BLADE)).clicked() {
        e.split_at_playhead();
    }
    if ui.button(format!("{}  Delete", icons::TRASH)).clicked() {
        e.delete_selection(false);
    }
    if ui.button(format!("{}  Ripple Delete", icons::TRASH)).clicked() {
        e.delete_selection(true);
    }
    ui.separator();
    if ui.button(format!("{}  Cross Dissolve In (1 s)", icons::TRANSITION)).clicked() {
        cross_dissolve(e, id);
    }
    if clip.transition.is_some() && ui.button(format!("{}  Remove Transition", icons::CLOSE)).clicked() {
        super::super::inspector_video::set_transition(e, id, None);
    }
    if clip.fade_in > 0 || clip.fade_out > 0 {
        if ui.button(format!("{}  Remove Fades", icons::CLOSE)).clicked() {
            e.set_fades(&[id], Some(0), Some(0));
        }
    }
    let enabled = clip.enabled;
    if ui.button(format!("{}  {} Clip", icons::EYE, if enabled { "Disable" } else { "Enable" })).clicked() {
        toggle_enabled(e, id);
    }
    if clip.link.is_some() {
        if ui.button(format!("{}  Unlink Audio/Video", icons::LINK)).clicked() {
            unlink(e, id);
        }
    } else if e.selection.len() > 1 && ui.button(format!("{}  Link Selected", icons::LINK)).clicked() {
        link_selected(e);
    }
    if ui.button(format!("{}  Open in Source Viewer", icons::EYE)).clicked() {
        e.load_source(clip.media);
        e.source.frame = clip.source_in;
    }
}

/// Drop media (from pool or source viewer) and effects onto the timeline.
fn drop_targets(e: &mut Editor, ui: &mut Ui, g: &Geometry, rows: &[Row], resp: &egui::Response, pointer: Option<Pos2>) {
    let Some(pos) = pointer.filter(|p| g.tracks.contains(*p)) else { return };
    if let Some(payload) = resp.dnd_hover_payload::<DragMedia>() {
        let Some((gr, text)) = drop_preview(e, rows, g, pos, payload.media, payload.range) else { return };
        let p = ui.painter().with_clip_rect(g.tracks);
        p.rect_filled(gr, CornerRadius::same(3), theme::ACCENT.linear_multiply(0.35));
        p.rect_stroke(gr, CornerRadius::same(3), Stroke::new(1.5, theme::ACCENT), egui::StrokeKind::Inside);
        p.text(gr.left_top() + Vec2::new(6.0, 4.0), Align2::LEFT_TOP, text, fonts::regular(11.0), Color32::WHITE);
    }
    if let Some(payload) = resp.dnd_release_payload::<DragMedia>() {
        drop_media(e, rows, g, pos, payload.media, payload.range);
    }
    if let Some(DragEffect(fx)) = resp.dnd_release_payload::<DragEffect>().map(|p| *p) {
        drop_effect(e, rows, g, pos, fx);
    }
}

/// Transition marks across the cuts: a bar over the overlap with its name.
fn paint_transitions(e: &Editor, p: &egui::Painter, g: &Geometry, tl: &Timeline, track: splice_core::TrackId, r: Rect) {
    for c in tl.clips_on(track) {
        let (Some(tr), Some((w0, w1))) = (c.transition, c.transition_window()) else { continue };
        let x0 = e.tl_view.x(w0 as f64, g.tracks.left());
        let x1 = e.tl_view.x(w1 as f64, g.tracks.left()).max(x0 + 8.0);
        let band = Rect::from_min_max(Pos2::new(x0, r.top() + 3.0), Pos2::new(x1, r.top() + 17.0));
        p.rect_filled(band, CornerRadius::same(3), theme::ACCENT.linear_multiply(0.85));
        p.rect_stroke(band, CornerRadius::same(3), Stroke::new(1.0, egui::Color32::from_black_alpha(150)), egui::StrokeKind::Inside);
        let text = if band.width() > 70.0 { format!("{}  {}", icons::TRANSITION, tr.kind.name()) } else { icons::TRANSITION.to_string() };
        splice_ui::widgets::text_fit(p, band.center(), egui::Align2::CENTER_CENTER, text, splice_ui::fonts::regular(9.5), egui::Color32::BLACK, band.width() - 4.0);
    }
}

// ---- input logic shared with the GPUI timeline ----

/// Starts moving or trimming the clip under `origin` (select tool).
pub(crate) fn start_drag(e: &mut Editor, rows: &[Row], g: &Geometry, origin: Pos2) {
    let Some(hit) = hit_test(e, rows, g, origin) else { return };
    let locked = e.project.timeline.clip(hit.clip).is_some_and(|c| e.project.timeline.is_track_locked(c.track));
    if locked {
        return;
    }
    if !e.selection.contains(&hit.clip) {
        e.selection = vec![hit.clip];
    }
    let ids = if e.linked_selection { e.project.timeline.with_links(&e.selection) } else { e.selection.clone() };
    let anchor_row = row_at(rows, g, e.tl_view.scroll_y, origin.y).unwrap_or(0);
    e.tl_view.drag = Some(match hit.edge {
        Some(start_edge) => {
            let c = e.project.timeline.clip(hit.clip).unwrap();
            let edge = if start_edge { c.start } else { c.end() };
            let group = if e.linked_selection { e.project.timeline.with_links(&[hit.clip]) } else { vec![hit.clip] };
            Drag::Trim { ids: group, start_edge, edge, delta: 0, anchor_x: origin.x }
        }
        None => Drag::Move { ids, anchor_x: origin.x, anchor_row, delta: 0, row_delta: 0 },
    });
}

/// Follows the pointer during a move / trim drag (with snapping).
pub(crate) fn update_drag(e: &mut Editor, rows: &[Row], g: &Geometry, pos: Pos2) {
    let Some(drag) = e.tl_view.drag.clone() else { return };
    let ppf = e.tl_view.ppf;
    let updated = match drag {
        Drag::Move { ids, anchor_x, anchor_row, .. } => {
            let raw = ((pos.x - anchor_x) / ppf).round() as i64;
            let tl = &e.project.timeline;
            let (s0, e0) = ids.iter().filter_map(|id| tl.clip(*id)).fold((i64::MAX, i64::MIN), |(a, b), c| (a.min(c.start), b.max(c.end())));
            let a = snap(e, s0 + raw, &ids) - s0;
            let b = snap(e, e0 + raw, &ids) - e0;
            let delta = if a != raw { a } else { b };
            let row = row_at(rows, g, e.tl_view.scroll_y, pos.y).unwrap_or(anchor_row);
            let kind = rows[anchor_row].kind;
            let idx = |r: usize| rows.iter().filter(|x| x.kind == kind).position(|x| x.track == rows[r].track);
            let row_delta = match (idx(anchor_row), (rows[row].kind == kind).then(|| idx(row)).flatten()) {
                (Some(a), Some(b)) => b as i32 - a as i32,
                _ => 0,
            };
            Drag::Move { ids, anchor_x, anchor_row, delta, row_delta }
        }
        Drag::Trim { ids, start_edge, edge, anchor_x, .. } => {
            let raw = edge + ((pos.x - anchor_x) / ppf).round() as i64;
            let delta = snap(e, raw, &ids) - edge;
            Drag::Trim { ids, start_edge, edge, delta, anchor_x }
        }
    };
    e.tl_view.drag = Some(updated);
}

/// Commits the drag as one undo step.
pub(crate) fn finish_drag(e: &mut Editor, rows: &[Row]) {
    if let Some(drag) = e.tl_view.drag.take() {
        let mut tl = e.project.timeline.clone();
        apply_drag(e, &mut tl, &drag, rows);
        let label = if matches!(drag, Drag::Move { .. }) { "Move Clip" } else { "Trim" };
        e.edit(label, |t| *t = tl);
    }
}

/// The timeline as drawn: with the running drag applied (borrowed when idle).
pub(crate) fn preview<'a>(e: &'a Editor, rows: &[Row]) -> std::borrow::Cow<'a, Timeline> {
    match &e.tl_view.drag {
        Some(d) => {
            let mut tl = e.project.timeline.clone();
            apply_drag(e, &mut tl, d, rows);
            std::borrow::Cow::Owned(tl)
        }
        None => std::borrow::Cow::Borrowed(&e.project.timeline),
    }
}

/// Primary click: blade cut, (shift-)select or clear the selection.
pub(crate) fn click(e: &mut Editor, g: &Geometry, hit: Option<&Hit>, pointer: Option<Pos2>, shift: bool) {
    match (e.tool, hit) {
        (Tool::Blade, Some(hit)) => {
            let pos = pointer.unwrap();
            let f = snap(e, e.tl_view.frame_at(pos.x, g.tracks.left()).round() as i64, &[]);
            let id = hit.clip;
            e.edit("Blade", |tl| {
                tl.split_at(f, &[id]);
            });
        }
        (Tool::Select, Some(hit)) => {
            if shift {
                if let Some(i) = e.selection.iter().position(|c| *c == hit.clip) {
                    e.selection.remove(i);
                } else {
                    e.selection.push(hit.clip);
                }
            } else {
                e.selection = vec![hit.clip];
            }
        }
        _ => e.selection.clear(),
    }
}

/// Double click: opens the clip's source range in the source viewer.
pub(crate) fn double_click(e: &mut Editor, hit: Option<&Hit>) {
    if let Some(c) = hit.and_then(|h| e.project.timeline.clip(h.clip)).cloned() {
        e.load_source(c.media);
        e.source.frame = c.source_in;
        e.source.mark_in = Some(c.source_in);
        e.source.mark_out = Some(c.source_in + c.duration);
    }
}

/// Right click: remembers the clip for the context menu and selects it.
pub(crate) fn secondary_click(e: &mut Editor, hit: Option<&Hit>) {
    e.tl_view.context_clip = hit.map(|h| h.clip);
    if let Some(id) = e.tl_view.context_clip {
        if !e.selection.contains(&id) {
            e.selection = vec![id];
        }
    }
}

/// X of the blade guide line for the pointer at `pos` (snapped).
pub(crate) fn blade_x(e: &Editor, g: &Geometry, pos: Pos2) -> f32 {
    let f = snap(e, e.tl_view.frame_at(pos.x, g.tracks.left()).round() as i64, &[]);
    e.tl_view.x(f as f64, g.tracks.left())
}

fn drop_frame(e: &Editor, g: &Geometry, pos: Pos2) -> i64 {
    snap(e, e.tl_view.frame_at(pos.x, g.tracks.left()).round().max(0.0) as i64, &[])
}

/// Where dragged media would land: ghost rect and its label.
pub(crate) fn drop_preview(e: &Editor, rows: &[Row], g: &Geometry, pos: Pos2, media: MediaId, range: Option<(i64, i64)>) -> Option<(Rect, String)> {
    let row_idx = row_at(rows, g, e.tl_view.scroll_y, pos.y);
    let frame = drop_frame(e, g, pos);
    let info = e.project.media(media)?;
    let len = range.map(|r| r.1).unwrap_or_else(|| info.default_frames(e.project.timeline.rate));
    let x0 = e.tl_view.x(frame as f64, g.tracks.left());
    let x1 = e.tl_view.x((frame + len) as f64, g.tracks.left());
    let (label, row_rect) = match row_idx {
        Some(i) => {
            let r = rows[i].rect(g, e.tl_view.scroll_y);
            (e.project.timeline.track_label(rows[i].track), r)
        }
        None => {
            let y = rows.last().map(|r| r.rect(g, e.tl_view.scroll_y).bottom() + 4.0).unwrap_or(g.tracks.top());
            let kind = if info.has_video() { "video" } else { "audio" };
            (format!("New {kind} track · {}", info.audio_layout().badge()), Rect::from_min_size(Pos2::new(g.tracks.left(), y), Vec2::new(g.tracks.width(), 40.0)))
        }
    };
    let gr = Rect::from_min_max(Pos2::new(x0, row_rect.top() + 2.0), Pos2::new(x1, row_rect.bottom() - 2.0));
    Some((gr, format!("{}  →  {label}", info.name)))
}

/// Drops media at `pos` (below the last track: onto a new track).
pub(crate) fn drop_media(e: &mut Editor, rows: &[Row], g: &Geometry, pos: Pos2, media: MediaId, range: Option<(i64, i64)>) {
    let row_idx = row_at(rows, g, e.tl_view.scroll_y, pos.y);
    let frame = drop_frame(e, g, pos);
    let target = match row_idx {
        Some(i) => Some(rows[i].track),
        None => {
            let info = e.project.media(media).cloned();
            info.map(|m| {
                if m.has_video() {
                    e.add_track(TrackKind::Video, ChannelLayout::Stereo)
                } else {
                    e.add_track(TrackKind::Audio, m.audio_layout())
                }
            })
        }
    };
    e.insert_media(media, target, frame, range);
}

/// Drops an effect from the library: generators at `pos`, the rest onto the clip there.
pub(crate) fn drop_effect(e: &mut Editor, rows: &[Row], g: &Geometry, pos: Pos2, fx: Effect) {
    let row_idx = row_at(rows, g, e.tl_view.scroll_y, pos.y);
    let frame = drop_frame(e, g, pos);
    match fx {
        Effect::Generate(_) => effects::apply(e, fx, &[], Some((row_idx.map(|i| rows[i].track), frame))),
        _ => {
            if let Some(hit) = hit_test(e, rows, g, pos) {
                effects::apply(e, fx, &[hit.clip], Some((None, frame)));
                e.selection = vec![hit.clip];
            }
        }
    }
}

pub(crate) fn cross_dissolve(e: &mut Editor, id: ClipId) {
    effects::apply(e, Effect::Transition(splice_core::TransitionKind::CrossDissolve), &[id], None);
}

pub(crate) fn toggle_enabled(e: &mut Editor, id: ClipId) {
    let Some(enabled) = e.project.timeline.clip(id).map(|c| c.enabled) else { return };
    let ids = e.project.timeline.with_links(&[id]);
    e.edit("Enable", |tl| tl.clips_mut(&ids).for_each(|c| c.enabled = !enabled));
}

pub(crate) fn unlink(e: &mut Editor, id: ClipId) {
    let ids = e.project.timeline.with_links(&[id]);
    e.edit("Unlink", |tl| tl.clips_mut(&ids).for_each(|c| c.link = None));
}

pub(crate) fn link_selected(e: &mut Editor) {
    let ids = e.selection.clone();
    let l = splice_core::ids::next_id();
    e.edit("Link", |tl| tl.clips_mut(&ids).for_each(|c| c.link = Some(l)));
}
