use crate::app::Installer;
use crate::components::{mb, Part};
use egui::{RichText, Vec2};
use splice_ui::{brand, fonts, theme};

pub fn show(app: &mut Installer, ui: &mut egui::Ui) {
    super::title(ui, "Welcome", "This setup installs Splice on this computer.");
    let Some(p) = &app.payload else {
        ui.label(RichText::new("No installation package was found next to this setup program, so nothing can be installed.").color(theme::MUTE));
        return;
    };
    let count = |part: Part| p.entries.iter().filter(|e| Part::of(e) == part).count();
    let mut contents = vec!["Splice editor".to_string()];
    if count(Part::Ffmpeg) > 0 {
        contents.push("FFmpeg".into());
    }
    if count(Part::Demo) > 0 {
        contents.push(format!("{} demo clips", count(Part::Demo)));
    }
    let existing = app.dir.join("uninstall.json").exists();
    let rows = [
        ("Version", brand::VERSION.to_string()),
        ("Publisher", brand::VENDOR.to_string()),
        ("Contents", contents.join(" · ")),
        ("Size", mb(p.size_of(|_| true))),
        ("Installs for", "Current user only – no administrator rights needed".into()),
        ("Existing install", if existing { "Found – it will be updated".into() } else { "None".into() }),
    ];
    egui::Frame::new().fill(theme::BG_HEADER).corner_radius(8).inner_margin(16).show(ui, |ui| {
        ui.set_width(ui.available_width());
        egui::Grid::new("welcome-facts").num_columns(2).spacing(Vec2::new(26.0, 12.0)).show(ui, |ui| {
            for (k, v) in rows {
                ui.label(RichText::new(k).color(theme::TEXT_DIM));
                ui.label(RichText::new(v).color(theme::TEXT));
                ui.end_row();
            }
        });
    });
    ui.add_space(16.0);
    ui.label(RichText::new("Close Splice if it is running, then click Next.").font(fonts::regular(12.5)).color(theme::TEXT_DIM));
}
