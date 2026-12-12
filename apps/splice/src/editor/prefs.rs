//! Settings window (File > Settings…). Values are saved by the app when they
//! change (see `SpliceApp::ui`).

use super::Editor;
use egui::RichText;
use splice_ui::{fonts, theme};

impl Editor {
    pub fn settings_ui(&mut self, ctx: &egui::Context) {
        if !self.settings_open {
            return;
        }
        let modal = egui::Modal::new(egui::Id::unique("settings-modal")).show(ctx, |ui| {
            ui.set_width(440.0);
            ui.label(RichText::new("Settings").font(fonts::semibold(16.0)).color(theme::TEXT));
            ui.add_space(12.0);
            heading(ui, "VIEWER");
            ui.checkbox(&mut self.viewer_snap, "Snap when moving a picture");
            hint(ui, "Pictures snap to the centre lines and the frame edges. Hold Alt while dragging to move freely.");
            ui.add_space(12.0);
            heading(ui, "TIMELINE");
            ui.checkbox(&mut self.snapping, "Snap clips to edits and the playhead (N)");
            ui.add_space(16.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Close").clicked() {
                    ui.close();
                }
            });
        });
        if modal.should_close() {
            self.settings_open = false;
        }
    }
}

fn heading(ui: &mut egui::Ui, s: &str) {
    ui.label(RichText::new(s).font(fonts::semibold(10.5)).color(theme::TEXT_FAINT));
    ui.add_space(2.0);
}

fn hint(ui: &mut egui::Ui, s: &str) {
    ui.label(RichText::new(s).font(fonts::regular(11.0)).color(theme::TEXT_DIM));
}
