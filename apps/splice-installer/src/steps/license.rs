use crate::app::Installer;
use egui::RichText;
use splice_ui::{fonts, theme};

pub const TEXT: &str = include_str!("license.txt");

pub fn show(app: &mut Installer, ui: &mut egui::Ui) {
    super::title(ui, "License Agreement", "Please read the license terms before installing Splice.");
    egui::Frame::new().fill(theme::BG_DEEP).corner_radius(8).inner_margin(14).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::ScrollArea::vertical().max_height(230.0).show(ui, |ui| {
            ui.label(RichText::new(TEXT).font(fonts::regular(12.0)).color(theme::TEXT_DIM));
        });
    });
    ui.add_space(14.0);
    ui.checkbox(&mut app.accepted, RichText::new("I accept the terms of the license agreement").color(theme::TEXT));
}
