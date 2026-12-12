//! Drawing of the "New Project" dialog.

use super::formats::{ratio_label, ASPECTS, RATES};
use super::{NewProjectDialog, NewProjectSpec};
use crate::layouts::{self, Pick, Target};
use egui::{Align2, Color32, CornerRadius, RichText, Sense, Stroke, StrokeKind, Ui, Vec2};
use splice_ui::{fonts, icons, theme};

impl NewProjectDialog {
    /// Shows the dialog; returns the spec when "Create Project" is pressed.
    pub fn show(&mut self, ctx: &egui::Context) -> Option<NewProjectSpec> {
        if !self.open {
            return None;
        }
        if let Some((target, l)) = self.designer.show(ctx) {
            match target {
                Target::NewTrack => self.audio_layout = l,
                _ => self.master = l,
            }
        }
        let mut result = None;
        let frame = egui::Frame::new().fill(theme::BG_PANEL).corner_radius(10).inner_margin(22).stroke((1.0, theme::LINE));
        let modal = egui::Modal::new(egui::Id::unique("new-project")).frame(frame).show(ctx, |ui| {
            ui.set_width(700.0);
            ui.label(RichText::new("New Project").font(fonts::semibold(20.0)).color(theme::TEXT));
            ui.label(RichText::new("Resolution and frame rate are fixed per project. The audio master bus can be changed later.").color(theme::TEXT_FAINT));
            ui.add_space(14.0);
            heading(ui, "PROJECT NAME");
            ui.add(egui::TextEdit::singleline(&mut self.name).desired_width(f32::INFINITY).margin(Vec2::new(8.0, 6.0)));
            self.format_section(ui);
            self.rate_section(ui);
            self.audio_section(ui);
            ui.add_space(14.0);
            summary(ui, &self.spec());
            ui.add_space(14.0);
            ui.horizontal(|ui| {
                ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                    let create = egui::Button::new(RichText::new(format!("{}  Create Project", icons::PLUS)).font(fonts::semibold(13.5)).color(Color32::BLACK))
                        .fill(theme::ACCENT)
                        .min_size(Vec2::new(170.0, 34.0));
                    if ui.add(create).clicked() {
                        result = Some(self.spec());
                    }
                    if ui.add(egui::Button::new("Cancel").min_size(Vec2::new(90.0, 34.0))).clicked() {
                        self.open = false;
                    }
                });
            });
        });
        if result.is_some() || (modal.should_close() && self.designer.open.is_none()) {
            self.open = false;
        }
        result
    }

    fn format_section(&mut self, ui: &mut Ui) {
        heading(ui, "FORMAT");
        ui.horizontal(|ui| {
            for (i, a) in ASPECTS.iter().enumerate() {
                if aspect_tile(ui, a.label, a.ratio, self.aspect == i).on_hover_text(a.hint).clicked() {
                    self.aspect = i;
                    self.size = Some(a.sizes.len().saturating_sub(1).min(1));
                }
            }
        });
        ui.label(RichText::new(ASPECTS[self.aspect].hint).small().color(theme::TEXT_FAINT));
        heading(ui, "RESOLUTION");
        ui.horizontal_wrapped(|ui| {
            for (i, (label, w, h)) in ASPECTS[self.aspect].sizes.iter().enumerate() {
                if chip(ui, label, self.size == Some(i)).on_hover_text(format!("{w} × {h}")).clicked() {
                    self.size = Some(i);
                }
            }
            if chip(ui, "Custom", self.size.is_none()).clicked() {
                self.custom = self.frame_size();
                self.size = None;
            }
            if self.size.is_none() {
                ui.add(egui::DragValue::new(&mut self.custom.0).range(16..=16384).suffix(" px"));
                ui.label("×");
                ui.add(egui::DragValue::new(&mut self.custom.1).range(16..=16384).suffix(" px"));
            }
        });
    }

    fn rate_section(&mut self, ui: &mut Ui) {
        heading(ui, "FRAME RATE");
        ui.horizontal_wrapped(|ui| {
            for (i, (label, _, _)) in RATES.iter().enumerate() {
                if chip(ui, label, self.rate == i).clicked() {
                    self.rate = i;
                }
            }
            ui.label(RichText::new("fps").color(theme::TEXT_FAINT));
        });
    }

    fn audio_section(&mut self, ui: &mut Ui) {
        heading(ui, "AUDIO");
        egui::Grid::new("np-audio").num_columns(2).spacing(Vec2::new(14.0, 8.0)).show(ui, |ui| {
            ui.label(RichText::new("Master bus").color(theme::TEXT_DIM));
            ui.horizontal(|ui| {
                let text = format!("{}  ·  {}", layouts::display_name(self.master), self.master.badge());
                let mut pick = None;
                egui::ComboBox::from_id_salt("np-master").width(220.0).selected_text(text).show_ui(ui, |ui| pick = layouts::menu(ui, Some(self.master)));
                match pick {
                    Some(Pick::Layout(l)) => self.master = l,
                    Some(Pick::Custom) => self.designer.open(Target::Master, self.master),
                    None => {}
                }
                if ui.button(format!("{}  Speakers…", icons::SPEAKERPHONE)).clicked() {
                    self.designer.open(Target::Master, self.master);
                }
            });
            ui.end_row();
            ui.label(RichText::new("Starting tracks").color(theme::TEXT_DIM));
            ui.horizontal(|ui| {
                ui.add(egui::DragValue::new(&mut self.video_tracks).range(1..=8).suffix(" video"));
                ui.add(egui::DragValue::new(&mut self.audio_tracks).range(0..=16).suffix(" audio"));
                let mut pick = None;
                let text = format!("{} each", self.audio_layout.badge());
                egui::ComboBox::from_id_salt("np-track-format").width(96.0).selected_text(text).show_ui(ui, |ui| pick = layouts::menu(ui, Some(self.audio_layout)));
                match pick {
                    Some(Pick::Layout(l)) => self.audio_layout = l,
                    Some(Pick::Custom) => self.designer.open(Target::NewTrack, self.audio_layout),
                    None => {}
                }
            });
            ui.end_row();
            ui.label(RichText::new("Sample rate").color(theme::TEXT_DIM));
            ui.label(RichText::new("48 kHz · 32-bit float mix").color(theme::TEXT));
            ui.end_row();
        });
    }
}

