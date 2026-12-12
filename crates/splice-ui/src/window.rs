//! Window chrome for borderless windows: drag area, minimise / maximise /
//! close buttons and resize borders. Used by the editor, the start window
//! and the installer so every window looks the same on every OS.

use crate::{fonts, icons, theme};
use egui::viewport::ResizeDirection;
use egui::{Align2, CornerRadius, CursorIcon, Id, Pos2, Rect, Sense, Ui, Vec2, ViewportCommand};

pub const BUTTON_W: f32 = 46.0;

/// Width taken by the window buttons.
pub fn buttons_width(maximizable: bool) -> f32 {
    BUTTON_W * if maximizable { 3.0 } else { 2.0 }
}

/// Makes `rect` move the window; double-click maximises when allowed.
/// Call before adding widgets on top of it, so those still get clicks.
pub fn drag_area(ui: &mut Ui, rect: Rect, maximizable: bool) {
    let resp = ui.interact(rect, Id::unique("window-drag"), Sense::click_and_drag());
    if resp.drag_started_by(egui::PointerButton::Primary) {
        ui.ctx().send_viewport_cmd(ViewportCommand::StartDrag);
    }
    if maximizable && resp.double_clicked() {
        toggle_maximized(ui.ctx());
    }
}

/// Minimise / (maximise) / close, right-aligned in `bar`.
pub fn buttons(ui: &mut Ui, bar: Rect, maximizable: bool) {
    let ctx = ui.ctx().clone();
    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    let mut items = vec![(icons::MINUS, "Minimise", false)];
    if maximizable {
        items.push((if max { icons::COPY } else { icons::SQUARE }, if max { "Restore" } else { "Maximise" }, false));
    }
    items.push((icons::CLOSE, "Close", true));
    let mut x = bar.right() - BUTTON_W * items.len() as f32;
    for (glyph, what, danger) in items {
        let r = Rect::from_min_size(Pos2::new(x, bar.top()), Vec2::new(BUTTON_W, bar.height()));
        x += BUTTON_W;
        let resp = ui.interact(r, Id::unique(("window-btn", what)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(r, CornerRadius::ZERO, if danger { theme::MUTE } else { theme::BG_HOVER });
        }
        let size = if glyph == icons::CLOSE { 15.0 } else { 13.0 };
        let color = if resp.hovered() { theme::TEXT } else { theme::TEXT_DIM };
        ui.painter().text(r.center(), Align2::CENTER_CENTER, glyph, fonts::regular(size), color);
        if resp.clicked() {
            match what {
                "Minimise" => ctx.send_viewport_cmd(ViewportCommand::Minimized(true)),
                "Close" => ctx.send_viewport_cmd(ViewportCommand::Close),
                _ => toggle_maximized(&ctx),
            }
        }
    }
}

pub fn toggle_maximized(ctx: &egui::Context) {
    let max = ctx.input(|i| i.viewport().maximized.unwrap_or(false));
    ctx.send_viewport_cmd(ViewportCommand::Maximized(!max));
}

/// Resize handles along the window edges (borderless windows have none).
/// Call last in the frame so the handles sit above the content.
pub fn resize_borders(ui: &mut Ui) {
    let ctx = ui.ctx().clone();
    if ctx.input(|i| i.viewport().maximized.unwrap_or(false)) {
        return;
    }
    let r = ctx.content_rect();
    let (e, c) = (5.0, 12.0);
    let zones = [
        (Rect::from_min_max(r.min, r.min + Vec2::splat(c)), ResizeDirection::NorthWest, CursorIcon::ResizeNorthWest),
        (Rect::from_min_max(Pos2::new(r.right() - c, r.top()), Pos2::new(r.right(), r.top() + c)), ResizeDirection::NorthEast, CursorIcon::ResizeNorthEast),
        (Rect::from_min_max(Pos2::new(r.left(), r.bottom() - c), Pos2::new(r.left() + c, r.bottom())), ResizeDirection::SouthWest, CursorIcon::ResizeSouthWest),
        (Rect::from_min_max(r.max - Vec2::splat(c), r.max), ResizeDirection::SouthEast, CursorIcon::ResizeSouthEast),
        (Rect::from_min_max(r.min, Pos2::new(r.right(), r.top() + e)), ResizeDirection::North, CursorIcon::ResizeNorth),
        (Rect::from_min_max(Pos2::new(r.left(), r.bottom() - e), r.max), ResizeDirection::South, CursorIcon::ResizeSouth),
        (Rect::from_min_max(r.min, Pos2::new(r.left() + e, r.bottom())), ResizeDirection::West, CursorIcon::ResizeWest),
        (Rect::from_min_max(Pos2::new(r.right() - e, r.top()), r.max), ResizeDirection::East, CursorIcon::ResizeEast),
    ];
    for (i, (zone, dir, cursor)) in zones.into_iter().enumerate() {
        let resp = ui.interact(zone, Id::unique(("window-resize", i)), Sense::drag());
        if resp.hovered() || resp.dragged() {
            ctx.set_cursor_icon(cursor);
        }
        if resp.drag_started_by(egui::PointerButton::Primary) {
            ctx.send_viewport_cmd(ViewportCommand::BeginResize(dir));
        }
    }
}
