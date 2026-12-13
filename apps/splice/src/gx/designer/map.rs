//! Top view of the room with every speaker (GPUI version of
//! `crate::layouts::map`): ear-level ring, height ring (rounded squares)
//! and subwoofers. Clicking a speaker queues [`Action::Toggle`].

use super::{Action, Queue};
use crate::layouts::map::position;
use gpui::{canvas, prelude::*, px, Hitbox, HitboxBehavior, MouseButton, MouseDownEvent, MouseMoveEvent, MouseUpEvent, WeakEntity};
use splice_core::{ChannelLayout, Speaker, SPEAKERS};
use splice_ui::gp::paint::{self, Painter};
use splice_ui::gp::{fonts, theme, Align2, Pos2, Rect, Vec2};
use std::cell::RefCell;
use std::rc::Rc;

/// Speaker shapes of the last paint and the mouse state over them.
#[derive(Default)]
pub struct MapState {
    shapes: Vec<(Rect, Speaker)>,
    /// Speaker under the mouse (its tooltip is shown by the dialog).
    pub hover: Option<Speaker>,
    pressed: Option<Speaker>,
}

impl MapState {
    fn hit(&self, p: Pos2) -> Option<Speaker> {
        self.shapes.iter().rev().find(|(r, _)| r.expand(2.0).contains(p)).map(|(_, s)| *s)
    }
}

/// The 420 × 420 interactive diagram.
pub fn interactive<T: 'static>(layout: ChannelLayout, state: Rc<RefCell<MapState>>, q: Queue, view: WeakEntity<T>) -> impl IntoElement {
    canvas(
        |b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal),
        move |b, hitbox: Hitbox, window, cx| {
            let rect = paint::rect(b);
            let mouse = paint::pos(window.mouse_position());
            let hover = hitbox.is_hovered(window).then_some(mouse);
            let shapes = paint_map(&mut Painter::new(window, cx), rect, layout, hover);
            {
                let mut s = state.borrow_mut();
                s.shapes = shapes;
                s.hover = hover.and_then(|p| s.hit(p));
            }
            let (s1, s2, s3) = (state.clone(), state.clone(), state);
            let (h1, h2) = (hitbox.clone(), hitbox);
            let (v1, v2) = (view.clone(), view);
            window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                if !phase.bubble() {
                    return;
                }
                let over = h1.is_hovered(window).then(|| s1.borrow().hit(paint::pos(ev.position))).flatten();
                if over != s1.borrow().hover {
                    s1.borrow_mut().hover = over;
                    let _ = v1.update(cx, |_, cx| cx.notify());
                }
            });
            window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, _| {
                if phase.bubble() && ev.button == MouseButton::Left && h2.is_hovered(window) {
                    let hit = s2.borrow().hit(paint::pos(ev.position));
                    s2.borrow_mut().pressed = hit;
                }
            });
            window.on_mouse_event(move |ev: &MouseUpEvent, phase, _, cx| {
                if !phase.bubble() || ev.button != MouseButton::Left {
                    return;
                }
                let pressed = s3.borrow_mut().pressed.take();
                if let Some(s) = pressed.filter(|p| s3.borrow().hit(paint::pos(ev.position)) == Some(*p)) {
                    q.borrow_mut().push(Action::Toggle(s));
                    let _ = v2.update(cx, |_, cx| cx.notify());
                }
            });
        },
    )
    .w(px(420.0))
    .h(px(420.0))
    .flex_none()
}

/// Paints the room; returns every speaker's shape.
fn paint_map(p: &mut Painter, rect: Rect, layout: ChannelLayout, hover: Option<Pos2>) -> Vec<(Rect, Speaker)> {
    p.rect_filled(rect, 8.0, theme::BG_DEEP);
    let c = rect.center() + Vec2::new(0.0, 4.0);
    let r = (rect.height() * 0.5 - 30.0).min(rect.width() * 0.5 - 34.0);
    p.circle_stroke(c, r, 1.0, theme::LINE_SOFT);
    p.circle_stroke(c, r * 0.62, 1.0, theme::alpha(theme::ACCENT_HOT, 0.25));
    let screen = Rect::from_center_size(c - Vec2::new(0.0, r + 18.0), Vec2::new(r * 0.9, 4.0));
    p.rect_filled(screen, 2.0, theme::TEXT_FAINT);
    p.circle_stroke(c, 16.0, 1.0, theme::TEXT_FAINT);
    let mut shapes = Vec::with_capacity(SPEAKERS.len());
    let mut sub_x = rect.left() + 10.0;
    for s in SPEAKERS.iter().copied() {
        let on = layout.has(s);
        let shape = match position(layout, s) {
            Some([x, y, _]) => Rect::from_center_size(c + Vec2::new(x * r, -y * r), Vec2::splat(if s.top { 22.0 } else { 24.0 })),
            None => {
                let b = Rect::from_min_size(Pos2::new(sub_x, rect.bottom() - 26.0), Vec2::new(46.0, 18.0));
                sub_x += 52.0;
                b
            }
        };
        let hovered = hover.is_some_and(|h| shape.expand(2.0).contains(h));
        let round = if s.top || s.is_lfe() { 5.0 } else { 12.0 };
        let base = if s.top { theme::ACCENT_HOT } else { theme::ACCENT };
        let fill = if on { base } else if hovered { theme::BG_HOVER } else { theme::BG_WIDGET };
        p.rect_filled(shape, round, fill);
        if !on {
            p.rect_stroke(shape, round, 1.0, theme::alpha(base, 0.45));
        }
        let label = if s.is_lfe() { if s.ff == "LFE" { "SUB" } else { "SUB 2" } } else { s.label };
        let font = fonts::semibold(if label.len() > 2 { 7.5 } else { 9.0 });
        p.text(shape.center(), Align2::CENTER_CENTER, label, &font, if on { gpui::black() } else { theme::TEXT_DIM.into() });
        shapes.push((shape, s));
    }
    let info = format!("{}  ·  {} ch", layout.badge(), layout.channels());
    p.text(rect.right_bottom() - Vec2::new(10.0, 10.0), Align2::RIGHT_BOTTOM, info, &fonts::mono(10.5), theme::ACCENT);
    shapes
}
