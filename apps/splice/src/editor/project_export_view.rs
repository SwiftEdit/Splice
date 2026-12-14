//! The "Export Project" dialog (egui).

use super::Editor;
use splice_ui::{fonts, theme};

impl Editor {
    pub fn export_dialog_ui(&mut self, ctx: &egui::Context) {
        let Some(d) = &mut self.export_dialog else { return };
        let (intro, option, hint) = d.texts(&self.project.name);
        let (mut cancel, mut export) = (false, false);
        let modal = egui::Modal::new(egui::Id::unique("export-project")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(egui::RichText::new("Export Project").font(fonts::semibold(15.0)).color(theme::TEXT));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(intro).color(theme::TEXT_DIM));
            ui.add_space(8.0);
            if let Some(option) = option {
                ui.checkbox(&mut d.options.linked_media, option);
                ui.add_space(2.0);
            }
            ui.label(egui::RichText::new(hint).font(fonts::regular(11.0)).color(theme::TEXT_FAINT));
            ui.add_space(12.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                export = ui.add(egui::Button::new(egui::RichText::new("Export…").color(egui::Color32::BLACK)).fill(theme::ACCENT)).clicked();
                cancel = ui.button("Cancel").clicked();
            });
        });
        if cancel || modal.should_close() {
            self.export_dialog = None;
        } else if export {
            self.start_project_export();
        }
    }
}
