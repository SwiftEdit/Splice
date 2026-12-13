//! Ruler, tracks and scrollbar as one canvas: paints rows and clips and
//! handles select, move, trim, blade, scrub, context menus and drops from
//! the media pool / effects library (GPUI side of
//! `crate::editor::timeline::interact`; the edit logic is shared).

use super::super::{interactive_canvas, CanvasEvent, EditorView, Pointer};
use super::clips::{self, black, ClipCtx, ClipStyle};
use super::layout::{self, area_at, CLICK_DIST};
use super::{ruler, Area, Dropping, MenuKind};
use super::super::shared::DragMedia;
use crate::gx::editor::effects::DragEffect;
use crate::editor::timeline::interact as logic;
use crate::editor::timeline::layout::{rows, Drag, Geometry, Row};
use crate::editor::Tool;
use gpui::{div, prelude::*, CursorStyle, Entity, MouseButton, Window};
use splice_core::{ClipId, Timeline};
use splice_ui::gp::paint::{self, Painter};
use splice_ui::gp::{fonts, theme, Align2, Pos2, Rect, Vec2};

/// The area right of the headers, accepting media and effect drops.
pub fn area(view: &Entity<EditorView>) -> gpui::Div {
    let canvas = interactive_canvas(view, paint, input).size_full();
    let (v1, v2, v3, v4) = (view.clone(), view.clone(), view.clone(), view.clone());
    div()
        .child(canvas)
        .on_drag_move::<DragMedia>(move |ev, _, cx| {
            let d = Dropping::Media(ev.drag(cx).clone());
            let pos = paint::pos(ev.event.position);
            v1.update(cx, |this, cx| {
                this.tl.drop = Some((d, pos));
                cx.notify();
            });
        })
        .on_drag_move::<DragEffect>(move |ev, _, cx| {
            let d = Dropping::Effect;
            let pos = paint::pos(ev.event.position);
            v2.update(cx, |this, cx| {
                this.tl.drop = Some((d, pos));
                cx.notify();
            });
        })
        .on_drop(move |d: &DragMedia, window: &mut Window, cx| {
            let pos = paint::pos(window.mouse_position());
            v3.update(cx, |this, cx| {
                this.tl.drop = None;
                if let Some(g) = this.tl.geo.filter(|g| g.tracks.contains(pos)) {
                    let row_list = rows(&this.e.project.timeline, &this.e.prefs);
                    logic::drop_media(&mut this.e, &row_list, &g, pos, d.media, d.range);
                }
                cx.notify();
            });
        })
        .on_drop(move |d: &DragEffect, window: &mut Window, cx| {
            let pos = paint::pos(window.mouse_position());
            v4.update(cx, |this, cx| {
                this.tl.drop = None;
                if let Some(g) = this.tl.geo.filter(|g| g.tracks.contains(pos)) {
                    let row_list = rows(&this.e.project.timeline, &this.e.prefs);
                    logic::drop_effect(&mut this.e, &row_list, &g, pos, d.fx);
                }
                cx.notify();
            });
        })
}

fn paint(v: &mut EditorView, p: &mut Painter, rect: Rect, pointer: Pointer) {
    let header_w = v.e.prefs.header_width.clamp(150.0, 340.0);
    let g = layout::geometry(rect, header_w);
    v.tl.geo = Some(g);
    if !p.cx.has_active_drag() {
        v.tl.drop = None;
    }
    v.e.tl_view.auto_fit(&v.e.project.timeline, g.tracks.width());
    if v.e.prefs.follow_playhead {
        v.e.tl_view.follow_playhead(v.e.engine.playhead(), v.e.engine.is_playing(), g.tracks.width());
    }
    p.rect_filled(rect, 0.0, theme::BG_DEEP);
    let row_list = rows(&v.e.project.timeline, &v.e.prefs);
    let hover = pointer.hovered.then_some(pointer.pos).filter(|p| g.tracks.contains(*p));
    let hover_hit = hover.and_then(|pos| logic::hit_test(&v.e, &row_list, &g, pos));

    // Cursor (egui: only while over a clip).
    if let Some(h) = &hover_hit {
        if v.e.tool == Tool::Blade {
            p.window.set_window_cursor_style(CursorStyle::Crosshair);
        } else if h.edge.is_some() || matches!(v.e.tl_view.drag, Some(Drag::Trim { .. })) {
            p.window.set_window_cursor_style(CursorStyle::ResizeLeftRight);
        }
    }
    if pointer.over(g.ruler) {
        p.window.set_window_cursor_style(CursorStyle::PointingHand);
    }

    let dropping = v.tl.drop.clone().filter(|(_, pos)| g.tracks.contains(*pos));
    let fx_hover = match &dropping {
        Some((Dropping::Effect, pos)) => logic::hit_test(&v.e, &row_list, &g, *pos).map(|h| h.clip),
        _ => None,
    };
    {
        let EditorView { e, tl, .. } = &mut *v;
        let preview = logic::preview(e, &row_list);
        p.clip(g.tracks, |p| paint_rows(e, &mut tl.thumbs, p, &g, &row_list, &preview, fx_hover));
    }

    // Blade guide line.
    if v.e.tool == Tool::Blade {
        if let Some(pos) = hover {
            let x = logic::blade_x(&v.e, &g, pos);
            p.line_segment([Pos2::new(x, g.tracks.top()), Pos2::new(x, g.tracks.bottom())], 1.0, theme::ACCENT);
        }
    }
    // Where dropped media would land.
    if let Some((Dropping::Media(d), pos)) = &dropping {
        if let Some((gr, text)) = logic::drop_preview(&v.e, &row_list, &g, *pos, d.media, d.range) {
            p.clip(g.tracks, |p| {
                p.rect_filled(gr, 3.0, theme::alpha(theme::ACCENT, 0.35));
                p.rect_stroke(gr, 3.0, 1.5, theme::ACCENT);
                p.text(gr.left_top() + Vec2::new(6.0, 4.0), Align2::LEFT_TOP, text, &fonts::regular(11.0), gpui::white());
            });
        }
    }
    ruler::paint(v, p, &g);
    ruler::paint_playhead(v, p, &g);
    layout::paint_scrollbar(v, p, &g);
    p.line_segment([g.headers.right_top(), g.headers.right_bottom()], 1.0, theme::LINE);
}

