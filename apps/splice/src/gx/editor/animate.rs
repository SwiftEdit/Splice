//! Inspector rows for animated properties: a keyframe button in front of
//! each value, keyframe navigation and the curve between keyframes (GPUI
//! version of `crate::editor::animate`).

use super::inspector::{hint, on_value, Col};
use super::{curve, EditorView};
use crate::editor::Editor;
use gpui::{div, prelude::*, px, AnyElement, Context, Div, ElementId, Stateful, Window};
use splice_core::{Clip, ClipId, Param};
use splice_ui::gp::controls::{drag_value, slider};
use splice_ui::gp::paint::paint_canvas;
use splice_ui::gp::widgets::{button, prop_row, tooltip, FontExt};
use splice_ui::gp::{fonts, theme, Pos2};
use std::rc::Rc;

/// Range and look of a value slider (egui `Slider` settings).
#[derive(Clone, Copy)]
pub struct Spec {
    lo: f64,
    hi: f64,
    decimals: usize,
    suffix: &'static str,
    log: bool,
}

impl Spec {
    pub fn new(lo: f64, hi: f64, decimals: usize, suffix: &'static str) -> Self {
        Self { lo, hi, decimals, suffix, log: false }
    }

    /// egui `Slider::logarithmic(true)` (positive ranges).
    pub fn logarithmic(self) -> Self {
        Self { log: true, ..self }
    }

    /// The slider for `value`; `f(view, new_value)` applies a change.
    pub fn slider(self, cx: &Context<EditorView>, id: impl Into<ElementId>, value: f64, f: impl Fn(&mut EditorView, f64) + 'static) -> AnyElement {
        let id: ElementId = id.into();
        let Spec { lo, hi, decimals, suffix, log } = self;
        let step = 10f64.powi(-(decimals as i32));
        let round = move |v: f64| ((v / step).round() * step).clamp(lo, hi);
        if !log {
            return slider(id, value, lo..=hi, on_value(cx, move |v, x| f(v, round(x)))).decimals(decimals).suffix(suffix).step(step).into_any_element();
        }
        // The rail moves on a log scale; the value box shows the value.
        let f = Rc::new(f);
        let ratio = (hi / lo).ln();
        let t = ((value.max(lo) / lo).ln() / ratio).clamp(0.0, 1.0);
        let f1 = f.clone();
        let rail = slider(id.clone(), t, 0.0..=1.0, on_value(cx, move |v, t| f1(v, round(lo * (t * ratio).exp())))).show_value(false);
        let boxed = drag_value(ElementId::Name(format!("{id}-value").into()), value, lo..=hi, on_value(cx, move |v, x| f(v, round(x))))
            .decimals(decimals)
            .suffix(suffix)
            .speed((hi - lo) / 300.0);
        div().flex().items_center().gap(px(6.0)).child(rail).child(boxed).into_any_element()
    }
}

/// Diamond keyframe button. `here` = a keyframe exists at the playhead.
fn key_button(id: ElementId, animated: bool, here: bool, enabled: bool) -> Stateful<Div> {
    let color = if !enabled {
        theme::alpha(theme::TEXT_FAINT, 0.4)
    } else if animated {
        theme::hsla(theme::ACCENT)
    } else {
        theme::hsla(theme::TEXT_FAINT)
    };
    // The canvas paints in the text colour, so the hover style recolours it.
    let diamond = paint_canvas(move |p, r| {
        let col = p.window.text_style().color;
        let (c, d) = (r.center(), 5.0);
        let pts = [Pos2::new(c.x, c.y - d), Pos2::new(c.x + d, c.y), Pos2::new(c.x, c.y + d), Pos2::new(c.x - d, c.y)];
        if here {
            p.convex_polygon(&pts, col);
        }
        p.polyline(&[pts[0], pts[1], pts[2], pts[3], pts[0]], 1.3, col);
    })
    .size_full();
    let el = div().id(id).w(px(16.0)).h(px(18.0)).flex_none().text_color(color).child(diamond);
    let el = if enabled && !animated { el.hover(|s| s.text_color(theme::TEXT)) } else { el };
    let tip = match (animated, here) {
        (_, true) => "Remove the keyframe at the playhead",
        (true, false) => "Add a keyframe at the playhead",
        (false, false) => "Animate: add a keyframe at the playhead",
    };
    el.tooltip(tooltip(if enabled { tip } else { "Move the playhead over the clip to set keyframes" }))
}

/// Adds or removes the keyframe of `p` at the playhead.
fn toggle_key(e: &mut Editor, id: ClipId, p: Param) {
    let Some(clip) = e.project.timeline.clip(id) else { return };
    let local = e.playhead() - clip.start;
    if local < 0 || local >= clip.duration {
        return;
    }
    let here = clip.anim.keys(p).iter().any(|k| k.frame == local);
    e.edit(if here { "Remove Keyframe" } else { "Add Keyframe" }, |tl| {
        if let Some(c) = tl.clip_mut(id) {
            if here {
                c.anim.remove_key(p, local);
            } else {
                let cur = c.param_value(p, local as f64);
                c.anim.set_key(p, local, cur);
            }
        }
    });
}

