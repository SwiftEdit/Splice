use crate::app::Installer;
use crate::components::{mb, Part};
use crate::payload::Payload;
use egui::{RichText, Vec2};
use splice_ui::{brand, fonts, theme};

pub fn show(app: &mut Installer, ui: &mut egui::Ui) {
    let Some(p) = &app.payload else {
        super::title(ui, "Welcome", "This setup installs Splice on this computer.");
        ui.label(RichText::new(NO_PAYLOAD).color(theme::MUTE));
        return;
    };
    let (title, sub, rows) = facts(app, p);
    super::title(ui, title, sub);
    egui::Frame::new().fill(theme::BG_HEADER).corner_radius(8).inner_margin(16).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::Grid::new("welcome-facts").num_columns(2).spacing(Vec2::new(26.0, 12.0)).show(ui, |ui| {
            for (k, v) in rows {
                ui.label(RichText::new(k).color(theme::TEXT_DIM));
                ui.add(egui::Label::new(RichText::new(v).color(theme::TEXT)).truncate());
                ui.end_row();
            }
        });
    });
    if !app.running {
        ui.add_space(16.0);
        ui.label(RichText::new(hint(app)).font(fonts::regular(12.5)).color(theme::TEXT_DIM));
    }
}

pub const NO_PAYLOAD: &str = "No installation package was found next to this setup program, so nothing can be installed.";

pub fn hint(app: &Installer) -> &'static str {
    if app.is_update() { "Click Update to install the new version." } else { "Click Next to continue." }
}

/// Title, subtitle and the fact rows of the welcome page.
pub fn facts(app: &Installer, p: &Payload) -> (&'static str, &'static str, Vec<(&'static str, String)>) {
    let mut contents = vec!["Splice editor".to_string()];
    if p.entries.iter().any(|e| Part::of(e) == Part::Ffmpeg) {
        contents.push("FFmpeg".into());
    }
    let size = mb(p.size_of(|e| app.choices.wants(e)));
    match &app.existing {
        Some(old) => (
            "Update Splice",
            "Splice is already installed. This setup replaces it with the new version.",
            vec![
                ("Installed version", old.version.clone()),
                ("New version", brand::version_label()),
                ("Location", old.dir.display().to_string()),
                ("Size", size),
                ("Kept", "Projects, media, settings and speaker layouts".into()),
            ],
        ),
        None => (
            "Welcome",
            "This setup installs Splice on this computer.",
            vec![
                ("Version", brand::version_label()),
                ("Publisher", brand::VENDOR.to_string()),
                ("Contents", contents.join(" · ")),
                ("Size", size),
                ("Installs for", "Current user only, no administrator rights needed".into()),
            ],
        ),
    }
}
