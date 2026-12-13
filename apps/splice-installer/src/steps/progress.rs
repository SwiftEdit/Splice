use crate::app::Installer;
use crate::components::mb;
use crate::install::Status;
use egui::{CornerRadius, RichText, Vec2};
use splice_ui::{brand, fonts, theme};

pub fn show(app: &mut Installer, ui: &mut egui::Ui) {
    let Some(job) = &app.job else { return };
    let s = job.lock().unwrap().clone();
    let (title, sub) = heading(&s, app.is_update());
    super::title(ui, title, sub);
    let frac = fraction(&s);
    let (bar, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 8.0), egui::Sense::hover());
    ui.painter().rect_filled(bar, CornerRadius::same(4), theme::BG_WIDGET);
    let mut fill = bar;
    fill.set_width(bar.width() * frac.clamp(0.01, 1.0));
    brand::paint_gradient_bar(ui.painter(), fill);
    ui.add_space(8.0);
    ui.horizontal(|ui| {
        ui.label(RichText::new(format!("{} of {}", mb(s.done_bytes), mb(s.total_bytes))).font(fonts::mono(11.5)).color(theme::TEXT_DIM));
        ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
            ui.label(RichText::new(format!("{:.0} %", frac * 100.0)).font(fonts::mono(11.5)).color(theme::TEXT));
        });
    });
    ui.add_space(14.0);
    egui::Frame::new().fill(theme::BG_DEEP).corner_radius(8).inner_margin(12).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.set_min_height(170.0);
        if !s.finished && !s.current.is_empty() {
            ui.label(RichText::new(format!("Copying {}", s.current)).font(fonts::mono(11.0)).color(theme::TEXT));
        }
        for line in s.log.iter().rev().take(8).rev() {
            ui.horizontal(|ui| {
                ui.label(RichText::new(splice_ui::icons::CHECK).font(fonts::regular(12.0)).color(theme::METER_LOW));
                ui.label(RichText::new(line).font(fonts::mono(11.0)).color(theme::TEXT_DIM));
            });
        }
        if let Some(e) = &s.error {
            ui.add_space(4.0);
            ui.label(RichText::new(e).font(fonts::semibold(12.5)).color(theme::MUTE));
        }
    });
}

/// Title and subtitle of the progress page.
pub fn heading(s: &Status, update: bool) -> (&'static str, &'static str) {
    let done = s.finished && s.error.is_none();
    match (&s.error, done, update) {
        (Some(_), _, true) => ("Update failed", "Fix the problem below, then click Retry."),
        (Some(_), _, false) => ("Installation failed", "Fix the problem below, then click Retry."),
        (None, true, _) => ("Done", "All files are in place."),
        (None, false, true) => ("Updating Splice…", "Please wait while Splice is being updated."),
        (None, false, false) => ("Installing Splice…", "Please wait while Splice is being installed."),
    }
}

/// Copied share of the install, 0..=1.
pub fn fraction(s: &Status) -> f32 {
    if s.total_bytes == 0 { 1.0 } else { s.done_bytes as f32 / s.total_bytes as f32 }
}
