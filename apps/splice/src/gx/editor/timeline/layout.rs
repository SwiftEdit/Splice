//! Geometry, wheel scroll / zoom and the horizontal scrollbar (GPUI side of
//! `crate::editor::timeline::layout`; the maths is in `TimelineView`).

use super::super::{CanvasEvent, EditorView};
use super::{Area, Press};
use crate::editor::timeline::layout::{rows, Geometry, RULER_H, SCROLLBAR_H};
use gpui::{Modifiers, MouseButton};
use splice_ui::gp::paint::Painter;
use splice_ui::gp::{theme, Pos2, Rect, Vec2};

/// Timeline geometry from the area right of the headers (ruler, tracks,
/// scrollbar stacked) and the header width.
pub fn geometry(area: Rect, header_w: f32) -> Geometry {
    let left = area.left() - header_w;
    Geometry {
        corner: Rect::from_min_size(Pos2::new(left, area.top()), Vec2::new(header_w, RULER_H)),
        ruler: Rect::from_min_max(area.min, Pos2::new(area.right(), area.top() + RULER_H)),
        headers: Rect::from_min_max(Pos2::new(left, area.top() + RULER_H), Pos2::new(area.left(), area.bottom())),
        tracks: Rect::from_min_max(Pos2::new(area.left(), area.top() + RULER_H), Pos2::new(area.right(), area.bottom() - SCROLLBAR_H)),
        scrollbar: Rect::from_min_max(Pos2::new(area.left(), area.bottom() - SCROLLBAR_H), area.max),
    }
}

/// Wheel over ruler, tracks or headers: Ctrl/Cmd zooms around the pointer,
/// Shift or a sideways wheel scrolls in time, else the tracks scroll.
pub fn wheel(v: &mut EditorView, pos: Pos2, delta: Vec2, mods: Modifiers) -> bool {
    let Some(g) = v.tl.geo else { return false };
    let row_list = rows(&v.e.project.timeline, &v.e.prefs);
    // egui turns Ctrl + wheel into a zoom factor of exp(dy / 200).
    let (scroll, zoom) = if mods.control || mods.platform { (Vec2::ZERO, (delta.y / 200.0).exp()) } else { (delta, 1.0) };
    let (sx, sy, ppf) = (v.e.tl_view.scroll_x, v.e.tl_view.scroll_y, v.e.tl_view.ppf);
    v.e.tl_view.scroll_by(pos, scroll, zoom, false, mods.shift, &g, &row_list);
    (sx, sy, ppf) != (v.e.tl_view.scroll_x, v.e.tl_view.scroll_y, v.e.tl_view.ppf)
}

pub fn paint_scrollbar(v: &EditorView, p: &mut Painter, g: &Geometry) {
    p.rect_filled(g.scrollbar, 0.0, theme::BG);
    let (thumb, _) = v.e.tl_view.scroll_thumb(&v.e.project.timeline, g);
    let dragged = v.tl.press.as_ref().is_some_and(|pr| pr.area == Area::Scrollbar && pr.dragging);
    p.rect_filled(thumb, 3.0, if dragged { theme::TEXT_DIM } else { theme::BG_HOVER });
}

/// Scrollbar drag (egui `Sense::drag`: any button, after the click distance).
pub fn scrollbar_input(v: &mut EditorView, ev: CanvasEvent, g: &Geometry) -> bool {
    let CanvasEvent::Move { pos, .. } = ev else { return false };
    let Some(Press { area: Area::Scrollbar, dragging: true, last, .. }) = v.tl.press else { return false };
    let (_, total) = v.e.tl_view.scroll_thumb(&v.e.project.timeline, g);
    v.e.tl_view.scroll_x = (v.e.tl_view.scroll_x + (pos.x - last.x) * total / g.scrollbar.width()).max(0.0);
    true
}

/// Which part of the area a mouse press starts in.
pub fn area_at(g: &Geometry, pos: Pos2) -> Option<Area> {
    if g.ruler.contains(pos) {
        Some(Area::Ruler)
    } else if g.scrollbar.contains(pos) {
        Some(Area::Scrollbar)
    } else if g.tracks.contains(pos) {
        Some(Area::Tracks)
    } else {
        None
    }
}

/// egui's click distance: further than this, a press becomes a drag.
pub const CLICK_DIST: f32 = 6.0;

pub fn press(area: Area, button: MouseButton, pos: Pos2, clicks: usize) -> Press {
    Press { area, button, origin: pos, last: pos, clicks, dragging: false }
}
