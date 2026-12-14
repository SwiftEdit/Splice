//! Settings window (File > Settings…): a sidebar with the categories on the
//! left, the selected category on the right. The app saves the values when
//! they change (see `SpliceApp::ui`); most apply immediately.

pub mod keys;
pub mod pages;

use super::Editor;
use crate::prefs::Prefs;
use egui::{Align2, CornerRadius, Pos2, Rect, RichText, Sense, Vec2};
use splice_ui::{fonts, icons, theme};

pub const CATEGORIES: [(&str, &str); 7] = [
    (icons::SETTINGS, "General"),
    (icons::LAYERS, "Interface"),
    (icons::TIMELINE, "Timeline"),
    (icons::MOVIE, "Viewer"),
    (icons::GAUGE, "Playback"),
    (icons::VOLUME_2, "Audio"),
    (icons::BOARD, "Keyboard"),
];

const SIZE: Vec2 = Vec2::new(820.0, 560.0);
const SIDEBAR_W: f32 = 190.0;

impl Editor {
    pub fn settings_ui(&mut self, ctx: &egui::Context) {
        if self.settings_open {
            window(ctx, &mut self.settings_open, &mut self.settings_page, &mut self.prefs, Some(&self.engine));
        }
    }
}

/// The Settings window (the caller shows it while `open`).
pub fn window(ctx: &egui::Context, open: &mut bool, page_index: &mut usize, prefs: &mut Prefs, engine: Option<&splice_engine::Engine>) {
    {
        let modal = egui::Modal::new(egui::Id::unique("settings-modal")).frame(egui::Frame::NONE.fill(theme::BG_PANEL).corner_radius(8)).show(ctx, |ui| {
            let (rect, _) = ui.allocate_exact_size(SIZE, Sense::hover());
            let side = Rect::from_min_size(rect.min, Vec2::new(SIDEBAR_W, rect.height()));
            let body = Rect::from_min_max(Pos2::new(side.right(), rect.top()), rect.max);
            sidebar(ui, side, page_index);
            let page = (*page_index).min(CATEGORIES.len() - 1);
            let inner = body.shrink2(Vec2::new(28.0, 22.0));
            let mut close = false;
            ui.scope_builder(egui::UiBuilder::new().max_rect(inner), |ui| {
                ui.horizontal(|ui| {
                    ui.label(RichText::new(CATEGORIES[page].1).font(fonts::semibold(18.0)).color(theme::TEXT));
                    ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                        close = ui.button("Close").clicked();
                        if ui.button("Reset Page").on_hover_text("Set this page back to the defaults").clicked() {
                            pages::reset(prefs, page);
                        }
                    });
                });
                ui.add_space(14.0);
                egui::ScrollArea::vertical().auto_shrink([false, false]).show(ui, |ui| match page {
                    6 => keys::show(ui),
                    _ => pages::show(prefs, engine, ui, page),
                });
            });
            if close {
                ui.close();
            }
        });
        if modal.should_close() {
            *open = false;
        }
    }
}

impl Editor {

    /// Applies preferences that change running parts (engine, scale).
    pub fn apply_prefs(&mut self, old: &Prefs) {
        let p = &self.prefs;
        if p.cache_gb != old.cache_gb {
            self.engine.set_cache_budget((p.cache_gb.max(0.25) * (1u64 << 30) as f32) as usize);
        }
        if p.lookahead_secs != old.lookahead_secs {
            self.engine.set_lookahead(p.lookahead_secs as f64);
        }
        if p.scrub_audio != old.scrub_audio {
            self.engine.set_scrub_audio(p.scrub_audio);
        }
    }

    /// Every few minutes, writes unsaved changes of a saved project to a
    /// recovery copy in its `Backups/` folder (`project.ron` stays as saved).
    pub fn autosave(&mut self) {
        let every = self.prefs.autosave_minutes;
        if every == 0 || !self.dirty || self.project.path.is_none() || self.last_autosave.elapsed().as_secs() < every as u64 * 60 {
            return;
        }
        self.last_autosave = std::time::Instant::now();
        self.write_recovery_copy();
    }
}

fn sidebar(ui: &mut egui::Ui, side: Rect, page: &mut usize) {
    let p = ui.painter();
    p.rect_filled(side, CornerRadius { nw: 8, sw: 8, ne: 0, se: 0 }, theme::BG_HEADER);
    p.text(side.left_top() + Vec2::new(20.0, 28.0), Align2::LEFT_CENTER, "Settings", fonts::semibold(15.0), theme::TEXT);
    for (i, (icon, name)) in CATEGORIES.iter().enumerate() {
        let r = Rect::from_min_size(side.left_top() + Vec2::new(10.0, 56.0 + i as f32 * 34.0), Vec2::new(side.width() - 20.0, 30.0));
        let resp = ui.interact(r, ui.scope_id().with(("settings-cat", i)), Sense::click());
        let active = *page == i;
        let p = ui.painter();
        if active || resp.hovered() {
            p.rect_filled(r, CornerRadius::same(5), if active { theme::BG_WIDGET } else { theme::BG_HOVER.linear_multiply(0.5) });
        }
        if active {
            p.rect_filled(Rect::from_min_size(r.min + Vec2::new(0.0, 7.0), Vec2::new(3.0, 16.0)), CornerRadius::same(1), theme::ACCENT);
        }
        let c = if active { theme::TEXT } else { theme::TEXT_DIM };
        p.text(r.left_center() + Vec2::new(14.0, 0.0), Align2::LEFT_CENTER, icon, fonts::regular(14.0), if active { theme::ACCENT } else { c });
        p.text(r.left_center() + Vec2::new(38.0, 0.0), Align2::LEFT_CENTER, name, fonts::regular(13.0), c);
        if resp.clicked() {
            *page = i;
        }
        if resp.hovered() {
            ui.ctx().set_cursor_icon(egui::CursorIcon::PointingHand);
        }
    }
}
