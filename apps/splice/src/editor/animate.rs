//! Inspector rows for animated properties: a keyframe button in front of
//! each value, keyframe navigation and the curve between keyframes.

use super::Editor;
use egui::{Pos2, Rect, Sense, Shape, Stroke, Ui, Vec2};
use splice_core::{Clip, Param};
use splice_ui::widgets::prop_row;
use splice_ui::{fonts, theme};

/// Diamond keyframe button. `here` = a keyframe exists at the playhead.
fn key_button(ui: &mut Ui, animated: bool, here: bool, enabled: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(16.0, 18.0), if enabled { Sense::click() } else { Sense::hover() });
    let c = r.center();
    let d = 5.0;
    let pts = vec![Pos2::new(c.x, c.y - d), Pos2::new(c.x + d, c.y), Pos2::new(c.x, c.y + d), Pos2::new(c.x - d, c.y)];
    let col = if !enabled {
        theme::TEXT_FAINT.linear_multiply(0.4)
    } else if animated {
        theme::ACCENT
    } else if resp.hovered() {
        theme::TEXT
    } else {
        theme::TEXT_FAINT
    };
    let fill = if here { col } else { egui::Color32::TRANSPARENT };
    ui.painter().add(Shape::convex_polygon(pts, fill, Stroke::new(1.3, col)));
    let tip = match (animated, here) {
        (_, true) => "Remove the keyframe at the playhead",
        (true, false) => "Add a keyframe at the playhead",
        (false, false) => "Animate: add a keyframe at the playhead",
    };
    resp.on_hover_text(if enabled { tip } else { "Move the playhead over the clip to set keyframes" })
}

/// One property row with keyframe button and slider. Applies the change.
pub fn row(e: &mut Editor, ui: &mut Ui, clip: &Clip, p: Param, label: &str, slider: impl FnOnce(&mut f32) -> egui::Slider) {
    let local = e.playhead() - clip.start;
    let inside = local >= 0 && local < clip.duration;
    let animated = clip.anim.is_animated(p);
    let here = clip.anim.keys(p).iter().any(|k| k.frame == local);
    let mut v = clip.param_value(p, local as f64);
    let (mut changed, mut toggled) = (false, false);
    prop_row(ui, label, |ui| {
        toggled = key_button(ui, animated, here, inside).clicked();
        changed = ui.add(slider(&mut v)).changed();
    });
    let id = clip.id;
    if toggled {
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
    } else if changed {
        let at = if inside { local } else { local.clamp(0, clip.duration - 1) };
        e.edit_live(label, |tl| {
            if let Some(c) = tl.clip_mut(id) {
                c.set_param(p, at, v);
            }
        });
    }
}

/// Keyframe navigation and the curve of the segment under the playhead.
pub fn motion_section(e: &mut Editor, ui: &mut Ui, clip: &Clip, params: &[Param]) {
    let frames = clip.anim.frames();
    let local = e.playhead() - clip.start;
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        let prev = frames.iter().rev().find(|f| **f < local).copied();
        let next = frames.iter().find(|f| **f > local).copied();
        if ui.add_enabled(prev.is_some(), egui::Button::new(format!("{}  Previous", splice_ui::icons::PREV))).on_hover_text("Go to the previous keyframe").clicked() {
            e.engine.seek(clip.start + prev.unwrap_or(0));
        }
        if ui.add_enabled(next.is_some(), egui::Button::new(format!("Next  {}", splice_ui::icons::NEXT))).on_hover_text("Go to the next keyframe").clicked() {
            e.engine.seek(clip.start + next.unwrap_or(0));
        }
        let n = frames.len();
        ui.label(egui::RichText::new(format!("{n} keyframe{}", if n == 1 { "" } else { "s" })).font(fonts::regular(10.5)).color(theme::TEXT_FAINT));
    });
    let segs: Vec<Param> = params.iter().copied().filter(|p| clip.anim.segment(*p, local).is_some()).collect();
    ui.add_space(6.0);
    let Some(first) = segs.first().copied() else {
        hint(ui, "Set two keyframes, then place the playhead between them to choose how the motion speeds up and slows down.");
        return;
    };
    let (k0, k1) = clip.anim.segment(first, local).unwrap();
    hint(ui, &format!("Curve from frame {} to {} ({}).", k0.frame, k1.frame, segs.iter().map(|p| p.name()).collect::<Vec<_>>().join(", ")));
    ui.add_space(4.0);
    let id = clip.id;
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        ui.vertical(|ui| {
            ui.set_width(ui.available_width() - 12.0);
            if let Some(ease) = super::curve::picker(ui, "motion-curve", k0.ease) {
                e.edit_live("Keyframe Curve", |tl| {
                    if let Some(c) = tl.clip_mut(id) {
                        segs.iter().for_each(|p| c.anim.set_ease(*p, local, ease));
                    }
                });
            }
        });
    });
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        ui.add_space(12.0);
        if ui.button("Remove All Keyframes").clicked() {
            e.edit("Remove Keyframes", |tl| {
                if let Some(c) = tl.clip_mut(id) {
                    params.iter().for_each(|p| c.anim.clear(*p));
                }
            });
        }
    });
}

pub fn hint(ui: &mut Ui, text: &str) {
    ui.horizontal_wrapped(|ui| {
        ui.add_space(12.0);
        ui.label(egui::RichText::new(text).font(fonts::regular(10.5)).color(theme::TEXT_DIM));
    });
}

/// Keyframe marks along the bottom of a clip in the timeline.
pub fn paint_marks(p: &egui::Painter, clip: &Clip, r: Rect, ppf: f32) {
    for f in clip.anim.frames() {
        let x = r.left() + f as f32 * ppf;
        if x < r.left() - 1.0 || x > r.right() + 1.0 {
            continue;
        }
        let c = Pos2::new(x, r.bottom() - 5.0);
        let d = 3.5;
        let pts = vec![Pos2::new(c.x, c.y - d), Pos2::new(c.x + d, c.y), Pos2::new(c.x, c.y + d), Pos2::new(c.x - d, c.y)];
        p.add(Shape::convex_polygon(pts, theme::ACCENT_HOT, Stroke::new(1.0, egui::Color32::from_black_alpha(160))));
    }
}