/// Rows (culled to the visible ones) and their clips.
fn paint_rows(
    e: &crate::editor::Editor,
    thumbs: &mut std::collections::HashMap<usize, std::sync::Arc<gpui::RenderImage>>,
    p: &mut Painter,
    g: &Geometry,
    rows: &[Row],
    tl: &Timeline,
    fx_hover: Option<ClipId>,
) {
    let view = &e.tl_view;
    let left = g.tracks.left();
    for (i, row) in rows.iter().enumerate() {
        let r = row.rect(g, view.scroll_y);
        if !r.intersects(g.tracks) {
            continue;
        }
        let bg = if i % 2 == 0 { theme::hsla(theme::BG) } else { theme::alpha(theme::BG, 0.92) };
        p.rect_filled(r, 0.0, bg);
        p.line_segment([r.left_bottom(), r.right_bottom()], 1.0, theme::LINE);
        let locked = tl.is_track_locked(row.track);
        for c in tl.clips_on(row.track) {
            let x0 = view.x(c.start as f64, left);
            let x1 = view.x(c.end() as f64, left);
            if x1 < g.tracks.left() || x0 > g.tracks.right() {
                continue;
            }
            let cr = Rect::from_min_max(Pos2::new(x0, r.top()), Pos2::new(x1.max(x0 + 2.0), r.bottom()));
            let style = ClipStyle {
                selected: e.selection.contains(&c.id),
                ghost: view.drag.as_ref().is_some_and(|d| match d {
                    Drag::Move { ids, .. } | Drag::Trim { ids, .. } => ids.contains(&c.id),
                }),
                highlight: fx_hover == Some(c.id),
                thumbs: e.prefs.thumbnails,
                waves: e.prefs.waveforms,
            };
            let ctx = ClipCtx { kind: row.kind, media: e.project.media(c.media), assets: e.assets.get(c.media), ppf: view.ppf, rate: tl.rate };
            clips::paint(p, thumbs, g.tracks, c, cr, &ctx, style);
        }
        clips::paint_transitions(p, tl.clips_on(row.track), r, |f| view.x(f as f64, left));
        if locked {
            p.rect_filled(r, 0.0, black(60));
        }
    }
}

fn input(v: &mut EditorView, ev: CanvasEvent, rect: Rect, window: &mut Window, _cx: &mut gpui::Context<EditorView>) -> bool {
    let header_w = v.e.prefs.header_width.clamp(150.0, 340.0);
    let g = layout::geometry(rect, header_w);
    let row_list = rows(&v.e.project.timeline, &v.e.prefs);
    match ev {
        CanvasEvent::Down { pos, button, clicks, .. } => {
            let Some(area) = area_at(&g, pos) else { return false };
            v.tl.press = Some(layout::press(area, button, pos, clicks));
            if area == Area::Ruler && button == MouseButton::Left {
                ruler::scrub(v, &g, pos.x);
            }
            true
        }
        CanvasEvent::Move { pos, hovered, .. } => {
            let Some(press) = v.tl.press.as_mut() else { return hovered };
            let started = !press.dragging && (pos - press.origin).length() > CLICK_DIST;
            press.dragging |= started;
            let (area, button, origin) = (press.area, press.button, press.origin);
            match area {
                Area::Ruler if button == MouseButton::Left => ruler::scrub(v, &g, pos.x),
                Area::Scrollbar => {
                    layout::scrollbar_input(v, ev, &g);
                }
                Area::Tracks if button == MouseButton::Left => {
                    if started && v.e.tool == Tool::Select {
                        logic::start_drag(&mut v.e, &row_list, &g, origin);
                    }
                    if v.e.tl_view.drag.is_some() {
                        logic::update_drag(&mut v.e, &row_list, &g, pos);
                    }
                }
                _ => {}
            }
            if let Some(press) = v.tl.press.as_mut() {
                press.last = pos;
            }
            true
        }
        CanvasEvent::Up { pos, button, mods } => {
            let Some(press) = v.tl.press.take() else { return false };
            if press.area == Area::Ruler {
                // egui ends the scrub once no button is held.
                v.e.engine.end_scrub();
            }
            if press.area != Area::Tracks || press.button != button {
                return true;
            }
            if press.dragging {
                logic::finish_drag(&mut v.e, &row_list);
                return true;
            }
            let hit = Some(pos).filter(|p| g.tracks.contains(*p)).and_then(|p| logic::hit_test(&v.e, &row_list, &g, p));
            match button {
                MouseButton::Left => {
                    logic::click(&mut v.e, &g, hit.as_ref(), Some(pos), mods.shift);
                    if press.clicks >= 2 {
                        logic::double_click(&mut v.e, hit.as_ref());
                    }
                }
                MouseButton::Right => {
                    logic::secondary_click(&mut v.e, hit.as_ref());
                    v.tl.open_menu(window.mouse_position(), MenuKind::Tracks);
                }
                _ => {}
            }
            true
        }
        CanvasEvent::Scroll { pos, delta, mods } => layout::wheel(v, pos, delta, mods),
    }
}
