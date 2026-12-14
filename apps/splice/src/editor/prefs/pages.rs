//! The settings pages (one per sidebar category).

use crate::prefs::Prefs;
use splice_engine::Engine;
use egui::{ComboBox, RichText, Slider, Ui, Vec2};
use splice_ui::{fonts, theme};

const LABEL_W: f32 = 230.0;

/// Shown for live values while no project is open.
const NO_PROJECT: &str = "Shown while a project is open";

/// Page `page`; `engine` is the playback engine while a project is open.
pub fn show(p: &mut Prefs, engine: Option<&Engine>, ui: &mut Ui, page: usize) {
    match page {
        0 => {
            group(ui, "PROJECTS");
            row(ui, "Open projects maximized", "The editor fills the screen when a project opens.", |ui| {
                ui.checkbox(&mut p.open_maximized, "");
            });
            row(ui, "Auto-save", "Keeps a recovery copy of unsaved changes in the project's Backups folder.", |ui| {
                let label = |m: u32| if m == 0 { "Off".to_string() } else { format!("Every {m} min") };
                ComboBox::from_id_salt("autosave").selected_text(label(p.autosave_minutes)).show_ui(ui, |ui| {
                    for m in [0, 1, 2, 5, 10, 15, 30] {
                        ui.selectable_value(&mut p.autosave_minutes, m, label(m));
                    }
                });
            });
        }
        1 => {
            group(ui, "SIZE");
            row(ui, "Interface size", "Scales all text, buttons and panels.", |ui| {
                ComboBox::from_id_salt("ui-scale").selected_text(format!("{:.0} %", p.ui_scale * 100.0)).show_ui(ui, |ui| {
                    for s in [0.8, 0.9, 1.0, 1.1, 1.25, 1.4, 1.5] {
                        ui.selectable_value(&mut p.ui_scale, s, format!("{:.0} %", s * 100.0));
                    }
                });
            });
            row(ui, "Track header width", "Width of the track names and controls left of the timeline.", |ui| {
                ui.add(Slider::new(&mut p.header_width, 150.0..=340.0).suffix(" px").fixed_decimals(0));
            });
            group(ui, "GRAPHICS");
            row(ui, "Graphics engine", "Toolkit that draws Splice. Takes effect after a restart.", |ui| {
                ComboBox::from_id_salt("graphics").selected_text(p.graphics.label()).show_ui(ui, |ui| {
                    for g in crate::prefs::Graphics::ALL {
                        ui.selectable_value(&mut p.graphics, g, g.label());
                    }
                });
            });
            group(ui, "STATUS BAR");
            row(ui, "Show output info", "Master format and audio output, bottom right.", |ui| {
                ui.checkbox(&mut p.status_info, "");
            });
        }
        2 => {
            group(ui, "TRACK HEIGHT");
            row(ui, "Video tracks", "", |ui| {
                ui.add(Slider::new(&mut p.video_track_h, 36.0..=160.0).suffix(" px").fixed_decimals(0));
            });
            row(ui, "Audio tracks", "", |ui| {
                ui.add(Slider::new(&mut p.audio_track_h, 36.0..=160.0).suffix(" px").fixed_decimals(0));
            });
            row(ui, "Surround tracks", "", |ui| {
                ui.add(Slider::new(&mut p.surround_track_h, 48.0..=200.0).suffix(" px").fixed_decimals(0));
            });
            group(ui, "CLIPS");
            row(ui, "Thumbnails on video clips", "", |ui| {
                ui.checkbox(&mut p.thumbnails, "");
            });
            row(ui, "Waveforms on audio clips", "", |ui| {
                ui.checkbox(&mut p.waveforms, "");
            });
            group(ui, "EDITING");
            row(ui, "Snapping (N)", "Clips snap to cuts, markers and the playhead.", |ui| {
                ui.checkbox(&mut p.snapping, "");
            });
            row(ui, "Follow the playhead", "The timeline scrolls along during playback.", |ui| {
                ui.checkbox(&mut p.follow_playhead, "");
            });
            row(ui, "Buffer line under the ruler", "Green: ready to play. Red: still decoding.", |ui| {
                ui.checkbox(&mut p.cache_line, "");
            });
        }
        3 => {
            group(ui, "MOVING PICTURES");
            row(ui, "Snap when moving a picture", "Pictures snap to the centre lines and the frame edges. Hold Alt to move freely.", |ui| {
                ui.checkbox(&mut p.viewer_snap, "");
            });
            group(ui, "GUIDES");
            row(ui, "Safe area guides", "Action safe (93 %) and title safe (90 %) frames in the program viewer.", |ui| {
                ui.checkbox(&mut p.safe_areas, "");
            });
        }
        4 => playback(p, engine, ui),
        _ => audio(p, engine, ui),
    }
}

