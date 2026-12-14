//! Inspector, Video tab: transform and opacity with keyframes, fades with
//! curves and the transition into the clip (GPUI version of
//! `crate::editor::inspector_video`).

use super::animate::{self, Spec};
use super::curve::{self, Apply};
use super::inspector::{hint, section, Col};
use super::EditorView;
use crate::editor::inspector_video::set_transition;
use crate::editor::Editor;
use gpui::{div, prelude::*, px, Context, Window};
use splice_core::{Clip, ClipId, Param, Transform, Transition, TransitionKind};
use splice_ui::gp::controls::{combo, MenuItem};
use splice_ui::gp::widgets::{button, prop_row, selectable, tooltip};
use splice_ui::icons;
use std::rc::Rc;

pub fn video_tab(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>, col: &mut Col, clip: &Clip) {
    let animated = !clip.anim.is_empty();
    let id = clip.id;
    section(v, cx, col, "Transform", clip.transform != Default::default() || animated, |v, cx, col| {
        animate::row(v, cx, col, clip, Param::Zoom, "Zoom", Spec::new(0.05, 4.0, 3, "").logarithmic());
        animate::row(v, cx, col, clip, Param::X, "Position X", Spec::new(-2000.0, 2000.0, 1, ""));
        animate::row(v, cx, col, clip, Param::Y, "Position Y", Spec::new(-2000.0, 2000.0, 1, ""));
        animate::row(v, cx, col, clip, Param::Rotation, "Rotation", Spec::new(-360.0, 360.0, 1, "°"));
        let t = clip.transform;
        let flip_h = selectable("insp-flip-h", format!("{} H", icons::ARROW_RIGHT), t.flip_h).on_click(cx.listener(move |this, _, _, cx| {
            set_transform(&mut this.e, id, |t| t.flip_h = !t.flip_h);
            cx.notify();
        }));
        let flip_v = selectable("insp-flip-v", "V", t.flip_v).on_click(cx.listener(move |this, _, _, cx| {
            set_transform(&mut this.e, id, |t| t.flip_v = !t.flip_v);
            cx.notify();
        }));
        let reset = button("insp-reset", icons::ROTATE).tooltip(tooltip("Reset position, zoom and rotation")).on_click(cx.listener(move |this, _, _, cx| {
            set_transform(&mut this.e, id, |t| *t = Transform { opacity: t.opacity, ..Default::default() });
            cx.notify();
        }));
        col.add(prop_row("Flip", div().flex().items_center().gap(px(6.0)).child(flip_h).child(flip_v).child(reset)));
    });
    section(v, cx, col, "Composite", clip.transform.opacity < 1.0 || clip.anim.is_animated(Param::Opacity), |v, cx, col| {
        animate::row(v, cx, col, clip, Param::Opacity, "Opacity", Spec::new(0.0, 1.0, 2, ""));
    });
    super::inspector_fx::color_section(v, cx, col, clip);
    super::inspector_fx::fx_section(v, cx, col, clip);
    section(v, cx, col, "Animation", animated, |v, cx, col| animate::motion_section(v, window, cx, col, clip, &Param::VIDEO));
    fade_section(v, cx, col, clip);
    transition_section(v, window, cx, col, clip);
}

/// Changes the transform of `id` (one undo step, like the egui flip row).
fn set_transform(e: &mut Editor, id: ClipId, f: impl FnOnce(&mut Transform)) {
    let Some(mut t) = e.project.timeline.clip(id).map(|c| c.transform) else { return };
    f(&mut t);
    e.edit("Transform", |tl| {
        if let Some(c) = tl.clip_mut(id) {
            c.transform = t;
            for p in [Param::X, Param::Y, Param::Zoom, Param::Rotation] {
                if t.x == 0.0 && t.y == 0.0 && t.zoom == 1.0 && t.rotation == 0.0 {
                    c.anim.clear(p);
                }
            }
        }
    });
}