fn heading(ui: &mut Ui, text: &str) {
    ui.add_space(12.0);
    ui.label(RichText::new(text).font(fonts::semibold(10.5)).color(theme::TEXT_FAINT));
    ui.add_space(2.0);
}

fn chip(ui: &mut Ui, text: &str, on: bool) -> egui::Response {
    let t = RichText::new(text).color(if on { Color32::BLACK } else { theme::TEXT });
    ui.add(egui::Button::new(t).fill(if on { theme::ACCENT } else { theme::BG_WIDGET }).min_size(Vec2::new(0.0, 26.0)))
}

/// Tile with a rectangle in the frame's proportions.
fn aspect_tile(ui: &mut Ui, label: &str, ratio: f32, on: bool) -> egui::Response {
    let (rect, resp) = ui.allocate_exact_size(Vec2::new(90.0, 76.0), Sense::click());
    let p = ui.painter();
    let bg = if on { theme::BG_HOVER } else if resp.hovered() { theme::BG_HEADER } else { theme::BG_DEEP };
    p.rect_filled(rect, CornerRadius::same(7), bg);
    if on {
        p.rect_stroke(rect, CornerRadius::same(7), Stroke::new(1.5, theme::ACCENT), StrokeKind::Inside);
    }
    let max = Vec2::new(46.0, 34.0);
    let size = if ratio >= max.x / max.y { Vec2::new(max.x, max.x / ratio) } else { Vec2::new(max.y * ratio, max.y) };
    let shape = egui::Rect::from_center_size(rect.center() - Vec2::new(0.0, 9.0), size);
    p.rect_stroke(shape, CornerRadius::same(2), Stroke::new(1.5, if on { theme::ACCENT } else { theme::TEXT_DIM }), StrokeKind::Inside);
    p.text(rect.center_bottom() - Vec2::new(0.0, 13.0), Align2::CENTER_CENTER, label, fonts::semibold(12.0), if on { theme::TEXT } else { theme::TEXT_DIM });
    resp
}

/// One-line text summary of the project that will be created.
fn summary(ui: &mut Ui, s: &NewProjectSpec) {
    let audio = if s.audio_tracks == 0 { String::new() } else { format!(" ({})", s.audio_layout.badge()) };
    let text = format!(
        "{} × {}  ·  {}  ·  {} fps  ·  {} master ({} ch)  ·  48 kHz  ·  {} video / {} audio tracks{}",
        s.width,
        s.height,
        ratio_label(s.width, s.height),
        s.rate.label(),
        layouts::display_name(s.master),
        s.master.channels(),
        s.video_tracks,
        s.audio_tracks,
        audio
    );
    egui::Frame::new().fill(theme::BG_DEEP).corner_radius(6).inner_margin(10).show(ui, |ui| {
        ui.set_width(ui.available_width());
        ui.label(RichText::new(text).font(fonts::mono(11.0)).color(theme::TEXT_DIM));
    });
}
