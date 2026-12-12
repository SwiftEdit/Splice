//! Window chrome: borderless window with brand sidebar, step list, custom
//! title bar (drag, minimise, close) and the Back / Next button bar.

use crate::app::{Installer, Step, STEPS};
use egui::{Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, Vec2};
use splice_ui::{brand, fonts, icons, theme};

pub fn show(app: &mut Installer, ui: &mut egui::Ui) {
    let full = ui.max_rect();
    let p = ui.painter().clone();
    p.rect_filled(full, CornerRadius::ZERO, theme::BG_PANEL);
    let side = Rect::from_min_size(full.min, Vec2::new(250.0, full.height()));
    sidebar(app, ui, side);
    let title = Rect::from_min_max(Pos2::new(side.right(), full.top()), Pos2::new(full.right(), full.top() + 40.0));
    title_bar(ui, title);
    let bar = Rect::from_min_max(Pos2::new(side.right(), full.bottom() - 68.0), full.max);
    p.line_segment([bar.left_top(), bar.right_top()], Stroke::new(1.0, theme::LINE));
    let content = Rect::from_min_max(Pos2::new(side.right() + 40.0, title.bottom() + 6.0), Pos2::new(full.right() - 40.0, bar.top() - 16.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(content), |ui| crate::steps::content(app, ui));
    ui.scope_builder(egui::UiBuilder::new().max_rect(bar.shrink2(Vec2::new(40.0, 16.0))), |ui| buttons(app, ui));
}

fn sidebar(app: &Installer, ui: &mut egui::Ui, r: Rect) {
    let p = ui.painter();
    p.rect_filled(r, CornerRadius::ZERO, theme::BG_DEEP);
    p.line_segment([r.right_top(), r.right_bottom()], Stroke::new(1.0, theme::LINE));
    let logo = brand::logo_texture(ui.ctx());
    let lr = Rect::from_min_size(r.min + Vec2::new(30.0, 36.0), Vec2::splat(58.0));
    p.image(logo.id(), lr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    brand::paint_wordmark(p, Pos2::new(lr.right() + 14.0, lr.center().y + 6.0), 28.0);
    p.text(r.left_top() + Vec2::new(30.0, 118.0), Align2::LEFT_TOP, "SETUP", fonts::semibold(10.5), theme::TEXT_FAINT);
    let current = app.index();
    for (i, (_, label)) in STEPS.iter().enumerate() {
        let y = r.top() + 152.0 + i as f32 * 42.0;
        let c = Pos2::new(r.left() + 42.0, y);
        let (fill, text, glyph) = if i < current {
            (theme::ACCENT, Color32::BLACK, icons::CHECK.to_string())
        } else if i == current {
            (theme::ACCENT, Color32::BLACK, (i + 1).to_string())
        } else {
            (theme::BG_WIDGET, theme::TEXT_FAINT, (i + 1).to_string())
        };
        if i + 1 < STEPS.len() {
            let col = if i < current { theme::ACCENT } else { theme::LINE_SOFT };
            p.line_segment([c + Vec2::new(0.0, 13.0), c + Vec2::new(0.0, 29.0)], Stroke::new(2.0, col));
        }
        p.circle_filled(c, 12.0, fill);
        p.text(c, Align2::CENTER_CENTER, glyph, fonts::semibold(11.0), text);
        let lc = if i == current { theme::TEXT } else if i < current { theme::TEXT_DIM } else { theme::TEXT_FAINT };
        p.text(c + Vec2::new(26.0, 0.0), Align2::LEFT_CENTER, *label, fonts::regular(13.5), lc);
    }
    let foot = r.bottom() - 28.0;
    p.text(Pos2::new(r.left() + 30.0, foot - 16.0), Align2::LEFT_CENTER, format!("Version {}", brand::VERSION), fonts::regular(11.0), theme::TEXT_FAINT);
    p.text(Pos2::new(r.left() + 30.0, foot), Align2::LEFT_CENTER, "© 2026 SwiftEdit", fonts::regular(11.0), theme::TEXT_FAINT);
}

fn title_bar(ui: &mut egui::Ui, r: Rect) {
    let drag = ui.interact(r, egui::Id::unique("title-drag"), Sense::click_and_drag());
    if drag.drag_started() {
        ui.ctx().send_viewport_cmd(egui::ViewportCommand::StartDrag);
    }
    ui.painter().text(r.left_center() + Vec2::new(40.0, 4.0), Align2::LEFT_CENTER, "Splice Setup", fonts::regular(12.0), theme::TEXT_FAINT);
    let close = Rect::from_min_size(r.right_top() - Vec2::new(46.0, 0.0), Vec2::new(46.0, 34.0));
    let min = close.translate(Vec2::new(-46.0, 0.0));
    for (rect, glyph, cmd, hot) in [(min, icons::MINUS, egui::ViewportCommand::Minimized(true), theme::BG_HOVER), (close, icons::CLOSE, egui::ViewportCommand::Close, theme::MUTE)] {
        let resp = ui.interact(rect, egui::Id::unique(("chrome", glyph)), Sense::click());
        if resp.hovered() {
            ui.painter().rect_filled(rect, CornerRadius::ZERO, hot);
        }
        ui.painter().text(rect.center(), Align2::CENTER_CENTER, glyph, fonts::regular(15.0), theme::TEXT_DIM);
        if resp.clicked() {
            ui.ctx().send_viewport_cmd(cmd);
        }
    }
}

fn buttons(app: &mut Installer, ui: &mut egui::Ui) {
    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
        let label = match app.step {
            Step::Components => format!("{}  Install", icons::PACKAGE),
            Step::Finished => format!("{}  Finish", icons::CHECK),
            _ => format!("Next  {}", icons::CHEVRON_RIGHT),
        };
        let enabled = app.can_continue();
        let fill = if enabled { theme::ACCENT } else { theme::BG_WIDGET };
        let text = RichText::new(label).font(fonts::semibold(13.0)).color(if enabled { Color32::BLACK } else { theme::TEXT_FAINT });
        if ui.add_enabled(enabled, egui::Button::new(text).fill(fill).min_size(Vec2::new(132.0, 36.0))).clicked() {
            if app.step == Step::Finished {
                if app.choices.launch_after {
                    app.launch();
                }
                ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
            } else {
                app.next();
            }
        }
        let locked = matches!(app.step, Step::Welcome | Step::Installing | Step::Finished);
        if ui.add_enabled(!locked, egui::Button::new("Back").min_size(Vec2::new(96.0, 36.0))).clicked() {
            app.back();
        }
        if app.step != Step::Finished && ui.add_enabled(app.step != Step::Installing, egui::Button::new("Cancel").frame(false)).clicked() {
            ui.ctx().send_viewport_cmd(egui::ViewportCommand::Close);
        }
    });
}
