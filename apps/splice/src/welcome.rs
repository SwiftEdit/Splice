//! Project manager shown after the splash ("start window"): project cards,
//! Settings and the New Project dialog.

use crate::new_project::{NewProjectDialog, NewProjectSpec};
use crate::settings::AppSettings;
use egui::{Align2, Color32, CornerRadius, Pos2, Rect, RichText, Sense, Stroke, StrokeKind, Vec2};
use splice_ui::widgets::text_fit;
use splice_ui::{brand, fonts, icons, theme, window};
use std::path::PathBuf;

pub const SIZE: [f32; 2] = [1220.0, 760.0];
const TITLE_H: f32 = 34.0;

pub enum WelcomeAction {
    New(NewProjectSpec),
    Open(PathBuf),
    OpenDialog,
    Demo(PathBuf),
}

pub(crate) struct Card {
    pub name: String,
    pub sub: String,
    pub action: WelcomeAction,
}

pub struct Welcome {
    pub new_project: NewProjectDialog,
    pub demo_dir: Option<PathBuf>,
    pub boot_info: Vec<(String, String)>,
    pub settings_open: bool,
    pub settings_page: usize,
}

impl Welcome {
    pub fn new(demo_dir: Option<PathBuf>, boot_info: Vec<(String, String)>) -> Self {
        Self { new_project: NewProjectDialog::default(), demo_dir, boot_info, settings_open: false, settings_page: 0 }
    }

    /// Draws the window; Settings edits `settings.prefs` (the app saves it).
    pub fn ui(&mut self, ui: &mut egui::Ui, settings: &mut AppSettings) -> Option<WelcomeAction> {
        let mut action = self.new_project.show(ui.ctx()).map(WelcomeAction::New);
        let full = ui.max_rect();
        ui.painter().rect_filled(full, CornerRadius::ZERO, theme::BG_DEEP);
        let bar = Rect::from_min_size(full.min, Vec2::new(full.width(), TITLE_H));
        window::drag_area(ui, bar, false);
        let side = Rect::from_min_size(full.min, Vec2::new(250.0, full.height()));
        self.sidebar(ui, side);
        let main = Rect::from_min_max(Pos2::new(side.right(), full.top()), full.max);
        let cards = self.cards(settings);
        let main_inner = Rect::from_min_max(main.min + Vec2::new(36.0, TITLE_H + 8.0), main.max - Vec2::new(36.0, 30.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(main_inner), |ui| {
            action = action.take().or(self.projects(ui, &cards));
        });
        window::buttons(ui, bar.with_max_y(bar.top() + 32.0), false);
        if self.settings_open {
            crate::editor::prefs::window(ui.ctx(), &mut self.settings_open, &mut self.settings_page, &mut settings.prefs, None);
        }
        action
    }

    pub(crate) fn cards(&self, settings: &AppSettings) -> Vec<Card> {
        let mut cards = Vec::new();
        if let Some(d) = &self.demo_dir {
            cards.push(Card { name: "Splice Demo".into(), sub: "Sample project".into(), action: WelcomeAction::Demo(d.clone()) });
        }
        for r in &settings.recent {
            cards.push(Card { name: r.name.clone(), sub: format_age(r.opened), action: WelcomeAction::Open(r.path.clone()) });
        }
        cards
    }

    fn sidebar(&mut self, ui: &mut egui::Ui, rect: Rect) {
        let p = ui.painter();
        p.rect_filled(rect, CornerRadius::ZERO, theme::BG);
        p.line_segment([rect.right_top(), rect.right_bottom()], Stroke::new(1.0, theme::LINE));
        let logo = brand::logo_texture(ui.ctx());
        let lr = Rect::from_min_size(rect.min + Vec2::new(24.0, 28.0), Vec2::splat(44.0));
        p.image(logo.id(), lr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        brand::paint_wordmark(p, Pos2::new(lr.right() + 12.0, lr.center().y + 4.0), 25.0);
        // Projects (this page) and Settings (opens the Settings window).
        let items = [(icons::HOME, "Projects", true), (icons::SETTINGS, "Settings", false)];
        for (i, (icon, label, active)) in items.iter().enumerate() {
            let r = Rect::from_min_size(rect.min + Vec2::new(14.0, 104.0 + i as f32 * 36.0), Vec2::new(rect.width() - 28.0, 30.0));
            if !*active {
                let resp = ui.interact(r, ui.scope_id().with(("nav", i)), Sense::click()).on_hover_cursor(egui::CursorIcon::PointingHand);
                if resp.hovered() {
                    p.rect_filled(r, CornerRadius::same(6), theme::BG_HOVER.gamma_multiply(0.5));
                }
                if resp.clicked() {
                    self.settings_open = true;
                }
            }
            if *active {
                p.rect_filled(r, CornerRadius::same(6), theme::BG_WIDGET);
                p.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), CornerRadius::same(2), theme::ACCENT);
            }
            let c = if *active { theme::TEXT } else { theme::TEXT_DIM };
            p.text(r.left_center() + Vec2::new(14.0, 0.0), Align2::LEFT_CENTER, icon, fonts::regular(16.0), c);
            p.text(r.left_center() + Vec2::new(40.0, 0.0), Align2::LEFT_CENTER, label, fonts::regular(13.0), c);
        }
        let mut y = rect.bottom() - 24.0 - self.boot_info.len() as f32 * 18.0;
        p.text(Pos2::new(rect.left() + 24.0, y - 14.0), Align2::LEFT_CENTER, "SYSTEM", fonts::semibold(10.0), theme::TEXT_FAINT);
        for (k, v) in &self.boot_info {
            let kr = p.text(Pos2::new(rect.left() + 24.0, y + 6.0), Align2::LEFT_CENTER, k, fonts::regular(11.0), theme::TEXT_DIM);
            let room = rect.right() - 20.0 - kr.right() - 12.0;
            text_fit(p, Pos2::new(rect.right() - 20.0, y + 6.0), Align2::RIGHT_CENTER, v, fonts::regular(11.0), theme::TEXT_FAINT, room);
            y += 18.0;
        }
    }

