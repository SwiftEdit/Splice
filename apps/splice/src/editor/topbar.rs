use super::Editor;
use egui::{Align, Align2, Layout};
use splice_ui::widgets::tab_toggle;
use splice_ui::{fonts, icons, theme};

pub fn show(e: &mut Editor, ui: &mut egui::Ui) {
    let rect = ui.max_rect();
    ui.painter().line_segment([rect.left_bottom(), rect.right_bottom()], egui::Stroke::new(1.0, theme::LINE));
    ui.horizontal_centered(|ui| {
        ui.add_space(8.0);
        menu(e, ui);
        ui.add_space(6.0);
        if tab_toggle(ui, icons::PHOTO_VIDEO, "Media Pool", e.show.pool).clicked() {
            e.show.pool = !e.show.pool;
        }
        if tab_toggle(ui, icons::WAND, "Effects", e.show.effects).clicked() {
            e.show.effects = !e.show.effects;
        }
        ui.with_layout(Layout::right_to_left(Align::Center), |ui| {
            ui.add_space(8.0);
            if tab_toggle(ui, icons::ADJUST, "Inspector", e.show.inspector).clicked() {
                e.show.inspector = !e.show.inspector;
            }
            if tab_toggle(ui, icons::ADJUSTMENTS, "Mixer", e.show.mixer).clicked() {
                e.show.mixer = !e.show.mixer;
            }
        });
    });
    // Project title, centred.
    let state = if e.dirty { "Edited" } else { "Saved" };
    let title = format!("{}", e.project.name);
    let p = ui.painter();
    let r = p.text(rect.center(), Align2::CENTER_CENTER, &title, fonts::semibold(13.0), theme::TEXT);
    p.text(r.right_center() + egui::vec2(10.0, 0.0), Align2::LEFT_CENTER, state, fonts::regular(11.0), theme::TEXT_FAINT);
}

fn menu(e: &mut Editor, ui: &mut egui::Ui) {
    let logo = splice_ui::brand::logo_texture(ui.ctx());
    let resp = ui.add(egui::Button::image(egui::Image::new(&logo).fit_to_exact_size(egui::vec2(18.0, 18.0))).frame(false));
    egui::Popup::menu(&resp).show(|ui| {
        ui.set_min_width(220.0);
        if ui.button(format!("{}  Import Media…", icons::IMPORT)).clicked() {
            e.import_dialog();
        }
        ui.separator();
        if ui.button(format!("{}  Save Project", icons::SAVE)).clicked() {
            e.save(false);
        }
        if ui.button(format!("{}  Save Project As…", icons::COPY)).clicked() {
            e.save(true);
        }
        ui.separator();
        if ui.button(format!("{}  Undo", icons::UNDO)).clicked() {
            e.undo();
        }
        if ui.button(format!("{}  Redo", icons::REDO)).clicked() {
            e.redo();
        }
        ui.separator();
        if ui.button(format!("{}  Close Project", icons::HOME)).clicked() {
            e.close_project();
        }
    });
    resp.on_hover_text("Splice menu");
}
