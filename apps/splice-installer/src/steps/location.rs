use crate::app::Installer;
use crate::components::mb;
use egui::{RichText, Vec2};
use splice_ui::{fonts, icons, theme};

pub fn show(app: &mut Installer, ui: &mut egui::Ui) {
    super::title(ui, "Install Location", "Choose the folder Splice will be installed to.");
    ui.label(RichText::new("DESTINATION FOLDER").font(fonts::semibold(10.5)).color(theme::TEXT_FAINT));
    ui.add_space(4.0);
    ui.horizontal(|ui| {
        let mut text = app.dir.display().to_string();
        let edit = egui::TextEdit::singleline(&mut text).desired_width(ui.available_width() - 110.0).margin(Vec2::new(8.0, 7.0));
        if ui.add(edit).changed() {
            app.dir = text.into();
        }
        if ui.add(egui::Button::new(format!("{}  Browse…", icons::FOLDER_OPEN)).min_size(Vec2::new(100.0, 30.0))).clicked() {
            if let Some(d) = rfd::FileDialog::new().set_directory(&app.dir).pick_folder() {
                app.dir = d.join("Splice");
            }
        }
    });
    ui.add_space(18.0);
    let need = app.payload.as_ref().map(|p| app.choices.total(p)).unwrap_or(0);
    let rows = [("Space required", mb(need))];
    egui::Grid::new("loc-info").num_columns(2).spacing(Vec2::new(20.0, 10.0)).show(ui, |ui| {
        for (k, v) in rows {
            ui.label(RichText::new(k).color(theme::TEXT_DIM));
            ui.label(RichText::new(v).color(theme::TEXT));
            ui.end_row();
        }
    });
}
