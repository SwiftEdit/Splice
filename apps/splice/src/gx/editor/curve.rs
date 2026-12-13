//! Curve picker for fades, keyframes and transitions: preset tiles plus an
//! editor with two handles (GPUI version of `crate::editor::curve`).
//! Dragging a handle turns the curve into a custom one.

use super::{interactive_canvas, CanvasEvent, EditorView};
use gpui::{div, prelude::*, px, Context, CursorStyle, Div, ElementId, Hsla, MouseButton, Window};
use splice_core::{Bezier, Ease};
use splice_ui::gp::paint::{paint_canvas, Painter};
use splice_ui::gp::widgets::tooltip;
use splice_ui::gp::{fonts, theme, Align2, Pos2, Rect, Vec2};
use std::rc::Rc;

/// Applies a picked curve to the editor state.
pub type Apply = Rc<dyn Fn(&mut EditorView, Ease)>;

/// Curve area inside `r`, leaving room for overshoot above and below.
fn map(r: Rect, x: f32, y: f32) -> Pos2 {
    let inner = r.shrink2(Vec2::new(r.width() * 0.08, r.height() * 0.2));
    Pos2::new(inner.left() + x * inner.width(), inner.bottom() - y * inner.height())
}

fn unmap(r: Rect, p: Pos2) -> (f32, f32) {
    let inner = r.shrink2(Vec2::new(r.width() * 0.08, r.height() * 0.2));
    ((p.x - inner.left()) / inner.width(), (inner.bottom() - p.y) / inner.height())
}

pub fn paint_curve(p: &mut Painter, r: Rect, ease: Ease, color: impl Into<Hsla>, width: f32) {
    let pts: Vec<Pos2> = (0..=40).map(|i| i as f32 / 40.0).map(|t| map(r, t, ease.apply(t))).collect();
    p.polyline(&pts, width, color);
}

/// Preset tiles; a click applies the preset.
pub fn presets(cx: &mut Context<EditorView>, id: &'static str, current: Ease, apply: Apply) -> Div {
    let mut row = div().flex().flex_wrap().gap(px(4.0));
    for (i, e) in Ease::PRESETS.into_iter().enumerate() {
        let on = std::mem::discriminant(&e) == std::mem::discriminant(&current);
        let art = paint_canvas(move |p, r| {
            if on {
                p.rect_stroke(r, 4.0, 1.0, theme::ACCENT);
            }
            let curve = Rect::from_min_size(r.min, Vec2::new(r.width(), r.height() - 11.0));
            paint_curve(p, curve, e, if on { theme::ACCENT } else { theme::TEXT_DIM }, 1.4);
            p.text(Pos2::new(r.center().x, r.bottom() - 6.0), Align2::CENTER_CENTER, e.name(), &fonts::regular(8.5), theme::TEXT_DIM);
        })
        .size_full();
        let tile = div().id(ElementId::named_usize(id, i)).w(px(46.0)).h(px(40.0)).flex_none().rounded(px(4.0));
        let tile = if on { tile.bg(theme::BG_WIDGET) } else { tile.bg(theme::BG_DEEP).hover(|s| s.bg(theme::BG_HOVER)) };
        let apply = apply.clone();
        row = row.child(tile.child(art).tooltip(tooltip(e.name())).on_click(cx.listener(move |this, _, _, cx| {
            apply(this, e);
            cx.notify();
        })));
    }
    row
}

/// Handle being dragged and handle under the mouse.
#[derive(Default)]
struct Handles {
    drag: Option<usize>,
    hot: Option<usize>,
}

