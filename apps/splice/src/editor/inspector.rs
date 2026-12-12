//! Inspector: properties of the selected clip, or timeline/cache settings.

use super::{surround_pad, Editor, InspectorTab};
use egui::{Align2, CornerRadius, Rect, Slider, Ui, Vec2};
use splice_core::{ChannelLayout, Timecode, TrackKind};
use splice_ui::widgets::{prop_row, section_header, text_fit};
use splice_ui::{fonts, icons, theme};

/// Panel header with title on the left and the subject on the right; returns
/// the body rect below it.
fn header(ui: &mut Ui, title: &str, subject: &str) -> Rect {
    // egui panels remember the size their content used: claim the whole panel.
    ui.expand_to_include_rect(ui.max_rect());
    let full = ui.max_rect();
    let header = Rect::from_min_size(full.min, Vec2::new(full.width(), 30.0));
    let p = ui.painter();
    p.rect_filled(header, CornerRadius::ZERO, theme::BG_HEADER);
    let left = p.text(header.left_center() + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, format!("{}  {title}", icons::ADJUST), fonts::semibold(12.0), theme::TEXT);
    let room = header.right() - left.right() - 26.0;
    text_fit(p, header.right_center() - Vec2::new(10.0, 0.0), Align2::RIGHT_CENTER, subject, fonts::regular(11.0), theme::TEXT_DIM, room);
    Rect::from_min_max(header.left_bottom() + Vec2::new(0.0, 1.0), full.max)
}

/// Media page: file details of the clip shown in the viewer.
pub fn show_media(e: &mut Editor, ui: &mut Ui) {
    let media = e.source.media.or_else(|| e.selection.first().and_then(|id| e.project.timeline.clip(*id)).map(|c| c.media));
    let name = media.and_then(|m| e.project.media(m)).map(|m| m.name.clone()).unwrap_or_default();
    let body = header(ui, "File Info", &name);
    ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| match media {
        Some(m) => {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| file_tab(e, ui, m));
        }
        None => {
            ui.add_space(20.0);
            ui.vertical_centered(|ui| ui.label(egui::RichText::new("Select a clip in the media pool").color(theme::TEXT_FAINT)));
        }
    });
}

pub fn show(e: &mut Editor, ui: &mut Ui) {
    let clip = e.selection.first().and_then(|id| e.project.timeline.clip(*id)).cloned();
    let title = clip.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| e.project.timeline.name.clone());
    let body = header(ui, "Inspector", &title);
    ui.scope_builder(egui::UiBuilder::new().max_rect(body), |ui| {
        let Some(clip) = clip else {
            egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| timeline_settings(e, ui));
            return;
        };
        let is_audio = e.project.timeline.track(clip.track).is_some_and(|t| t.kind == TrackKind::Audio);
        tabs(e, ui, is_audio);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| match e.inspector_tab {
            InspectorTab::Video if !is_audio => video_tab(e, ui, &clip),
            InspectorTab::File => file_tab(e, ui, clip.media),
            _ => audio_tab(e, ui, &clip),
        });
    });
}

fn tabs(e: &mut Editor, ui: &mut Ui, is_audio: bool) {
    if is_audio && e.inspector_tab == InspectorTab::Video {
        e.inspector_tab = InspectorTab::Audio;
    }
    ui.horizontal(|ui| {
        ui.add_space(8.0);
        let list: &[(InspectorTab, &str)] = if is_audio {
            &[(InspectorTab::Audio, "Audio"), (InspectorTab::File, "File")]
        } else {
            &[(InspectorTab::Video, "Video"), (InspectorTab::Audio, "Audio"), (InspectorTab::File, "File")]
        };
        for (tab, label) in list {
            if ui.selectable_label(e.inspector_tab == *tab, *label).clicked() {
                e.inspector_tab = *tab;
            }
        }
    });
    ui.add_space(2.0);
}