fn playback(p: &mut Prefs, engine: Option<&Engine>, ui: &mut Ui) {
    group(ui, "MEMORY");
    row(ui, "RAM for decoded frames", "More RAM keeps more frames ready, so jumping around needs less decoding.", |ui| {
        // Common sizes, at most 80 % of the installed RAM.
        let stops = crate::ram::stops();
        let mut i = crate::ram::nearest(&stops, p.cache_gb);
        let label = |v: f64, _: std::ops::RangeInclusive<usize>| crate::ram::label(stops[(v as usize).min(stops.len() - 1)]);
        if ui.add(Slider::new(&mut i, 0..=stops.len() - 1).custom_formatter(label).custom_parser(|_| None)).changed() {
            p.cache_gb = stops[i];
        }
    });
    row(ui, "Decode ahead", "How far ahead of the playhead frames are prepared.", |ui| {
        ui.add(Slider::new(&mut p.lookahead_secs, 1.0..=15.0).suffix(" s").fixed_decimals(0));
    });
    let in_use = match engine {
        Some(e) => {
            let stats = e.cache_stats();
            format!("{:.2} GB · {} frames", stats.bytes as f32 / (1u64 << 30) as f32, stats.frames)
        }
        None => NO_PROJECT.into(),
    };
    row(ui, "In use", "", |ui| {
        ui.label(in_use);
    });
    group(ui, "QUALITY");
    row(ui, "Preview resolution", "Applies the next time a project is opened. Export always uses full quality.", |ui| {
        ComboBox::from_id_salt("preview-res").selected_text(format!("{}p", p.preview_height)).show_ui(ui, |ui| {
            for h in [360, 540, 720, 1080] {
                ui.selectable_value(&mut p.preview_height, h, format!("{h}p"));
            }
        });
    });
    row(ui, "Decoder threads", "Applies the next time a project is opened.", |ui| {
        let label = |n: u32| if n == 0 { "Automatic".to_string() } else { n.to_string() };
        ComboBox::from_id_salt("threads").selected_text(label(p.decode_threads)).show_ui(ui, |ui| {
            for n in [0, 2, 3, 4, 6, 8, 12] {
                ui.selectable_value(&mut p.decode_threads, n, label(n));
            }
        });
    });
}

fn audio(p: &mut Prefs, engine: Option<&Engine>, ui: &mut Ui) {
    group(ui, "SCRUBBING");
    row(ui, "Play audio while scrubbing", "You hear the sound while you drag the playhead.", |ui| {
        ui.checkbox(&mut p.scrub_audio, "");
    });
    group(ui, "OUTPUT");
    let (device, format) = match engine {
        Some(e) => {
            let s = e.audio_status().clone();
            let format = if s.null_device { "No output".to_string() } else { format!("{} channels · {} kHz", s.channels, s.rate / 1000) };
            (s.device, format)
        }
        None => (NO_PROJECT.into(), NO_PROJECT.into()),
    };
    row(ui, "Device", "", |ui| {
        ui.add(egui::Label::new(&device).truncate());
    });
    row(ui, "Format", "", |ui| {
        ui.label(format);
    });
}

/// Puts one page back to the defaults.
pub fn reset(p: &mut Prefs, page: usize) {
    let d = Prefs::default();
    match page {
        0 => (p.open_maximized, p.autosave_minutes) = (d.open_maximized, d.autosave_minutes),
        1 => (p.ui_scale, p.header_width, p.status_info) = (d.ui_scale, d.header_width, d.status_info),
        2 => {
            (p.video_track_h, p.audio_track_h, p.surround_track_h) = (d.video_track_h, d.audio_track_h, d.surround_track_h);
            (p.thumbnails, p.waveforms, p.snapping, p.follow_playhead, p.cache_line) = (d.thumbnails, d.waveforms, d.snapping, d.follow_playhead, d.cache_line);
        }
        3 => (p.viewer_snap, p.safe_areas) = (d.viewer_snap, d.safe_areas),
        4 => (p.cache_gb, p.lookahead_secs, p.preview_height, p.decode_threads) = (d.cache_gb, d.lookahead_secs, d.preview_height, d.decode_threads),
        5 => p.scrub_audio = d.scrub_audio,
        _ => {}
    }
}

fn group(ui: &mut Ui, title: &str) {
    ui.add_space(6.0);
    ui.label(RichText::new(title).font(fonts::semibold(10.5)).color(theme::TEXT_FAINT));
    ui.separator();
    ui.add_space(2.0);
}

fn row(ui: &mut Ui, label: &str, hint: &str, add: impl FnOnce(&mut Ui)) {
    ui.horizontal(|ui| {
        ui.allocate_ui_with_layout(Vec2::new(LABEL_W, 22.0), egui::Layout::left_to_right(egui::Align::Center), |ui| {
            ui.set_min_width(LABEL_W);
            ui.add(egui::Label::new(RichText::new(label).font(fonts::regular(12.5)).color(theme::TEXT)).truncate());
        });
        add(ui);
    });
    if !hint.is_empty() {
        ui.label(RichText::new(hint).font(fonts::regular(11.0)).color(theme::TEXT_DIM));
    }
    ui.add_space(8.0);
}