/// Large editable curve; dragging a handle applies a custom curve.
pub fn editor(window: &mut Window, cx: &mut Context<EditorView>, id: &'static str, ease: Ease, apply: Apply) -> impl IntoElement {
    let state = window.use_keyed_state(ElementId::Name(format!("curve-{id}").into()), cx, |_, _| Handles::default());
    let bz = ease.bezier();
    let handles = move |r: Rect| [map(r, bz.x1, bz.y1), map(r, bz.x2, bz.y2)];
    let hit = |hp: Pos2| Rect::from_center_size(hp, Vec2::splat(16.0));
    let paint_state = state.clone();
    let canvas = interactive_canvas(
        &cx.entity(),
        move |_, p, r, _| {
            p.rect_filled(r, 4.0, theme::BG_DEEP);
            let (a, b) = (map(r, 0.0, 0.0), map(r, 1.0, 1.0));
            p.line_segment([a, Pos2::new(b.x, a.y)], 1.0, theme::LINE);
            p.line_segment([Pos2::new(a.x, b.y), b], 1.0, theme::LINE);
            p.line_segment([a, b], 1.0, theme::alpha(theme::LINE, 0.6));
            let [h1, h2] = handles(r);
            let editable = matches!(ease, Ease::Custom(_) | Ease::Linear | Ease::In | Ease::Out | Ease::InOut | Ease::Sharp | Ease::Back);
            if editable {
                p.line_segment([a, h1], 1.0, theme::TEXT_FAINT);
                p.line_segment([b, h2], 1.0, theme::TEXT_FAINT);
            }
            paint_curve(p, r, ease, theme::ACCENT, 2.0);
            if !editable {
                p.text(r.center_bottom() - Vec2::new(0.0, 8.0), Align2::CENTER_CENTER, "Drag a handle to make it editable", &fonts::regular(9.5), theme::TEXT_FAINT);
            }
            let s = paint_state.read(p.cx);
            let (drag, hot) = (s.drag, s.hot);
            for (k, hp) in [h1, h2].into_iter().enumerate() {
                let col = if drag == Some(k) || hot == Some(k) { theme::ACCENT_HOT } else { theme::TEXT };
                p.circle_filled(hp, 5.0, col);
            }
            if hot.is_some() {
                p.window.set_window_cursor_style(CursorStyle::OpenHand);
            }
        },
        move |v, ev, r, _, cx| match ev {
            CanvasEvent::Down { pos, button: MouseButton::Left, .. } => {
                let k = handles(r).iter().position(|hp| hit(*hp).contains(pos));
                state.update(cx, |s, _| s.drag = k);
                k.is_some()
            }
            CanvasEvent::Move { pos, pressed, hovered, .. } => {
                if let (Some(k), Some(MouseButton::Left)) = (state.read(cx).drag, pressed) {
                    let (x, y) = unmap(r, pos);
                    let (x, y) = (x.clamp(0.0, 1.0), y.clamp(-0.6, 1.6));
                    let mut nb = bz;
                    if k == 0 {
                        (nb.x1, nb.y1) = (x, y);
                    } else {
                        (nb.x2, nb.y2) = (x, y);
                    }
                    apply(v, Ease::Custom(Bezier::new(nb.x1, nb.y1, nb.x2, nb.y2)));
                    return true;
                }
                let hot = if hovered { handles(r).iter().position(|hp| hit(*hp).contains(pos)) } else { None };
                let changed = state.read(cx).hot != hot;
                if changed {
                    state.update(cx, |s, _| s.hot = hot);
                }
                changed
            }
            CanvasEvent::Up { .. } => {
                let was = state.read(cx).drag.is_some();
                state.update(cx, |s, _| s.drag = None);
                was
            }
            _ => false,
        },
    );
    div().w_full().max_w(px(260.0)).aspect_ratio(1.0 / 0.62).child(canvas.size_full())
}

/// Presets and the editor together.
pub fn picker(window: &mut Window, cx: &mut Context<EditorView>, id: &'static str, ease: Ease, apply: Apply) -> Div {
    let tiles = presets(cx, id, ease, apply.clone());
    div().flex().flex_col().child(tiles.mb(px(9.0))).child(editor(window, cx, id, ease, apply))
}
