//! 2-D surround panner: drag the puck around the room, speakers light up
//! with the gain they receive (GPUI version of `crate::editor::surround_pad`).

use super::{interactive_canvas, CanvasEvent, EditorView};
use gpui::{div, prelude::*, px, Context, ElementId, MouseButton, Window};
use splice_core::{ChannelLayout, ClipId, PanMatrix, SurroundPan};
use splice_ui::gp::paint::Painter;
use splice_ui::gp::{fonts, theme, Align2, Pos2, Rect, Vec2};
use std::rc::Rc;

/// Room centre and radius inside the pad.
fn room(rect: Rect) -> (Pos2, f32) {
    (rect.center(), (rect.height() * 0.5 - 22.0).min(rect.width() * 0.5 - 30.0))
}

fn paint(p: &mut Painter, rect: Rect, pan: SurroundPan, src: ChannelLayout, dst: ChannelLayout) {
    p.rect_filled(rect, 6.0, theme::BG_DEEP);
    let (c, r) = room(rect);
    let faint = theme::alpha(theme::LINE_SOFT, 0.5);
    p.circle_stroke(c, r, 1.0, theme::LINE_SOFT);
    p.circle_stroke(c, r * 0.5, 1.0, faint);
    p.line_segment([c - Vec2::new(r, 0.0), c + Vec2::new(r, 0.0)], 1.0, faint);
    p.line_segment([c - Vec2::new(0.0, r), c + Vec2::new(0.0, r)], 1.0, faint);
    p.text(c + Vec2::new(0.0, r + 12.0), Align2::CENTER_CENTER, "LISTENER", &fonts::regular(8.5), theme::TEXT_FAINT);
    p.text(c - Vec2::new(0.0, r + 12.0), Align2::CENTER_CENTER, "SCREEN", &fonts::regular(8.5), theme::TEXT_FAINT);
    // Speakers lit by the actual pan matrix (sum of gains from all source channels).
    let m = PanMatrix::build(src, dst, &pan);
    let mut subs = 0.0;
    for (i, ((pos, label), spk)) in dst.speaker_positions().iter().zip(dst.labels()).zip(dst.speakers()).enumerate() {
        let g: f32 = (0..m.src).map(|s| m.get(i, s)).sum::<f32>().min(1.0);
        let Some((x, y)) = pos else {
            let lr = Rect::from_min_size(rect.right_bottom() - Vec2::new(50.0 + subs, 22.0), Vec2::new(44.0, 16.0));
            subs += 50.0;
            p.rect_filled(lr, 3.0, theme::alpha(theme::ACCENT, 0.15 + g * 0.85));
            p.text(lr.center(), Align2::CENTER_CENTER, label.to_string(), &fonts::semibold(9.0), gpui::black());
            continue;
        };
        let sp = c + Vec2::new(x * r, -y * r);
        let fill = theme::alpha(theme::ACCENT, 0.1 + g * 0.9);
        if spk.top {
            // Height speakers: rounded squares on the inner ring.
            let sq = Rect::from_center_size(sp, Vec2::splat(20.0));
            p.rect_filled(sq, 4.0, theme::BG_WIDGET);
            p.rect(sq, 4.0, fill, 1.0, theme::ACCENT_HOT);
        } else {
            p.circle_filled(sp, 11.0, theme::BG_WIDGET);
            p.circle_filled(sp, 11.0, fill);
        }
        let font = fonts::semibold(if label.len() > 2 { 7.5 } else { 8.5 });
        p.text(sp, Align2::CENTER_CENTER, label.to_string(), &font, if g > 0.35 { gpui::black() } else { theme::hsla(theme::TEXT) });
    }
    // Puck(s)
    let to_screen = |x: f32, y: f32| c + Vec2::new(x * r, -y * r);
    if src.channels() == 2 && !src.is_surround() {
        for s in [-0.5, 0.5] {
            let x = (pan.x + s * pan.width).clamp(-1.0, 1.0);
            p.circle_filled(to_screen(x, pan.y), 5.0, theme::ACCENT_SOFT);
        }
    }
    let puck = to_screen(pan.x, pan.y);
    let lift = 8.0 + pan.z * 4.0;
    if pan.z > 0.01 {
        p.circle_stroke(puck, lift + 5.0, 1.5, theme::alpha(theme::ACCENT_HOT, 0.4 + pan.z * 0.6));
    }
    p.circle_filled(puck, 8.0, theme::ACCENT);
    p.circle_stroke(puck, 8.0, 2.0, gpui::white());
    if src.is_surround() {
        p.text(rect.left_top() + Vec2::new(8.0, 8.0), Align2::LEFT_TOP, "Multichannel source: channels map 1:1, no panning", &fonts::regular(10.0), theme::TEXT_FAINT);
    }
}

/// Moves the source to `pos` (clamped into the room) on all `ids`.
fn drag_to(v: &mut EditorView, ids: &[ClipId], rect: Rect, pos: Pos2) {
    let (c, r) = room(rect);
    let d = (pos - c) / r;
    let mut d = Vec2::new(d.x, -d.y);
    if d.length() > 1.0 {
        d = d.normalized();
    }
    let Some(mut a) = ids.first().and_then(|id| v.e.project.timeline.clip(*id)).map(|c| c.audio) else { return };
    a.pan.x = d.x;
    a.pan.y = d.y;
    v.e.edit_live("Audio", |tl| {
        for c in tl.clips_mut(ids) {
            c.audio = a;
        }
    });
}

/// The pad for the audio clips `ids` (the first one's pan is shown).
pub fn show(window: &mut Window, cx: &mut Context<EditorView>, ids: Rc<Vec<ClipId>>, src: ChannelLayout, dst: ChannelLayout) -> impl IntoElement {
    let dragging = window.use_keyed_state(ElementId::Name("surround-pad".into()), cx, |_, _| false);
    let first = ids.first().copied();
    let canvas = interactive_canvas(
        &cx.entity(),
        move |v, p, rect, _| {
            let pan = first.and_then(|id| v.e.project.timeline.clip(id)).map(|c| c.audio.pan).unwrap_or_default();
            paint(p, rect, pan, src, dst);
        },
        move |v, ev, rect, _, cx| {
            if src.is_surround() {
                return false;
            }
            match ev {
                CanvasEvent::Down { pos, button: MouseButton::Left, .. } => {
                    dragging.update(cx, |d, _| *d = true);
                    drag_to(v, &ids, rect, pos);
                    true
                }
                CanvasEvent::Move { pos, pressed: Some(MouseButton::Left), .. } if *dragging.read(cx) => {
                    drag_to(v, &ids, rect, pos);
                    true
                }
                CanvasEvent::Up { .. } => {
                    dragging.update(cx, |d, _| *d = false);
                    false
                }
                _ => false,
            }
        },
    );
    div().w_full().max_w(px(300.0)).h(px(210.0)).child(canvas.size_full())
}
