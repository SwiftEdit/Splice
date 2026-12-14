//! Window chrome for borderless windows in GPUI: drag area, minimise /
//! maximise / close buttons and resize borders, matching `crate::window`.
//!
//! On Windows the drag area and buttons are window control areas, so the OS
//! handles them (snap layouts, native resize edges). Elsewhere they move and
//! resize the window themselves.

use super::fonts;
use super::theme;
use super::widgets::FontExt;
use crate::icons;
use gpui::{
    canvas, div, point, prelude::*, px, Bounds, CursorStyle, Div, HitboxBehavior, MouseButton, Pixels, Point, ResizeEdge, Size, Stateful,
    TitlebarOptions, Window, WindowControlArea,
};

pub const BUTTON_W: f32 = 46.0;

/// Width taken by the window buttons.
pub fn buttons_width(maximizable: bool) -> f32 {
    BUTTON_W * if maximizable { 3.0 } else { 2.0 }
}

/// Hidden native title bar: the app draws its own.
pub fn titlebar() -> Option<TitlebarOptions> {
    Some(TitlebarOptions { title: Some("Splice".into()), appears_transparent: true, traffic_light_position: Some(point(px(-100.0), px(-100.0))) })
}

/// Makes `el` move the window; double-click maximises when allowed.
/// Controls drawn over it must `occlude()` (see `blocks_drag`), or presses
/// on them move the window instead.
pub fn drag_area(el: Stateful<Div>, maximizable: bool) -> Stateful<Div> {
    el.window_control_area(WindowControlArea::Drag)
        .on_mouse_down(MouseButton::Left, move |ev, window, _| {
            if cfg!(not(target_os = "windows")) {
                if ev.click_count >= 2 && maximizable {
                    window.zoom_window();
                } else {
                    window.start_window_move();
                }
            }
        })
}

/// Minimise / (maximise) / close, as a row of 46 px buttons `height` tall.
pub fn buttons(window: &Window, height: f32, maximizable: bool) -> Div {
    let max = window.is_maximized();
    let mut row = div().flex().flex_none().h(px(height));
    row = row.child(button("win-min", icons::MINUS, 13.0, false, WindowControlArea::Min, height));
    if maximizable {
        let glyph = if max { icons::COPY } else { icons::SQUARE };
        row = row.child(button("win-max", glyph, 13.0, false, WindowControlArea::Max, height));
    }
    row.child(button("win-close", icons::CLOSE, 15.0, true, WindowControlArea::Close, height))
}

fn button(id: &'static str, glyph: &'static str, size: f32, danger: bool, area: WindowControlArea, height: f32) -> Stateful<Div> {
    let hover_bg = if danger { theme::MUTE } else { theme::BG_HOVER };
    div()
        .id(id)
        .w(px(BUTTON_W))
        .h(px(height))
        .flex()
        .items_center()
        .justify_center()
        .font_id(&fonts::regular(size))
        .text_color(theme::TEXT_DIM)
        .hover(move |s| s.bg(hover_bg).text_color(theme::TEXT))
        .child(glyph)
        // Blocks the drag area under the title bar: GPUI reports the first
        // control area under the mouse, and the drag area comes first.
        .occlude()
        .window_control_area(area)
        .when(cfg!(not(target_os = "windows")), |el| {
            el.on_click(move |_, window, cx| {
                cx.stop_propagation();
                match area {
                    WindowControlArea::Min => window.minimize_window(),
                    WindowControlArea::Max => window.zoom_window(),
                    WindowControlArea::Close => window.remove_window(),
                    WindowControlArea::Drag => {}
                }
            })
        })
}

/// Resize handles along the window edges for client-side decorations
/// (Linux, macOS). Windows does this natively. Add as the last child of the
/// window's root element.
pub fn resize_borders() -> impl IntoElement {
    canvas(
        |_, window, _| {
            let size = window.window_bounds().get_bounds().size;
            window.insert_hitbox(Bounds::new(point(px(0.0), px(0.0)), size), HitboxBehavior::Normal)
        },
        |_, hitbox, window, _| {
            if cfg!(target_os = "windows") || window.is_maximized() {
                return;
            }
            let size = window.window_bounds().get_bounds().size;
            if let Some(edge) = resize_edge(window.mouse_position(), size) {
                window.set_cursor_style(cursor(edge), &hitbox);
            }
            window.on_mouse_event(move |ev: &gpui::MouseDownEvent, phase, window, cx| {
                if !phase.bubble() || ev.button != MouseButton::Left || window.is_maximized() {
                    return;
                }
                let size = window.window_bounds().get_bounds().size;
                if let Some(edge) = resize_edge(ev.position, size) {
                    window.start_window_resize(edge);
                    cx.stop_propagation();
                }
            });
        },
    )
    .absolute()
    .size_full()
}

fn cursor(edge: ResizeEdge) -> CursorStyle {
    match edge {
        ResizeEdge::Top | ResizeEdge::Bottom => CursorStyle::ResizeUpDown,
        ResizeEdge::Left | ResizeEdge::Right => CursorStyle::ResizeLeftRight,
        ResizeEdge::TopLeft | ResizeEdge::BottomRight => CursorStyle::ResizeUpLeftDownRight,
        ResizeEdge::TopRight | ResizeEdge::BottomLeft => CursorStyle::ResizeUpRightDownLeft,
    }
}

/// Same zones as the egui version: 5 px edges, 12 px corners.
fn resize_edge(pos: Point<Pixels>, size: Size<Pixels>) -> Option<ResizeEdge> {
    let (e, c) = (px(5.0), px(12.0));
    let (x, y, w, h) = (pos.x, pos.y, size.width, size.height);
    let edge = if x < c && y < c {
        ResizeEdge::TopLeft
    } else if x > w - c && y < c {
        ResizeEdge::TopRight
    } else if x < c && y > h - c {
        ResizeEdge::BottomLeft
    } else if x > w - c && y > h - c {
        ResizeEdge::BottomRight
    } else if y < e {
        ResizeEdge::Top
    } else if y > h - e {
        ResizeEdge::Bottom
    } else if x < e {
        ResizeEdge::Left
    } else if x > w - e {
        ResizeEdge::Right
    } else {
        return None;
    };
    Some(edge)
}