    fn projects(&mut self, ui: &mut egui::Ui, cards: &[Card]) -> Option<WelcomeAction> {
        let mut action = None;
        ui.horizontal(|ui| {
            ui.label(RichText::new("Projects").font(fonts::semibold(24.0)).color(theme::TEXT));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                let new = egui::Button::new(RichText::new(format!("{}  New Project", icons::PLUS)).color(Color32::BLACK).font(fonts::semibold(12.5))).fill(theme::ACCENT);
                if ui.add(new).clicked() {
                    self.new_project.open = true;
                }
                if ui.button(format!("{}  Open…", icons::FOLDER_OPEN)).clicked() {
                    action = Some(WelcomeAction::OpenDialog);
                }
            });
        });
        ui.label(RichText::new("Click a project to open it.").color(theme::TEXT_DIM));
        ui.add_space(18.0);
        let card = Vec2::new(200.0, 172.0);
        let cols = ((ui.available_width() + 16.0) / (card.x + 16.0)).floor().max(1.0) as usize;
        egui::Grid::new("project-grid").spacing(Vec2::splat(16.0)).show(ui, |ui| {
            if new_card(ui, card).clicked() {
                self.new_project.open = true;
            }
            for (i, c) in cards.iter().enumerate() {
                if project_card(ui, card, &c.name, &c.sub, i).clicked() {
                    action = Some(clone_action(&c.action));
                }
                if (i + 2) % cols == 0 {
                    ui.end_row();
                }
            }
        });
        action
    }

}

pub(crate) fn clone_action(a: &WelcomeAction) -> WelcomeAction {
    match a {
        WelcomeAction::Open(p) => WelcomeAction::Open(p.clone()),
        WelcomeAction::Demo(p) => WelcomeAction::Demo(p.clone()),
        _ => WelcomeAction::OpenDialog,
    }
}

fn new_card(ui: &mut egui::Ui, size: Vec2) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    let c = if resp.hovered() { theme::ACCENT } else { theme::LINE_SOFT };
    p.rect_filled(rect, CornerRadius::same(8), if resp.hovered() { theme::BG_HEADER } else { theme::BG });
    p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, c), StrokeKind::Inside);
    p.text(rect.center() - Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, icons::PLUS, fonts::regular(30.0), c);
    p.text(rect.center() + Vec2::new(0.0, 24.0), Align2::CENTER_CENTER, "New Project", fonts::semibold(13.0), theme::TEXT);
    resp
}

fn project_card(ui: &mut egui::Ui, size: Vec2, name: &str, sub: &str, seed: usize) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let p = ui.painter();
    let hover = resp.hovered();
    p.rect_filled(rect, CornerRadius::same(8), if hover { theme::BG_HEADER } else { theme::BG });
    let thumb = Rect::from_min_size(rect.min + Vec2::splat(8.0), Vec2::new(size.x - 16.0, 112.0));
    let palette = [theme::CLIP_VIDEO, theme::ACCENT_HOT, theme::CLIP_AUDIO, theme::CLIP_SURROUND, theme::ACCENT];
    p.rect_filled(thumb, CornerRadius::same(5), theme::BG_DEEP);
    for row in 0..4 {
        let mut x = thumb.left() + 8.0 + ((seed * 13 + row * 29) % 30) as f32;
        let y = thumb.top() + 14.0 + row as f32 * 22.0;
        for k in 0..4 {
            let w = 24.0 + ((seed * 31 + row * 17 + k * 23) % 50) as f32;
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 14.0)).intersect(thumb.shrink(4.0));
            p.rect_filled(r, CornerRadius::same(2), palette[(seed + row + k) % palette.len()].linear_multiply(0.75));
            x += w + 3.0;
        }
    }
    if hover {
        p.rect_stroke(rect, CornerRadius::same(8), Stroke::new(1.0, theme::ACCENT), StrokeKind::Inside);
    }
    p.text(Pos2::new(rect.left() + 12.0, thumb.bottom() + 18.0), Align2::LEFT_CENTER, name, fonts::semibold(13.0), theme::TEXT);
    p.text(Pos2::new(rect.left() + 12.0, thumb.bottom() + 38.0), Align2::LEFT_CENTER, sub, fonts::regular(11.0), theme::TEXT_DIM);
    resp
}

fn format_age(ts: u64) -> String {
    let now = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map(|d| d.as_secs()).unwrap_or(ts);
    let d = now.saturating_sub(ts);
    match d {
        0..=59 => "Opened just now".into(),
        60..=3599 => format!("Opened {} min ago", d / 60),
        3600..=86_399 => format!("Opened {} h ago", d / 3600),
        _ => format!("Opened {} days ago", d / 86_400),
    }
}
