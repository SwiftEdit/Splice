use crate::app::Installer;
use crate::components::{mb, Part};
use egui::{Align2, CornerRadius, RichText, Sense, Stroke, StrokeKind, Vec2};
use splice_ui::{fonts, icons, theme};

pub fn show(app: &mut Installer, ui: &mut egui::Ui) {
    super::title(ui, "Components", "The editor is always installed; the rest is optional.");
    let size = |part: Part| app.payload.as_ref().map(|p| p.size_of(|e| Part::of(e) == part)).unwrap_or(0);
    let (editor, ffmpeg, demo) = (size(Part::Editor), size(Part::Ffmpeg), size(Part::Demo));
    let has = |n: u64| n > 0;
    let c = &mut app.choices;
    row(ui, &mut true, false, icons::MOVIE, "Splice editor", "The application itself (required)", mb(editor));
    row(ui, &mut c.ffmpeg, has(ffmpeg), icons::CPU, "FFmpeg media engine", "Needed to open and render media – skip only if FFmpeg is installed system-wide", if has(ffmpeg) { mb(ffmpeg) } else { "uses system FFmpeg".into() });
    row(ui, &mut c.demo, has(demo), icons::SPARKLES, "Demo project media", "Clips for the “Splice Demo” project on the start screen", if has(demo) { mb(demo) } else { "not in package".into() });
    ui.add_space(10.0);
    ui.label(RichText::new("SHORTCUTS & INTEGRATION").font(fonts::semibold(10.5)).color(theme::TEXT_FAINT));
    ui.add_space(4.0);
    ui.checkbox(&mut c.desktop_shortcut, "Create a desktop shortcut");
    ui.checkbox(&mut c.menu_entry, if cfg!(windows) { "Add to the Start menu" } else { "Add to the application menu" });
    ui.checkbox(&mut c.associate, "Open .splice project files with Splice");
}

fn row(ui: &mut egui::Ui, on: &mut bool, enabled: bool, icon: &str, name: &str, desc: &str, size: String) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 52.0), Sense::click());
    let r = r.shrink2(Vec2::new(0.0, 3.0));
    if resp.clicked() && enabled {
        *on = !*on;
    }
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::same(8), if resp.hovered() && enabled { theme::BG_HOVER } else { theme::BG_HEADER });
    let bx = egui::Rect::from_center_size(r.left_center() + Vec2::new(20.0, 0.0), Vec2::splat(18.0));
    p.rect_filled(bx, CornerRadius::same(4), if *on { theme::ACCENT } else { theme::BG_DEEP });
    p.rect_stroke(bx, CornerRadius::same(4), Stroke::new(1.0, theme::LINE_SOFT), StrokeKind::Inside);
    if *on {
        p.text(bx.center(), Align2::CENTER_CENTER, icons::CHECK, fonts::semibold(12.0), egui::Color32::BLACK);
    }
    p.text(r.left_center() + Vec2::new(44.0, 0.0), Align2::LEFT_CENTER, icon, fonts::regular(17.0), theme::ACCENT);
    p.text(r.left_center() + Vec2::new(72.0, -8.0), Align2::LEFT_CENTER, name, fonts::semibold(13.0), if enabled { theme::TEXT } else { theme::TEXT_DIM });
    p.text(r.left_center() + Vec2::new(72.0, 10.0), Align2::LEFT_CENTER, desc, fonts::regular(11.5), theme::TEXT_FAINT);
    p.text(r.right_center() - Vec2::new(14.0, 0.0), Align2::RIGHT_CENTER, size, fonts::mono(11.0), theme::TEXT_DIM);
}
