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
    match app.step {
        Step::Welcome => welcome::show(app, ui),
        Step::License => license::show(app, ui),
        Step::Location => location::show(app, ui),
        Step::Components => components::show(app, ui),
        Step::Installing => progress::show(app, ui),
        Step::Finished => finish::show(app, ui),
    }
}

pub fn title(ui: &mut egui::Ui, title: &str, sub: &str) {
    ui.label(RichText::new(title).font(fonts::semibold(24.0)).color(theme::TEXT));
    ui.add_space(2.0);
    ui.label(RichText::new(sub).font(fonts::regular(13.0)).color(theme::TEXT_DIM));
    ui.add_space(20.0);
}
