//! Page content of each installer step.

mod components;
mod finish;
mod license;
mod location;
mod progress;
mod welcome;

use crate::app::{Installer, Step};
use egui::RichText;
use splice_ui::{fonts, theme};

pub fn content(app: &mut Installer, ui: &mut egui::Ui) {
    let before_install = !matches!(app.step, Step::Installing | Step::Finished);
    if app.running && (before_install || app.failed()) {
        running_banner(ui);
    }
    match app.step {
        Step::Welcome => welcome::show(app, ui),
        Step::License => license::show(app, ui),
        Step::Location => location::show(app, ui),
        Step::Components => components::show(app, ui),
        Step::Installing => progress::show(app, ui),
        Step::Finished => finish::show(app, ui),
    }
}

/// Shown while Splice is open: its files cannot be replaced until it is closed.
fn running_banner(ui: &mut egui::Ui) {
    egui::Frame::new().fill(theme::MUTE.linear_multiply(0.18)).stroke(egui::Stroke::new(1.0, theme::MUTE)).corner_radius(8).inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(format!("{}  Splice is running", splice_ui::icons::INFO)).font(fonts::semibold(13.5)).color(theme::TEXT));
        ui.label(
            RichText::new("Close Splice completely before installing: save your work and close every Splice window. Setup continues as soon as Splice is closed.")
                .font(fonts::regular(12.5))
                .color(theme::TEXT_DIM),
        );
    });
    ui.add_space(14.0);
}

pub fn title(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(RichText::new(title).font(fonts::semibold(24.0)).color(theme::TEXT));
    ui.add_space(2.0);
    ui.label(RichText::new(sub).font(fonts::regular(13.0)).color(theme::TEXT_DIM));
    ui.add_space(20.0);
}