fn open_state(ui: &Ui, key: &str) -> bool {
    ui.ctx().data(|d| d.get_temp(egui::Id::unique(("insp", key)))).unwrap_or(true)
}

fn set_open(ui: &Ui, key: &str, v: bool) {
    ui.ctx().data_mut(|d| d.insert_temp(egui::Id::unique(("insp", key)), v));
}

fn section(ui: &mut Ui, title: &str, enabled: bool, body: impl FnOnce(&mut Ui)) {
    let mut open = open_state(ui, title);
    section_header(ui, title, &mut open, enabled);
    set_open(ui, title, open);
    if open {
        ui.add_space(4.0);
        body(ui);
        ui.add_space(6.0);
    }
}

fn video_tab(e: &mut Editor, ui: &mut Ui, clip: &splice_core::Clip) {
    let ids = vec![clip.id];
    let mut t = clip.transform;
    let mut changed = false;
    let fps = e.project.timeline.rate.as_f64() as f32;
    let (mut fi, mut fo) = (clip.fade_in as f32 / fps, clip.fade_out as f32 / fps);
    section(ui, "Transform", t != Default::default(), |ui| {
        prop_row(ui, "Zoom", |ui| changed |= ui.add(Slider::new(&mut t.zoom, 0.05..=4.0).logarithmic(true).fixed_decimals(3)).changed());
        prop_row(ui, "Position X", |ui| changed |= ui.add(Slider::new(&mut t.x, -2000.0..=2000.0).fixed_decimals(1)).changed());
        prop_row(ui, "Position Y", |ui| changed |= ui.add(Slider::new(&mut t.y, -2000.0..=2000.0).fixed_decimals(1)).changed());
        prop_row(ui, "Rotation", |ui| changed |= ui.add(Slider::new(&mut t.rotation, -180.0..=180.0).suffix("°").fixed_decimals(1)).changed());
        prop_row(ui, "Flip", |ui| {
            changed |= ui.toggle_value(&mut t.flip_h, format!("{} H", icons::ARROW_RIGHT)).changed();
            changed |= ui.toggle_value(&mut t.flip_v, "V").changed();
            if ui.button(icons::ROTATE).on_hover_text("Reset transform").clicked() {
                let o = t.opacity;
                t = Default::default();
                t.opacity = o;
                changed = true;
            }
        });
    });
    section(ui, "Composite", t.opacity < 1.0, |ui| {
        let mut pct = t.opacity * 100.0;
        prop_row(ui, "Opacity", |ui| changed |= ui.add(Slider::new(&mut pct, 0.0..=100.0).suffix(" %").fixed_decimals(1)).changed());
        t.opacity = pct / 100.0;
    });
    let mut fades_changed = false;
    section(ui, "Dissolve", clip.fade_in > 0 || clip.fade_out > 0, |ui| {
        prop_row(ui, "Fade In", |ui| fades_changed |= ui.add(Slider::new(&mut fi, 0.0..=5.0).suffix(" s").fixed_decimals(2)).changed());
        prop_row(ui, "Fade Out", |ui| fades_changed |= ui.add(Slider::new(&mut fo, 0.0..=5.0).suffix(" s").fixed_decimals(2)).changed());
    });
    if changed {
        e.edit_live("Transform", |tl| {
            for c in tl.clips_mut(&ids) {
                c.transform = t;
            }
        });
    }
    if fades_changed {
        let (a, b) = ((fi * fps) as i64, (fo * fps) as i64);
        e.edit_live("Fade", |tl| {
            for c in tl.clips_mut(&ids) {
                c.fade_in = a.min(c.duration);
                c.fade_out = b.min(c.duration);
            }
        });
    }
}