/// Fade in / out with their curves (video and audio clips).
pub fn fade_section(v: &mut EditorView, cx: &mut Context<EditorView>, col: &mut Col, clip: &Clip) {
    let fps = v.e.project.timeline.rate.as_f64() as f32;
    let id = clip.id;
    section(v, cx, col, "Fades", clip.fade_in > 0 || clip.fade_out > 0, |_, cx, col| {
        for out in [false, true] {
            let (frames, ease) = if out { (clip.fade_out, clip.fade_out_ease) } else { (clip.fade_in, clip.fade_in_ease) };
            let (label, slider_id, curve_id) = if out { ("Fade Out", "insp-fade-out", "fade-out-curve") } else { ("Fade In", "insp-fade-in", "fade-in-curve") };
            let slider = Spec::new(0.0, 5.0, 2, " s").slider(cx, slider_id, (frames as f32 / fps) as f64, move |this, secs| {
                let f = (secs as f32 * fps).round() as i64;
                this.e.edit_live("Fade", |tl| {
                    for c in tl.clips_mut(&tl.with_links(&[id])) {
                        let v = f.min(c.duration);
                        if out {
                            c.fade_out = v;
                        } else {
                            c.fade_in = v;
                        }
                    }
                });
            });
            col.add(prop_row(label, slider));
            if frames > 0 {
                let apply: Apply = Rc::new(move |this: &mut EditorView, new| {
                    this.e.edit("Fade Curve", |tl| {
                        for c in tl.clips_mut(&tl.with_links(&[id])) {
                            if out {
                                c.fade_out_ease = new;
                            } else {
                                c.fade_in_ease = new;
                            }
                        }
                    });
                });
                col.add(div().pl(px(12.0)).child(curve::presets(cx, curve_id, ease, apply)));
                col.space(6.0);
            }
        }
    });
}

/// Changes the transition into `id` (and its linked audio cuts).
fn edit_transition(e: &mut Editor, id: ClipId, f: impl FnOnce(&mut Transition)) {
    let Some(tr) = e.project.timeline.clip(id).and_then(|c| c.transition) else { return };
    let mut next = tr;
    f(&mut next);
    if next != tr {
        set_transition(e, id, Some(next));
    }
}

/// The transition into this clip: type, length and curve.
pub fn transition_section(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>, col: &mut Col, clip: &Clip) {
    let id = clip.id;
    let fps = v.e.project.timeline.rate.as_f64() as f32;
    section(v, cx, col, "Transition In", clip.transition.is_some(), |_, cx, col| {
        let Some(tr) = clip.transition else {
            hint(col, "Drag a transition from the Effects Library onto the cut before this clip.", 10.5);
            return;
        };
        let view = cx.entity();
        let kind = combo("tr-kind", tr.kind.name(), move || {
            let mut items = Vec::new();
            for (group, kinds) in TransitionKind::GROUPS {
                items.push(MenuItem::Heading((*group).into()));
                for k in kinds.iter().copied() {
                    let view = view.clone();
                    items.push(MenuItem::item(k.name(), k == tr.kind, move |_, cx| {
                        view.update(cx, |this, cx| {
                            edit_transition(&mut this.e, id, |t| t.kind = k);
                            cx.notify();
                        })
                    }));
                }
            }
            items
        });
        col.add(prop_row("Type", kind));
        let duration = Spec::new(0.1, 5.0, 2, " s").slider(cx, "insp-tr-duration", (tr.duration as f32 / fps) as f64, move |this, secs| {
            edit_transition(&mut this.e, id, |t| t.duration = ((secs as f32 * fps).round() as i64).max(2));
        });
        col.add(prop_row("Duration", duration));
        let apply: Apply = Rc::new(move |this: &mut EditorView, ease| edit_transition(&mut this.e, id, |t| t.ease = ease));
        col.add(div().px(px(12.0)).child(curve::picker(window, cx, "tr-curve", tr.ease, apply)));
        let remove = button("insp-tr-remove", format!("{}  Remove Transition", icons::CLOSE)).on_click(cx.listener(move |this, _, _, cx| {
            this.e.edit("Remove Transition", |tl| {
                if let Some(c) = tl.clip_mut(id) {
                    c.transition = None;
                }
            });
            cx.notify();
        }));
        col.add(div().flex().pl(px(12.0)).child(remove));
    });
}
