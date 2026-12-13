//! egui's floating scroll bar for a GPUI scroll container: invisible until
//! the pointer is over the area, a 2 px handle then, 10 px with a backdrop
//! when the pointer is over the bar. The handle can be dragged.

use gpui::{canvas, point, prelude::*, px, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, ScrollHandle};
use splice_ui::gp::paint::{self, Painter};
use splice_ui::gp::{theme, Pos2, Rect};
use std::cell::Cell;
use std::rc::Rc;

const BAR_W: f32 = 10.0;
const THIN_W: f32 = 2.0;
const MIN_HANDLE: f32 = 12.0;

pub struct ScrollBar {
    pub handle: ScrollHandle,
    /// While dragging: pointer offset from the top of the handle.
    grab: Rc<Cell<Option<f32>>>,
}

/// Handle position for a scroll offset `off` of at most `max`.
struct Geometry {
    area: Rect,
    zone: Rect,
    len: f32,
    max: f32,
}

impl Geometry {
    fn handle(&self, off: f32, width: f32) -> Rect {
        let top = self.area.top() + (self.area.height() - self.len) * (off / self.max).clamp(0.0, 1.0);
        Rect::from_min_max(Pos2::new(self.area.right() - width, top), Pos2::new(self.area.right(), top + self.len))
    }

    /// Scroll offset that puts the handle top at `top`.
    fn offset_for(&self, top: f32) -> f32 {
        let room = (self.area.height() - self.len).max(1.0);
        ((top - self.area.top()) / room).clamp(0.0, 1.0) * self.max
    }
}

impl ScrollBar {
    pub fn new() -> Self {
        Self { handle: ScrollHandle::new(), grab: Rc::new(Cell::new(None)) }
    }

    /// Paints the bar over the scroll container (place both in one
    /// relatively positioned parent).
    pub fn overlay(&self) -> impl IntoElement {
        let (handle, grab) = (self.handle.clone(), self.grab.clone());
        canvas(
            |_, _, _| (),
            move |b, (), window, cx| {
                let area = paint::rect(b);
                let max = f32::from(handle.max_offset().y);
                if max <= 0.0 {
                    return;
                }
                let len = (area.height() * area.height() / (area.height() + max)).max(MIN_HANDLE);
                let zone = Rect::from_min_max(Pos2::new(area.right() - BAR_W, area.top()), area.max);
                let g = Geometry { area, zone, len, max };
                let mouse = paint::pos(window.mouse_position());
                let dragging = grab.get().is_some();
                let (in_area, in_bar) = (dragging || area.contains(mouse), dragging || zone.contains(mouse));
                let off = -f32::from(handle.offset().y);
                if in_area {
                    let (bg, alpha, width) = if in_bar { (0.7, 1.0, BAR_W) } else { (0.4, 0.6, THIN_W) };
                    let mut p = Painter::new(window, cx);
                    p.rect_filled(Rect::from_min_max(Pos2::new(area.right() - width, area.top()), area.max), 4.0, theme::alpha(theme::BG_DEEP, bg));
                    p.rect_filled(g.handle(off, width), 4.0, theme::alpha(theme::TEXT, alpha));
                }
                listen(window, g, off, in_area, in_bar, handle.clone(), grab.clone());
            },
        )
        .absolute()
        .top_0()
        .left_0()
        .size_full()
    }
}

/// Hover changes redraw; a press on the bar grabs (or jumps to) the handle.
fn listen(window: &mut gpui::Window, g: Geometry, off: f32, in_area: bool, in_bar: bool, handle: ScrollHandle, grab: Rc<Cell<Option<f32>>>) {
    let g = Rc::new(g);
    let (g2, handle2, grab2, grab3) = (g.clone(), handle.clone(), grab.clone(), grab.clone());
    window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, _| {
        if !phase.bubble() {
            return;
        }
        let m = paint::pos(ev.position);
        if let (Some(dy), Some(MouseButton::Left)) = (grab.get(), ev.pressed_button) {
            handle.set_offset(point(px(0.0), px(-g.offset_for(m.y - dy))));
            window.refresh();
        } else if g.area.contains(m) != in_area || g.zone.contains(m) != in_bar {
            window.refresh();
        }
    });
    window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
        let m = paint::pos(ev.position);
        if !phase.bubble() || ev.button != MouseButton::Left || !g2.zone.contains(m) {
            return;
        }
        let h = g2.handle(off, BAR_W);
        let dy = if h.contains(m) { m.y - h.top() } else { g2.len * 0.5 };
        grab2.set(Some(dy));
        handle2.set_offset(point(px(0.0), px(-g2.offset_for(m.y - dy))));
        cx.stop_propagation();
        window.refresh();
    });
    window.on_mouse_event(move |_: &MouseUpEvent, _, window, _| {
        if grab3.take().is_some() {
            window.refresh();
        }
    });
}
