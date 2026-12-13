use crate::app::Installer;
use egui::{Align2, Pos2, Rect, RichText, Vec2};
use splice_ui::{brand, fonts, icons, theme};

pub fn show(app: &mut Installer, ui: &mut egui::Ui) {
    ui.add_space(30.0);
    let (r, _) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 120.0), egui::Sense::hover());
    let logo = brand::logo_texture(ui.ctx());
    let lr = Rect::from_center_size(r.center(), Vec2::splat(112.0));
    ui.painter().image(logo.id(), lr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), egui::Color32::WHITE);
    let badge = Rect::from_center_size(lr.right_bottom() - Vec2::new(10.0, 10.0), Vec2::splat(30.0));
    ui.painter().circle_filled(badge.center(), 15.0, theme::BG_PANEL);
    ui.painter().text(badge.center(), Align2::CENTER_CENTER, icons::CIRCLE_CHECK, fonts::regular(26.0), theme::METER_LOW);
    ui.add_space(18.0);
    ui.vertical_centered(|ui| {
        let (title, verb) = if app.is_update() { ("Splice is up to date", "Updated to") } else { ("Splice is ready", "Installed") };
        ui.label(RichText::new(title).font(fonts::semibold(26.0)).color(theme::TEXT));
        ui.add_space(4.0);
        ui.label(RichText::new(format!("{verb} version {} in {}", brand::version_label(), app.dir.display())).color(theme::TEXT_DIM));
        ui.add_space(22.0);
        ui.checkbox(&mut app.choices.launch_after, RichText::new("Launch Splice now").color(theme::TEXT));
    });
}