fn audio_tab(e: &mut Editor, ui: &mut Ui, clip: &splice_core::Clip) {
    let tl = &e.project.timeline;
    let ids: Vec<_> = tl.with_links(&[clip.id]).into_iter().filter(|id| tl.clip(*id).and_then(|c| tl.track(c.track)).is_some_and(|t| t.kind == TrackKind::Audio)).collect();
    let Some(audio_clip) = ids.first().and_then(|id| tl.clip(*id)).cloned() else {
        ui.add_space(20.0);
        ui.vertical_centered(|ui| ui.label(egui::RichText::new("This clip has no audio").color(theme::TEXT_FAINT)));
        return;
    };
    let track_layout = tl.track(audio_clip.track).map(|t| t.layout).unwrap_or(ChannelLayout::Stereo);
    let src_layout = e.project.media(audio_clip.media).map(|m| m.audio_layout()).unwrap_or(ChannelLayout::Stereo);
    let master = tl.master_layout;
    let mut a = audio_clip.audio;
    let mut changed = false;
    section(ui, "Volume", a.gain_db != 0.0 || a.muted, |ui| {
        prop_row(ui, "Gain", |ui| changed |= ui.add(Slider::new(&mut a.gain_db, -60.0..=12.0).suffix(" dB").fixed_decimals(1)).changed());
        prop_row(ui, "Mute", |ui| changed |= ui.checkbox(&mut a.muted, "").changed());
    });
    let pan_target = if track_layout.is_surround() { track_layout } else { master };
    section(ui, "Surround Panner", !a.pan.is_default(), |ui| {
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.label(egui::RichText::new(format!("{} source  →  {} bus ({})", src_layout.badge(), crate::layouts::display_name(pan_target), pan_target.badge())).font(fonts::regular(10.5)).color(theme::TEXT_DIM));
        });
        ui.add_space(4.0);
        ui.horizontal(|ui| {
            ui.add_space(12.0);
            ui.vertical(|ui| {
                ui.set_width(ui.available_width() - 12.0);
                changed |= surround_pad::show(ui, &mut a.pan, src_layout, pan_target);
            });
        });
        ui.add_space(4.0);
        prop_row(ui, "Left / Right", |ui| changed |= ui.add(Slider::new(&mut a.pan.x, -1.0..=1.0).fixed_decimals(2)).changed());
        prop_row(ui, "Back / Front", |ui| changed |= ui.add(Slider::new(&mut a.pan.y, -1.0..=1.0).fixed_decimals(2)).changed());
        if pan_target.has_height() {
            prop_row(ui, "Height (top)", |ui| changed |= ui.add(Slider::new(&mut a.pan.z, 0.0..=1.0).fixed_decimals(2)).changed());
        }
        if src_layout == ChannelLayout::Stereo {
            prop_row(ui, "Width", |ui| changed |= ui.add(Slider::new(&mut a.pan.width, 0.0..=1.0).fixed_decimals(2)).changed());
        }
        let mut lfe = a.pan.lfe * 100.0;
        let subs = pan_target.lfe_indices().len();
        let lfe_label = if subs > 1 { "Sub / LFE (×2)" } else { "Sub / LFE Send" };
        prop_row(ui, lfe_label, |ui| changed |= ui.add(Slider::new(&mut lfe, 0.0..=100.0).suffix(" %").fixed_decimals(0)).changed());
        a.pan.lfe = lfe / 100.0;
    });
    if changed {
        e.edit_live("Audio", |tl| {
            for c in tl.clips_mut(&ids) {
                c.audio = a;
            }
        });
    }
}

