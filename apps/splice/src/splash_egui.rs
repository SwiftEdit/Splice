//! Draws the splash with egui (`crate::splash` holds the state).

use crate::splash::{layout, Splash};
use egui::{Align2, Color32, ColorImage, Pos2, Rect, TextureHandle, TextureOptions, Vec2};
use splice_ui::{brand, fonts, theme, tunnel};

fn atmosphere(ctx: &egui::Context, s: &Splash) -> TextureHandle {
    let id = egui::Id::unique("splash-atmosphere");
    if let Some(t) = ctx.data(|d| d.get_temp::<TextureHandle>(id)) {
        return t;
    }
    let l = &s.atmosphere;
    let img = ColorImage::from_rgba_unmultiplied([l.width as usize, l.height as usize], &l.rgba);
    let t = ctx.load_texture("splash-atmosphere", img, TextureOptions::LINEAR);
    ctx.data_mut(|d| d.insert_temp(id, t.clone()));
    t
}

pub fn ui(s: &Splash, ui: &mut egui::Ui) {
    let rect = ui.max_rect();
    let p = ui.painter();
    tunnel::egui_paint::paint(p, rect, &s.shapes());
    let full = Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0));
    p.image(atmosphere(ui.ctx(), s).id(), rect, full, Color32::WHITE);
    let l = layout(rect.width(), rect.height());
    let at = |x: f32, y: f32| rect.min + Vec2::new(x, y);
    let mark = Rect::from_min_size(at(l.mark[0], l.mark[1]), Vec2::new(l.mark[2], l.mark[3]));
    p.image(brand::logo_texture(ui.ctx()).id(), mark, full, Color32::WHITE);
    p.text(at(l.name_x, l.top_y), Align2::LEFT_CENTER, "Splice", fonts::semibold(16.0 * crate::splash::UNIT), theme::TEXT);
    p.text(at(l.right_x, l.top_y), Align2::RIGHT_CENTER, s.timecode(), fonts::mono(12.0 * crate::splash::UNIT), theme::TEXT_DIM);
    let small = fonts::regular(12.0 * crate::splash::UNIT);
    p.text(at(l.bar[0], l.status_y), Align2::LEFT_CENTER, s.status(), small.clone(), theme::TEXT_DIM);
    p.text(at(l.right_x, l.status_y), Align2::RIGHT_CENTER, format!("v{}", brand::VERSION), small, theme::TEXT_FAINT);
    let bar = Rect::from_min_size(at(l.bar[0], l.bar[1]), Vec2::new(l.bar[2], l.bar[3]));
    p.rect_filled(bar, 0.0, theme::TEXT.gamma_multiply(0.08));
    let mut fill = bar;
    fill.set_width(bar.width() * s.shown().clamp(0.0, 1.0));
    p.rect_filled(fill, 0.0, theme::ACCENT);
    // Drag the borderless window from anywhere.
    let resp = ui.interact(rect, ui.scope_id().with("splash-drag"), egui::Sense::drag());
    if resp.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    ui.ctx().request_repaint();
}
