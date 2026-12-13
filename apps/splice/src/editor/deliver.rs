//! Deliver page: render the timeline to a file.

use super::export::{self, ExportSettings};
use super::render::{self, ExportJob};
use super::Editor;
use egui::{Align2, CornerRadius, Frame, Panel, Slider, Ui, Vec2};
use splice_core::Project;
use splice_ui::widgets::prop_row;
use splice_ui::{fonts, icons, theme};

pub struct DeliverState {
    pub settings: ExportSettings,
    pub job: Option<ExportJob>,
}

impl DeliverState {
    pub fn new(p: &Project) -> Self {
        Self { settings: ExportSettings::for_project(p), job: None }
    }
}

pub fn page(e: &mut Editor, ui: &mut Ui) {
    egui::CentralPanel::default().frame(Frame::NONE.fill(theme::LINE)).show(ui, |ui| {
        Panel::left("render-settings").resizable(false).exact_size(400.0).frame(super::panel_frame()).show(ui, |ui| settings(e, ui));
        Panel::bottom("render-timeline").resizable(true).default_size(ui.available_height() * 0.42).frame(super::panel_frame()).show(ui, |ui| super::timeline::show(e, ui));
        egui::CentralPanel::default().frame(super::panel_frame()).show(ui, |ui| super::viewer::show_single(e, ui, false));
    });
}

fn settings(e: &mut Editor, ui: &mut Ui) {
    // egui panels remember the size their content used: claim the whole panel.
    ui.expand_to_include_rect(ui.max_rect());
    let full = ui.max_rect();
    let header = egui::Rect::from_min_size(full.min, Vec2::new(full.width(), 30.0));
    ui.painter().rect_filled(header, CornerRadius::ZERO, theme::BG_HEADER);
    ui.painter().text(header.left_center() + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, format!("{}  Render Settings", icons::ROCKET), fonts::semibold(12.0), theme::TEXT);
    ui.add_space(36.0);
    let s = &mut e.deliver.settings;
    ui.horizontal_wrapped(|ui| {
        ui.add_space(10.0);
        for (i, preset) in export::PRESETS.iter().enumerate() {
            let on = s.preset == i;
            let b = egui::Button::new(egui::RichText::new(preset.name).font(fonts::regular(11.5)).color(if on { egui::Color32::BLACK } else { theme::TEXT }))
                .fill(if on { theme::ACCENT } else { theme::BG_WIDGET })
                .min_size(Vec2::new(86.0, 46.0));
            if ui.add(b).clicked() {
                s.apply_preset(i);
            }
        }
    });
    ui.add_space(10.0);
    prop_row(ui, "File name", |ui| {
        ui.add(egui::TextEdit::singleline(&mut s.file_name).desired_width(200.0));
    });
    prop_row(ui, "Location", |ui| {
        ui.label(egui::RichText::new(super::media_pool::elide(&s.folder.display().to_string(), 26)).color(theme::TEXT_DIM));
        if ui.button("Browse").clicked() {
            if let Some(d) = rfd::FileDialog::new().set_directory(&s.folder).pick_folder() {
                s.folder = d;
            }
        }
    });
    prop_row(ui, "Format", |ui| {
        ui.label(format!("{} · {}", s.audio_codec_for_layout().1.to_uppercase(), super::encoders::effective(&s.video_codec)));
    });
    prop_row(ui, "Resolution", |ui| {
        ui.label(format!("{} × {}", s.width, s.height));
    });
    prop_row(ui, "Quality", |ui| {
        ui.add(Slider::new(&mut s.crf, 14..=32).text("CRF").integer());
    });
    let mut pick = None;
    prop_row(ui, "Audio", |ui| {
        let current = s.audio_layout;
        let text = format!("{}  ·  {}", crate::layouts::display_name(current), current.badge());
        egui::ComboBox::from_id_salt("render-audio").selected_text(text).show_ui(ui, |ui| {
            pick = crate::layouts::menu(ui, Some(current));
        });
    });
    prop_row(ui, "Audio codec", |ui| {
        let (codec, _) = s.audio_codec_for_layout();
        ui.label(format!("{codec} · {} ch", s.audio_layout.channels()));
    });
    match pick {
        Some(crate::layouts::Pick::Layout(l)) => s.audio_layout = l,
        Some(crate::layouts::Pick::Custom) => {
            let start = s.audio_layout;
            e.designer.open(crate::layouts::Target::Export, start);
        }
        None => {}
    }
    ui.add_space(14.0);
    ui.horizontal(|ui| {
        ui.add_space(10.0);
        let busy = e.deliver.job.as_ref().is_some_and(|j| !j.finished());
        if busy {
            let b = egui::Button::new(egui::RichText::new(format!("{}  Cancel Render", icons::CLOSE)).font(fonts::semibold(13.0))).min_size(Vec2::new(ui.available_width() - 10.0, 36.0));
            if ui.add(b).clicked() {
                if let Some(job) = &e.deliver.job {
                    job.cancel();
                }
            }
            return;
        }
        let label = format!("{}  Render", icons::ROCKET);
        let b = egui::Button::new(egui::RichText::new(label).font(fonts::semibold(13.0)).color(egui::Color32::BLACK)).fill(theme::ACCENT).min_size(Vec2::new(ui.available_width() - 10.0, 36.0));
        if ui.add(b).clicked() {
            match render::start(&e.project, &e.deliver.settings) {
                Ok(job) => e.deliver.job = Some(job),
                Err(err) => e.toast(err),
            }
        }
    });
    ui.add_space(10.0);
    if let Some(job) = &e.deliver.job {
        let (progress, status) = job.progress();
        ui.horizontal(|ui| {
            ui.add_space(10.0);
            ui.add(egui::ProgressBar::new(progress).desired_width(ui.available_width() - 10.0).text(status).fill(theme::ACCENT));
        });
    }
    ui.add_space(10.0);
    ui.horizontal_wrapped(|ui| {
        ui.add_space(10.0);
        ui.label(
            egui::RichText::new(format!("Output file: {}", e.deliver.settings.output_path().display()))
                .font(fonts::regular(10.5))
                .color(theme::TEXT_FAINT),
        );
    });
}
