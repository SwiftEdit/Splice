//! Vertical fader of the mixer strips (−60 … +12 dB), painted inside the
//! strip canvas (GPUI version of `crate::editor::mixer::fader`).

use super::super::CanvasEvent;
use gpui::{App, Entity, MouseButton};
use splice_ui::gp::paint::Painter;
use splice_ui::gp::{theme, Pos2, Rect, Vec2};

/// Pointer state of one fader (kept across frames in keyed element state).
#[derive(Default)]
pub struct FaderDrag {
    /// Where the button went down on the fader.
    pressed: Option<Pos2>,
    /// Moved far enough to count as a drag (egui `dragged()`).
    dragging: bool,
}

/// What a mouse event did to the fader.
pub enum Outcome {
    Nothing,
    Redraw,
    Set(f32),
}

fn groove(rect: Rect) -> Rect {
    Rect::from_center_size(rect.center(), Vec2::new(3.0, rect.height() - 8.0))
}

fn to_y(groove: Rect, db: f32) -> f32 {
    let n = ((db + 60.0) / 72.0).clamp(0.0, 1.0).powf(1.8);
    groove.bottom() - n * groove.height()
}

pub fn paint(p: &mut Painter, rect: Rect, db: f32, drag: &Entity<FaderDrag>) {
    let g = groove(rect);
    p.rect_filled(g, 1.0, theme::BG_DEEP);
    for mark in [0.0, -6.0, -12.0, -24.0] {
        let y = to_y(g, mark);
        p.line_segment([Pos2::new(g.left() - 4.0, y), Pos2::new(g.left() - 1.0, y)], 1.0, theme::TEXT_FAINT);
    }
    let knob = Rect::from_center_size(Pos2::new(rect.center().x, to_y(g, db)), Vec2::new(rect.width().min(22.0), 10.0));
    let dragging = drag.read(p.cx).dragging;
    p.rect_filled(knob, 2.0, if dragging { theme::ACCENT } else { theme::TEXT_DIM });
    p.line_segment([knob.left_center(), knob.right_center()], 1.0, theme::BG_DEEP);
}

fn value_at(rect: Rect, pos: Pos2) -> f32 {
    let g = groove(rect);
    let n = ((g.bottom() - pos.y) / g.height()).clamp(0.0, 1.0).powf(1.0 / 1.8);
    let v = (n * 72.0 - 60.0).clamp(-60.0, 12.0);
    if v.abs() < 0.6 { 0.0 } else { (v * 10.0).round() / 10.0 }
}

/// Drag sets the level at the pointer (after egui's 6 px drag threshold),
/// double-click resets to 0 dB.
pub fn input(drag: &Entity<FaderDrag>, rect: Rect, ev: CanvasEvent, cx: &mut App) -> Outcome {
    match ev {
        CanvasEvent::Down { pos, button: MouseButton::Left, clicks, .. } if rect.contains(pos) => {
            drag.update(cx, |d, _| *d = FaderDrag { pressed: Some(pos), dragging: false });
            if clicks == 2 { Outcome::Set(0.0) } else { Outcome::Nothing }
        }
        CanvasEvent::Move { pos, pressed: Some(MouseButton::Left), .. } => {
            let d = drag.read(cx);
            let Some(start) = d.pressed else { return Outcome::Nothing };
            if !d.dragging && start.distance(pos) < 6.0 {
                return Outcome::Nothing;
            }
            drag.update(cx, |d, _| d.dragging = true);
            Outcome::Set(value_at(rect, pos))
        }
        CanvasEvent::Up { .. } if drag.read(cx).pressed.is_some() => {
            drag.update(cx, |d, _| *d = FaderDrag::default());
            Outcome::Redraw
        }
        _ => Outcome::Nothing,
    }
}