fn file_tab(e: &mut Editor, ui: &mut Ui, media: splice_core::MediaId) {
    let Some(m) = e.project.media(media).cloned() else { return };
    section(ui, "File", true, |ui| {
        let row = |ui: &mut Ui, k: &str, v: String| prop_row(ui, k, |ui| {
            ui.add(egui::Label::new(egui::RichText::new(&v).color(theme::TEXT)).truncate()).on_hover_text(v);
        });
        row(ui, "Name", m.name.clone());
        row(ui, "Location", m.path.parent().map(|p| p.display().to_string()).unwrap_or_default());
        row(ui, "Duration", Timecode::duration(m.duration));
        row(ui, "Size", format!("{:.1} MB", m.file_size as f64 / 1_048_576.0));
        if m.has_video() {
            row(ui, "Resolution", m.resolution_label());
            row(ui, "Frame rate", m.fps.map(|f| format!("{} fps", f.label())).unwrap_or("unknown".into()));
            row(ui, "Video codec", m.video_codec.clone());
        }
        if m.has_audio() {
            row(ui, "Audio", format!("{} ({} ch)", m.audio_layout().name(), m.audio_channels));
            row(ui, "Audio codec", m.audio_codec.clone());
        }
    });
}

fn timeline_settings(e: &mut Editor, ui: &mut Ui) {
    let tl = e.project.timeline.clone();
    section(ui, "Timeline", true, |ui| {
        prop_row(ui, "Resolution", |ui| {
            ui.label(format!("{} × {}", tl.width, tl.height));
        });
        prop_row(ui, "Frame rate", |ui| {
            ui.label(format!("{} fps", tl.rate.label()));
        });
        prop_row(ui, "Duration", |ui| {
            ui.label(Timecode::format(tl.duration(), tl.rate, 0));
        });
        prop_row(ui, "Tracks", |ui| {
            ui.label(format!("{} video · {} audio", tl.tracks_of(TrackKind::Video).count(), tl.tracks_of(TrackKind::Audio).count()));
        });
    });
    section(ui, "Master Bus", true, |ui| {
        let layout = tl.master_layout;
        prop_row(ui, "Format", |ui| {
            let text = format!("{}  ·  {}", crate::layouts::display_name(layout), layout.badge());
            egui::ComboBox::from_id_salt("master-layout").selected_text(text).show_ui(ui, |ui| {
                e.layout_menu(ui, crate::layouts::Target::Master, Some(layout));
            });
        });
        prop_row(ui, "Speakers", |ui| {
            if ui.button(format!("{}  Design layout…", icons::SPEAKERPHONE)).clicked() {
                e.designer.open(crate::layouts::Target::Master, layout);
            }
        });
        let mut g = tl.master_gain_db;
        prop_row(ui, "Gain", |ui| {
            if ui.add(Slider::new(&mut g, -60.0..=12.0).suffix(" dB").fixed_decimals(1)).changed() {
                e.edit_live("Master Gain", |tl| tl.master_gain_db = g);
            }
        });
    });
    section(ui, "Playback Cache", true, |ui| {
        let s = e.engine.settings();
        let stats = e.engine.cache_stats();
        let mut gb = s.cache_bytes as f32 / (1u64 << 30) as f32;
        prop_row(ui, "RAM budget", |ui| {
            if ui.add(Slider::new(&mut gb, 0.25..=32.0).logarithmic(true).suffix(" GB").fixed_decimals(2)).changed() {
                e.engine.set_cache_budget((gb * (1u64 << 30) as f32) as usize);
            }
        });
        prop_row(ui, "In use", |ui| {
            ui.label(format!("{:.2} GB · {} frames", stats.bytes as f32 / (1u64 << 30) as f32, stats.frames));
        });
        prop_row(ui, "Hit rate", |ui| {
            let total = (stats.hits + stats.misses).max(1);
            ui.label(format!("{:.1} %", stats.hits as f64 * 100.0 / total as f64));
        });
        prop_row(ui, "Decoders", |ui| {
            ui.label(format!("{} threads · {:.0} s look-ahead", s.decode_threads, s.lookahead_secs));
        });
        ui.horizontal_wrapped(|ui| {
            ui.add_space(12.0);
            ui.label(
                egui::RichText::new("A larger budget keeps more decoded frames in RAM, so jumping back and forth needs less decoding.")
                    .font(fonts::regular(10.5))
                    .color(theme::TEXT_FAINT),
            );
        });
    });
}
