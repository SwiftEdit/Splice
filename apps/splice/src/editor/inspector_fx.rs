//! Inspector, Video tab: colour correction with looks (filters) and the
//! list of video effects with their parameters.

use super::inspector::section;
use super::Editor;
use egui::{RichText, Slider, Ui};
use splice_core::{Clip, ClipId, ColorAdjust, Fx, FxKind, Look, LookKind};
use splice_ui::widgets::prop_row;
use splice_ui::{fonts, icons, theme};

fn set_clip(e: &mut Editor, id: ClipId, label: &str, live: bool, f: impl FnOnce(&mut Clip)) {
    let apply = |tl: &mut splice_core::Timeline| {
        if let Some(c) = tl.clip_mut(id) {
            f(c);
        }
    };
    if live {
        e.edit_live(label, apply);
    } else {
        e.edit(label, apply);
    }
}

pub fn color_section(e: &mut Editor, ui: &mut Ui, clip: &Clip) {
    let id = clip.id;
    section(e, ui, "Color", clip.look.is_some() || !clip.color.is_neutral(), |e, ui| {
        let current = clip.look.map(|l| l.kind.name()).unwrap_or("None");
        let mut pick = None;
        prop_row(ui, "Filter", |ui| {
            egui::ComboBox::from_id_salt(("look", id)).selected_text(current).width(ui.available_width()).height(420.0).show_ui(ui, |ui| {
                if ui.selectable_label(clip.look.is_none(), "None").clicked() {
                    pick = Some(None);
                }
                for (group, looks) in LookKind::GROUPS {
                    ui.label(RichText::new(*group).font(fonts::semibold(10.5)).color(theme::TEXT_FAINT));
                    for l in looks.iter().copied() {
                        if ui.selectable_label(clip.look.map(|c| c.kind) == Some(l), l.name()).clicked() {
                            pick = Some(Some(l));
                        }
                    }
                }
            });
        });
        if let Some(p) = pick {
            let amount = clip.look.map(|l| l.amount).unwrap_or(1.0);
            set_clip(e, id, "Filter", false, |c| c.look = p.map(|kind| Look { kind, amount }));
        }
        if let Some(look) = clip.look {
            let mut a = look.amount;
            let mut changed = false;
            prop_row(ui, "Strength", |ui| changed = ui.add(Slider::new(&mut a, 0.0..=1.0).fixed_decimals(2)).changed());
            if changed {
                set_clip(e, id, "Filter Strength", true, |c| c.look = Some(Look { amount: a, ..look }));
            }
        }
        ui.add_space(4.0);
        let mut c = clip.color;
        let mut changed = false;
        let mut row = |ui: &mut Ui, label: &str, v: &mut f32, lo: f32, hi: f32| {
            prop_row(ui, label, |ui| changed |= ui.add(Slider::new(v, lo..=hi).fixed_decimals(2)).changed());
        };
        row(ui, "Exposure", &mut c.exposure, -3.0, 3.0);
        row(ui, "Contrast", &mut c.contrast, -1.0, 1.0);
        row(ui, "Saturation", &mut c.saturation, -1.0, 1.0);
        row(ui, "Vibrance", &mut c.vibrance, -1.0, 1.0);
        row(ui, "Temperature", &mut c.temperature, -1.0, 1.0);
        row(ui, "Tint", &mut c.tint, -1.0, 1.0);
        row(ui, "Highlights", &mut c.highlights, -1.0, 1.0);
        row(ui, "Shadows", &mut c.shadows, -1.0, 1.0);
        row(ui, "Fade", &mut c.fade, 0.0, 1.0);
        row(ui, "Hue", &mut c.hue, -180.0, 180.0);
        if changed {
            set_clip(e, id, "Color", true, |cl| cl.color = c);
        }
        if (!clip.color.is_neutral() || clip.look.is_some()) && ui.button(format!("{}  Reset Color", icons::ROTATE)).clicked() {
            set_clip(e, id, "Reset Color", false, |cl| {
                cl.color = ColorAdjust::default();
                cl.look = None;
            });
        }
    });
}

pub fn fx_section(e: &mut Editor, ui: &mut Ui, clip: &Clip) {
    let id = clip.id;
    section(e, ui, "Effects", !clip.fx.is_empty(), |e, ui| {
        for (i, fx) in clip.fx.iter().enumerate() {
            effect_rows(e, ui, id, i, fx, clip.fx.len());
        }
        if clip.fx.is_empty() {
            ui.label(RichText::new("Drag an effect from the Effects Library onto the clip, or add one here.").font(fonts::regular(11.0)).color(theme::TEXT_FAINT));
        }
        ui.add_space(4.0);
        ui.menu_button(format!("{}  Add Effect", icons::PLUS), |ui| {
            for (group, kinds) in FxKind::GROUPS.iter().filter(|g| !g.0.is_empty()) {
                ui.menu_button(*group, |ui| {
                    for k in kinds.iter().copied() {
                        if ui.button(k.name()).on_hover_text(k.description()).clicked() {
                            set_clip(e, id, "Add Effect", false, |c| c.fx.push(Fx::new(k)));
                            ui.close();
                        }
                    }
                });
            }
        });
    });
}

fn effect_rows(e: &mut Editor, ui: &mut Ui, id: ClipId, i: usize, fx: &Fx, count: usize) {
    ui.add_space(3.0);
    let mut enabled = fx.enabled;
    let header = ui.horizontal(|ui| {
        if ui.checkbox(&mut enabled, "").on_hover_text("Effect on or off").changed() {
            set_clip(e, id, "Effect On/Off", false, |c| c.fx[i].enabled = enabled);
        }
        ui.label(RichText::new(fx.kind.name()).font(fonts::semibold(12.0)).color(if fx.enabled { theme::TEXT } else { theme::TEXT_FAINT }));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            if ui.small_button(icons::TRASH).on_hover_text("Remove").clicked() {
                set_clip(e, id, "Remove Effect", false, |c| {
                    c.fx.remove(i);
                });
            }
            if i + 1 < count && ui.small_button(icons::CHEVRON_DOWN).on_hover_text("Move down (applied later)").clicked() {
                set_clip(e, id, "Move Effect", false, |c| c.fx.swap(i, i + 1));
            }
        });
    });
    header.response.context_menu(|ui| {
        if i > 0 && ui.button("Move Up").clicked() {
            set_clip(e, id, "Move Effect", false, |c| c.fx.swap(i, i - 1));
        }
        if ui.button("Duplicate").clicked() {
            let copy = *fx;
            set_clip(e, id, "Duplicate Effect", false, |c| c.fx.insert(i + 1, copy));
        }
        if ui.button("Reset Values").clicked() {
            set_clip(e, id, "Reset Effect", false, |c| c.fx[i] = Fx { enabled: c.fx[i].enabled, ..Fx::new(c.fx[i].kind) });
        }
    });
    let mut params = fx.params;
    let mut changed = false;
    for (k, spec) in fx.kind.params().iter().enumerate() {
        prop_row(ui, spec.name, |ui| {
            let mut s = Slider::new(&mut params[k], spec.min..=spec.max);
            s = if spec.step > 0.0 { s.step_by(spec.step as f64).fixed_decimals(0) } else { s.fixed_decimals(2) };
            changed |= ui.add_enabled(fx.enabled, s).changed();
        });
    }
    if changed {
        set_clip(e, id, "Effect", true, |c| c.fx[i].params = params);
    }
}