/// Sets `p` at the playhead (clamped into the clip).
fn set_value(e: &mut Editor, id: ClipId, p: Param, label: &str, v: f32) {
    let Some(clip) = e.project.timeline.clip(id) else { return };
    let at = (e.playhead() - clip.start).clamp(0, clip.duration - 1);
    e.edit_live(label, |tl| {
        if let Some(c) = tl.clip_mut(id) {
            c.set_param(p, at, v);
        }
    });
}

/// One property row with keyframe button and slider.
pub fn row(v: &mut EditorView, cx: &mut Context<EditorView>, col: &mut Col, clip: &Clip, p: Param, label: &'static str, spec: Spec) {
    let local = v.e.playhead() - clip.start;
    let inside = local >= 0 && local < clip.duration;
    let animated = clip.anim.is_animated(p);
    let here = clip.anim.keys(p).iter().any(|k| k.frame == local);
    let value = clip.param_value(p, local as f64) as f64;
    let id = clip.id;
    let mut key = key_button(ElementId::Name(format!("insp-key-{}", p.name()).into()), animated, here, inside);
    if inside {
        key = key.on_click(cx.listener(move |this, _, _, cx| {
            toggle_key(&mut this.e, id, p);
            cx.notify();
        }));
    }
    let slider = spec.slider(cx, ElementId::Name(format!("insp-{}", p.name()).into()), value, move |this, x| set_value(&mut this.e, id, p, label, x as f32));
    col.add(prop_row(label, div().flex().items_center().gap(px(6.0)).child(key).child(slider)));
}

/// egui `add_enabled(.., Button)`: faded and inert when disabled.
fn nav_button(id: &'static str, text: String, tip: &'static str, enabled: bool) -> Stateful<Div> {
    if enabled {
        return button(id, text).tooltip(tooltip(tip));
    }
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(20.0))
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(4.0))
        .bg(theme::BG_WIDGET)
        .border_1()
        .border_color(gpui::transparent_black())
        .font_id(&fonts::body())
        .text_color(theme::TEXT)
        .whitespace_nowrap()
        .opacity(0.5)
        .child(text)
}

/// Keyframe navigation and the curve of the segment under the playhead.
pub fn motion_section(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>, col: &mut Col, clip: &Clip, params: &[Param]) {
    let frames = clip.anim.frames();
    let local = v.e.playhead() - clip.start;
    let start = clip.start;
    let prev = frames.iter().rev().find(|f| **f < local).copied();
    let next = frames.iter().find(|f| **f > local).copied();
    let seek = |b: Stateful<Div>, to: Option<i64>, cx: &mut Context<EditorView>| match to {
        Some(f) => b.on_click(cx.listener(move |this, _, _, cx| {
            this.e.engine.seek(start + f);
            cx.notify();
        })),
        None => b,
    };
    let n = frames.len();
    let prev_b = seek(nav_button("insp-key-prev", format!("{}  Previous", splice_ui::icons::PREV), "Go to the previous keyframe", prev.is_some()), prev, cx);
    let next_b = seek(nav_button("insp-key-next", format!("Next  {}", splice_ui::icons::NEXT), "Go to the next keyframe", next.is_some()), next, cx);
    let count = div().font_id(&fonts::regular(10.5)).text_color(theme::TEXT_FAINT).whitespace_nowrap().child(format!("{n} keyframe{}", if n == 1 { "" } else { "s" }));
    col.add(div().flex().items_center().gap(px(6.0)).pl(px(12.0)).child(prev_b).child(next_b).child(count));
    let segs: Vec<Param> = params.iter().copied().filter(|p| clip.anim.segment(*p, local).is_some()).collect();
    col.space(6.0);
    let Some((k0, k1)) = segs.first().and_then(|p| clip.anim.segment(*p, local)) else {
        hint(col, "Set two keyframes, then place the playhead between them to choose how the motion speeds up and slows down.", 10.5);
        return;
    };
    hint(col, format!("Curve from frame {} to {} ({}).", k0.frame, k1.frame, segs.iter().map(|p| p.name()).collect::<Vec<_>>().join(", ")), 10.5);
    col.space(4.0);
    let id = clip.id;
    let apply: curve::Apply = Rc::new(move |this: &mut EditorView, ease| {
        this.e.edit_live("Keyframe Curve", |tl| {
            if let Some(c) = tl.clip_mut(id) {
                segs.iter().for_each(|p| c.anim.set_ease(*p, local, ease));
            }
        });
    });
    col.add(div().px(px(12.0)).child(curve::picker(window, cx, "motion-curve", k0.ease, apply)));
    col.space(4.0);
    let params: Vec<Param> = params.to_vec();
    let remove = button("insp-key-clear", "Remove All Keyframes").on_click(cx.listener(move |this, _, _, cx| {
        this.e.edit("Remove Keyframes", |tl| {
            if let Some(c) = tl.clip_mut(id) {
                params.iter().for_each(|p| c.anim.clear(*p));
            }
        });
        cx.notify();
    }));
    col.add(div().flex().pl(px(12.0)).child(remove));
}
