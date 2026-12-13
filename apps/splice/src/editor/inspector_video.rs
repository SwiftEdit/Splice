//! Inspector, Video tab: transform and opacity with keyframes, fades with
//! curves and the transition into the clip.

use super::animate::{self, hint};
use super::inspector::section;
use super::Editor;
use egui::{Slider, Ui};
use splice_core::{Clip, Param, Transition, TransitionKind};
use splice_ui::icons;
use splice_ui::widgets::prop_row;

pub fn video_tab(e: &mut Editor, ui: &mut Ui, clip: &Clip) {
    let animated = !clip.anim.is_empty();
    section(e, ui, "Transform", clip.transform != Default::default() || animated, |e, ui| {
        animate::row(e, ui, clip, Param::Zoom, "Zoom", |v| Slider::new(v, 0.05..=4.0).logarithmic(true).fixed_decimals(3));
        animate::row(e, ui, clip, Param::X, "Position X", |v| Slider::new(v, -2000.0..=2000.0).fixed_decimals(1));
        animate::row(e, ui, clip, Param::Y, "Position Y", |v| Slider::new(v, -2000.0..=2000.0).fixed_decimals(1));
        animate::row(e, ui, clip, Param::Rotation, "Rotation", |v| Slider::new(v, -360.0..=360.0).suffix("°").fixed_decimals(1));
        let mut t = clip.transform;
        let mut changed = false;
        prop_row(ui, "Flip", |ui| {
            changed |= ui.toggle_value(&mut t.flip_h, format!("{} H", icons::ARROW_RIGHT)).changed();
            changed |= ui.toggle_value(&mut t.flip_v, "V").changed();
            if ui.button(icons::ROTATE).on_hover_text("Reset position, zoom and rotation").clicked() {
                t = splice_core::Transform { opacity: t.opacity, ..Default::default() };
                changed = true;
            }
        });
        if changed {
            let id = clip.id;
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
    });
    section(e, ui, "Composite", clip.transform.opacity < 1.0 || clip.anim.is_animated(Param::Opacity), |e, ui| {
        animate::row(e, ui, clip, Param::Opacity, "Opacity", |v| Slider::new(v, 0.0..=1.0).fixed_decimals(2));
    });
    super::inspector_fx::color_section(e, ui, clip);
    super::inspector_fx::fx_section(e, ui, clip);
    section(e, ui, "Animation", animated, |e, ui| animate::motion_section(e, ui, clip, &Param::VIDEO));
    fade_section(e, ui, clip);
    transition_section(e, ui, clip);
}

/// Fade in / out with their curves (video and audio clips).
pub fn fade_section(e: &mut Editor, ui: &mut Ui, clip: &Clip) {
    let fps = e.project.timeline.rate.as_f64() as f32;
    let id = clip.id;
    section(e, ui, "Fades", clip.fade_in > 0 || clip.fade_out > 0, |e, ui| {
        for out in [false, true] {
            let (frames, ease) = if out { (clip.fade_out, clip.fade_out_ease) } else { (clip.fade_in, clip.fade_in_ease) };
            let mut secs = frames as f32 / fps;
            let label = if out { "Fade Out" } else { "Fade In" };
            let mut changed = false;
            prop_row(ui, label, |ui| changed = ui.add(Slider::new(&mut secs, 0.0..=5.0).suffix(" s").fixed_decimals(2)).changed());
            if changed {
                let f = (secs * fps).round() as i64;
                e.edit_live("Fade", |tl| {
                    for c in tl.clips_mut(&tl.with_links(&[id])) {
                        let v = f.min(c.duration);
                        if out {
                            c.fade_out = v;
                        } else {
                            c.fade_in = v;
                        }
                    }
                });
            }
            if frames > 0 {
                ui.horizontal(|ui| {
                    ui.add_space(12.0);
                    ui.vertical(|ui| {
                        if let Some(new) = super::curve::presets(ui, ease) {
                            e.edit("Fade Curve", |tl| {
                                for c in tl.clips_mut(&tl.with_links(&[id])) {
                                    if out {
                                        c.fade_out_ease = new;
                                    } else {
                                        c.fade_in_ease = new;
                                    }
                                }
                            });
                        }
                    });
                });
                ui.add_space(6.0);
            }
        }
    });
}

/// The transition into this clip: type, length and curve.
pub fn transition_section(e: &mut Editor, ui: &mut Ui, clip: &Clip) {
    let id = clip.id;
    let fps = e.project.timeline.rate.as_f64() as f32;
    section(e, ui, "Transition In", clip.transition.is_some(), |e, ui| {
        let Some(tr) = clip.transition else {
            hint(ui, "Drag a transition from the Effects Library onto the cut before this clip.");
            return;
        };
        let mut next = tr;
        prop_row(ui, "Type", |ui| {
            egui::ComboBox::from_id_salt("tr-kind").selected_text(tr.kind.name()).height(420.0).show_ui(ui, |ui| {
                for (group, kinds) in TransitionKind::GROUPS {
                    ui.label(egui::RichText::new(*group).color(splice_ui::theme::TEXT_FAINT));
                    for k in kinds.iter() {
                        ui.selectable_value(&mut next.kind, *k, k.name());
                    }
                }
            });
        });
        let mut secs = tr.duration as f32 / fps;
        prop_row(ui, "Duration", |ui| {
            if ui.add(Slider::new(&mut secs, 0.1..=5.0).suffix(" s").fixed_decimals(2)).changed() {
                next.duration = ((secs * fps).round() as i64).max(2);
            }
        });
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width() - 12.0);
                if let Some(ease) = super::curve::picker(ui, "tr-curve", tr.ease) {
                    next.ease = ease;
                }
            });
        });
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            if ui.button(format!("{}  Remove Transition", icons::CLOSE)).clicked() {
                e.edit("Remove Transition", |tl| {
                    if let Some(c) = tl.clip_mut(id) {
                        c.transition = None;
                    }
                });
            }
        });
        if next != tr {
            set_transition(e, id, Some(next));
        }
    });
}

/// Sets the transition of `id` and mirrors it onto linked audio cuts.
pub fn set_transition(e: &mut Editor, id: splice_core::ClipId, tr: Option<Transition>) {
    e.edit_live("Transition", |tl| {
        let linked = tl.with_links(&[id]);
        for lid in linked {
            let Some(c) = tl.clip(lid).cloned() else { continue };
            let audio = tl.track(c.track).is_some_and(|t| t.kind == splice_core::TrackKind::Audio);
            let has_before = tl.clip_before(&c).is_some();
            let t = tr.map(|t| if audio { Transition { kind: TransitionKind::Crossfade, ..t } } else { t });
            if let Some(cm) = tl.clip_mut(lid) {
                if lid == id || has_before || t.is_none() {
                    cm.transition = t;
                }
            }
        }
    });
}
