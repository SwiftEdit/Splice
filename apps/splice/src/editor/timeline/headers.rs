use super::super::Editor;
use super::layout::{Geometry, Row};
use egui::{Align2, CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use crate::layouts::Target;
use splice_core::{ChannelLayout, TrackId, TrackKind};
use splice_ui::widgets::{icon_button, letter_toggle, paint_meter, text_fit};
use splice_ui::{fonts, icons, theme};

pub fn show(e: &mut Editor, ui: &mut Ui, g: &Geometry, rows: &[Row]) {
    let clip = g.headers;
    ui.painter().rect_filled(clip, CornerRadius::ZERO, theme::BG);
    for row in rows {
        let r = Rect::from_min_size(Pos2::new(clip.left(), clip.top() + row.y - e.tl_view.scroll_y), Vec2::new(clip.width(), row.h));
        if !r.intersects(clip) {
            continue;
        }
        ui.scope_builder(egui::UiBuilder::new().max_rect(r), |ui| {
            ui.set_clip_rect(clip.intersect(r));
            header(e, ui, r, row);
        });
    }
    // "Add track" button under the last track.
    let bottom = rows.last().map(|r| clip.top() + r.y + r.h - e.tl_view.scroll_y + 8.0).unwrap_or(clip.top() + 8.0);
    if bottom + 24.0 < clip.bottom() {
        let br = Rect::from_min_size(Pos2::new(clip.left() + 10.0, bottom), Vec2::new(clip.width() - 20.0, 24.0));
        ui.scope_builder(egui::UiBuilder::new().max_rect(br), |ui| add_track_button(e, ui, true, false));
    }
}

/// Menu with all track kinds: adding a 5.1 or 7.1 track is one click.
pub fn add_track_button(e: &mut Editor, ui: &mut Ui, full_width: bool, compact: bool) {
    let text = if compact { icons::PLUS.to_string() } else { format!("{}  Add Track", icons::PLUS) };
    let btn = egui::Button::new(egui::RichText::new(text).font(fonts::regular(11.5)).color(theme::TEXT_DIM)).fill(theme::BG_HEADER);
    let btn = if full_width { btn.min_size(Vec2::new(ui.available_width(), 22.0)) } else { btn };
    let resp = ui.add(btn).on_hover_text("Add a track");
    egui::Popup::menu(&resp).show(|ui| add_track_menu(e, ui));
}

pub fn add_track_menu(e: &mut Editor, ui: &mut Ui) {
    if ui.button(format!("{}  Video Track", icons::MOVIE)).clicked() {
        e.add_track(TrackKind::Video, ChannelLayout::Stereo);
    }
    ui.separator();
    for (l, icon) in [(ChannelLayout::Mono, icons::MIC), (ChannelLayout::Stereo, icons::VOLUME_2), (ChannelLayout::Surround51, icons::SPEAKER)] {
        if ui.button(format!("{icon}  Audio Track · {}", l.name())).clicked() {
            e.add_track(TrackKind::Audio, l);
        }
    }
    ui.menu_button(format!("{}  Audio Track · other layout", icons::SPEAKERPHONE), |ui| {
        e.layout_menu(ui, Target::NewTrack, None);
    });
    ui.separator();
    let master = e.project.timeline.master_layout;
    let text = format!("{}  One Track per Speaker · {} ({} tracks)", icons::SPEAKER, master.badge(), master.channels());
    if ui.button(text).on_hover_text("Adds a mono track for every speaker of the master format. Each track plays only on its speaker.").clicked() {
        add_speaker_tracks(e);
    }
}

/// Adds a mono track for every speaker of the master format.
pub(crate) fn add_speaker_tracks(e: &mut Editor) {
    e.edit("Add Speaker Tracks", |tl| {
        let m = tl.master_layout;
        tl.add_speaker_tracks(m);
    });
}

/// Routes a track to one speaker (`Some(bit)`, as mono) or back to normal panning.
pub(crate) fn set_speaker(e: &mut Editor, id: TrackId, speaker: Option<u8>) {
    match speaker {
        None => toggle(e, id, "Track Output", |t| t.speaker = None),
        Some(bit) => toggle(e, id, "Track Output", |t| {
            t.speaker = Some(bit);
            t.layout = ChannelLayout::Mono;
        }),
    }
}

/// Picks the single speaker a track plays on (or normal panning).
fn speaker_menu(e: &mut Editor, ui: &mut Ui, id: TrackId, current: Option<u8>) {
    if ui.selectable_label(current.is_none(), "Normal panning").clicked() {
        set_speaker(e, id, None);
    }
    ui.separator();
    for sp in e.project.timeline.master_layout.speakers() {
        if ui.selectable_label(current == Some(sp.bit), format!("{}  ·  {}", sp.label, sp.name)).clicked() {
            set_speaker(e, id, Some(sp.bit));
        }
    }
}

fn header(e: &mut Editor, ui: &mut Ui, r: Rect, row: &Row) {
    let Some(track) = e.project.timeline.track(row.track).cloned() else { return };
    let label = e.project.timeline.track_label(row.track);
    let p = ui.painter().clone();
    let bg = if row.kind == TrackKind::Video { theme::BG_PANEL } else { theme::BG_HEADER.linear_multiply(0.9) };
    p.rect_filled(r, CornerRadius::ZERO, bg);
    p.line_segment([r.left_bottom(), r.right_bottom()], Stroke::new(1.0, theme::LINE));
    let accent = if row.kind == TrackKind::Video { theme::CLIP_VIDEO } else if track.layout.is_surround() { theme::CLIP_SURROUND } else { theme::CLIP_AUDIO };
    p.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), CornerRadius::ZERO, accent);
    // Label box (V1 / A1)
    let lb = Rect::from_min_size(r.min + Vec2::new(10.0, 8.0), Vec2::new(30.0, 18.0));
    p.rect_filled(lb, CornerRadius::same(3), if track.locked { theme::BG_WIDGET } else { accent.linear_multiply(0.55) });
    p.text(lb.center(), Align2::CENTER_CENTER, &label, fonts::semibold(11.0), theme::TEXT);
    let meters_w = if row.kind == TrackKind::Audio { track.layout.channels() as f32 * 4.0 + 14.0 } else { 8.0 };
    let gain_w = if row.kind == TrackKind::Audio && track.gain_db != 0.0 { 46.0 } else { 0.0 };
    let name_room = r.right() - meters_w - gain_w - lb.right() - 14.0;
    text_fit(&p, Pos2::new(lb.right() + 8.0, lb.center().y), Align2::LEFT_CENTER, &track.name, fonts::regular(12.0), theme::TEXT, name_room);
    let id = track.id;
    // Controls row
    let ctrl = Rect::from_min_size(Pos2::new(r.left() + 8.0, lb.bottom() + 6.0), Vec2::new(r.width() - 8.0 - meters_w, 22.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(ctrl), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 3.0;
            let lock_icon = if track.locked { icons::LOCK } else { icons::UNLOCK };
            if icon_button(ui, lock_icon, "Lock track", track.locked).clicked() {
                toggle(e, id, "Lock", |t| t.locked = !t.locked);
            }
            if row.kind == TrackKind::Video {
                let icon = if track.enabled { icons::EYE } else { icons::EYE_OFF };
                if icon_button(ui, icon, "Show / hide track", !track.enabled).clicked() {
                    toggle(e, id, "Visibility", |t| t.enabled = !t.enabled);
                }
                let n = e.project.timeline.clips_on(id).count();
                ui.label(egui::RichText::new(format!("{n} Clip{}", if n == 1 { "" } else { "s" })).font(fonts::regular(10.5)).color(theme::TEXT_FAINT));
            } else {
                if letter_toggle(ui, "S", track.solo, theme::SOLO, "Solo").clicked() {
                    toggle(e, id, "Solo", |t| t.solo = !t.solo);
                }
                if letter_toggle(ui, "M", track.muted, theme::MUTE, "Mute").clicked() {
                    toggle(e, id, "Mute", |t| t.muted = !t.muted);
                }
                match track.routed(e.project.timeline.master_layout) {
                    Some(sp) => {
                        let resp = splice_ui::widgets::badge(ui, &format!("→ {}", sp.label), theme::ACCENT)
                            .interact(Sense::click())
                            .on_hover_text(format!("Plays only on {}. Click to change.", sp.name));
                        egui::Popup::menu(&resp).show(|ui| speaker_menu(e, ui, id, track.speaker));
                    }
                    None => layout_badge(e, ui, id, track.layout),
                }
            }
        });
    });
    if row.kind == TrackKind::Audio {
        // Live mini meters on the right edge of the header.
        let levels = e.meters.track(id).to_vec();
        let n = track.layout.channels();
        let mh = r.height() - 14.0;
        for ch in 0..n {
            let mr = Rect::from_min_size(Pos2::new(r.right() - 8.0 - (n - ch) as f32 * 4.0, r.top() + 7.0), Vec2::new(3.0, mh));
            paint_meter(&p, mr, levels.get(ch).copied().unwrap_or(0.0));
        }
        if track.gain_db != 0.0 {
            p.text(Pos2::new(r.right() - 14.0 - n as f32 * 4.0, lb.center().y), Align2::RIGHT_CENTER, format!("{:+.1} dB", track.gain_db), fonts::mono(9.5), theme::TEXT_FAINT);
        }
    }
    let resp = ui.interact(r, ui.scope_id().with(("hdr", id)), Sense::click());
    resp.context_menu(|ui| {
        ui.label(egui::RichText::new(format!("{label} · {}", track.name)).color(theme::TEXT_DIM));
        ui.separator();
        if row.kind == TrackKind::Audio {
            ui.menu_button(format!("{}  Channel Format", icons::SPEAKER), |ui| {
                e.layout_menu(ui, Target::Track(id), Some(track.layout));
            });
            ui.menu_button(format!("{}  Output Speaker", icons::SPEAKERPHONE), |ui| speaker_menu(e, ui, id, track.speaker));
        }
        add_track_menu(e, ui);
        ui.separator();
        if ui.button(format!("{}  Delete Track", icons::TRASH)).clicked() {
            e.edit("Delete Track", |tl| tl.remove_track(id));
        }
    });
}

fn layout_badge(e: &mut Editor, ui: &mut Ui, id: TrackId, layout: ChannelLayout) {
    let color = if layout.is_surround() { theme::ACCENT } else { theme::TEXT_DIM };
    let resp = splice_ui::widgets::badge(ui, &layout.badge(), color).interact(Sense::click()).on_hover_text(format!("{}. Click to change.", crate::layouts::display_name(layout)));
    egui::Popup::menu(&resp).show(|ui| e.layout_menu(ui, Target::Track(id), Some(layout)));
}

pub(crate) fn toggle(e: &mut Editor, id: TrackId, label: &str, f: impl FnOnce(&mut splice_core::Track)) {
    e.edit(label, |tl| {
        if let Some(t) = tl.track_mut(id) {
            f(t);
        }
    });
}
