//! Mixer: one channel strip per audio track plus the master bus,
//! with per-channel meters (so 5.1 / 7.1 shows every speaker).

use super::Editor;
use egui::{Align2, CornerRadius, Pos2, Rect, Sense, Stroke, Ui, Vec2};
use splice_core::{ChannelLayout, TrackId, TrackKind};
use splice_engine::Engine;
use splice_ui::widgets::{letter_toggle, paint_meter};
use splice_ui::{fonts, icons, theme};
use std::collections::HashMap;
use std::time::Instant;

/// Meter levels with peak-hold style decay for display.
pub struct MeterDisplay {
    pub tracks: HashMap<TrackId, Vec<f32>>,
    pub master: Vec<f32>,
    last: Instant,
}

impl Default for MeterDisplay {
    fn default() -> Self {
        Self { tracks: HashMap::new(), master: Vec::new(), last: Instant::now() }
    }
}

impl MeterDisplay {
    pub fn update(&mut self, engine: &Engine) {
        let snap = engine.take_meters();
        let dt = self.last.elapsed().as_secs_f32();
        self.last = Instant::now();
        let decay = 10f32.powf(-26.0 * dt / 20.0); // 26 dB/s fall-back
        let merge = |old: &mut Vec<f32>, new: &[f32]| {
            old.resize(new.len().max(old.len()), 0.0);
            for (i, v) in old.iter_mut().enumerate() {
                *v = (*v * decay).max(new.get(i).copied().unwrap_or(0.0));
            }
        };
        for v in self.tracks.values_mut() {
            v.iter_mut().for_each(|x| *x *= decay);
        }
        for (id, peaks) in &snap.tracks {
            merge(self.tracks.entry(*id).or_default(), peaks);
        }
        if snap.master.is_empty() {
            self.master.iter_mut().for_each(|x| *x *= decay);
        } else {
            merge(&mut self.master, &snap.master);
        }
    }

    pub fn track(&self, id: TrackId) -> &[f32] {
        self.tracks.get(&id).map(Vec::as_slice).unwrap_or(&[])
    }
}

pub fn show(e: &mut Editor, ui: &mut Ui, wide: bool) {
    // egui panels remember the size their content used: claim the whole panel.
    ui.expand_to_include_rect(ui.max_rect());
    let full = ui.max_rect();
    let header = Rect::from_min_size(full.min, Vec2::new(full.width(), 30.0));
    let p = ui.painter();
    p.rect_filled(header, CornerRadius::ZERO, theme::BG_HEADER);
    p.text(header.left_center() + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, format!("{}  Mixer", icons::ADJUSTMENTS), fonts::semibold(12.0), theme::TEXT);
    p.text(header.right_center() - Vec2::new(10.0, 0.0), Align2::RIGHT_CENTER, format!("Main · {}", crate::layouts::display_name(e.project.timeline.master_layout)), fonts::regular(11.0), theme::TEXT_DIM);
    let body = Rect::from_min_max(Pos2::new(full.left(), header.bottom() + 1.0), full.max);
    let strip_w = if wide { 74.0 } else { 54.0 };
    let tracks: Vec<_> = e.project.timeline.tracks_of(TrackKind::Audio).cloned().collect();
    let master_layout = e.project.timeline.master_layout;
    let master_w = (master_layout.channels() as f32 * if wide { 15.0 } else { 12.0 } + 44.0).max(strip_w + 10.0);
    let master_rect = Rect::from_min_max(Pos2::new(body.right() - master_w, body.top()), body.max);
    let strips_rect = Rect::from_min_max(body.min, Pos2::new(master_rect.left() - 1.0, body.bottom()));
    ui.scope_builder(egui::UiBuilder::new().max_rect(strips_rect), |ui| {
        egui::ScrollArea::horizontal().auto_shrink(false).show(ui, |ui| {
            ui.horizontal_top(|ui| {
                ui.spacing_mut().item_spacing.x = 1.0;
                for t in &tracks {
                    let (r, _) = ui.allocate_exact_size(Vec2::new(strip_w, strips_rect.height() - 4.0), Sense::hover());
                    strip(e, ui, r, t.id, wide);
                }
                if tracks.is_empty() {
                    ui.label(egui::RichText::new("No audio tracks").color(theme::TEXT_FAINT));
                }
            });
        });
    });
    master_strip(e, ui, master_rect, master_layout, wide);
}

fn strip(e: &mut Editor, ui: &mut Ui, r: Rect, id: TrackId, wide: bool) {
    let Some(track) = e.project.timeline.track(id).cloned() else { return };
    let label = e.project.timeline.track_label(id);
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::ZERO, theme::BG);
    // Header: A1 + layout badge
    p.text(Pos2::new(r.center().x, r.top() + 12.0), Align2::CENTER_CENTER, &label, fonts::semibold(12.0), theme::TEXT);
    let routed = track.routed(e.project.timeline.master_layout);
    let badge_c = if track.layout.is_surround() || routed.is_some() { theme::ACCENT } else { theme::TEXT_DIM };
    let badge = routed.map(|sp| format!("→ {}", sp.label)).unwrap_or_else(|| track.layout.badge());
    p.text(Pos2::new(r.center().x, r.top() + 27.0), Align2::CENTER_CENTER, badge, fonts::mono(9.5), badge_c);
    // Meters + fader
    let meter_top = r.top() + 40.0;
    let bottom_ui = 70.0;
    let meter_h = (r.height() - 40.0 - bottom_ui).max(40.0);
    let levels = e.meters.track(id).to_vec();
    let n = track.layout.channels();
    let mw = if wide { 6.0 } else { 4.0 };
    let meters_w = n as f32 * (mw + 1.0);
    let mx = r.left() + 8.0;
    for ch in 0..n {
        let mr = Rect::from_min_size(Pos2::new(mx + ch as f32 * (mw + 1.0), meter_top), Vec2::new(mw, meter_h));
        paint_meter(&p, mr, levels.get(ch).copied().unwrap_or(0.0));
    }
    let fader_rect = Rect::from_min_max(Pos2::new(mx + meters_w + 4.0, meter_top), Pos2::new(r.right() - 4.0, meter_top + meter_h));
    let mut db = track.gain_db;
    if fader(ui, fader_rect, &mut db, ("fader", id)) {
        e.edit_live("Track Gain", |tl| {
            if let Some(t) = tl.track_mut(id) {
                t.gain_db = db;
            }
        });
    }
    // dB readout + M / S
    let y = meter_top + meter_h + 12.0;
    p.text(Pos2::new(r.center().x, y), Align2::CENTER_CENTER, format!("{:+.1}", track.gain_db), fonts::mono(10.0), theme::TEXT_DIM);
    let br = Rect::from_center_size(Pos2::new(r.center().x, y + 20.0), Vec2::new(40.0, 16.0));
    ui.scope_builder(egui::UiBuilder::new().max_rect(br), |ui| {
        ui.horizontal(|ui| {
            ui.spacing_mut().item_spacing.x = 4.0;
            if letter_toggle(ui, "M", track.muted, theme::MUTE, "Mute").clicked() {
                e.edit("Mute", |tl| tl.track_mut(id).into_iter().for_each(|t| t.muted = !t.muted));
            }
            if letter_toggle(ui, "S", track.solo, theme::SOLO, "Solo").clicked() {
                e.edit("Solo", |tl| tl.track_mut(id).into_iter().for_each(|t| t.solo = !t.solo));
            }
        });
    });
    p.text(Pos2::new(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, super::media_pool::elide(&track.name, 9), fonts::regular(10.0), theme::TEXT_FAINT);
}

fn master_strip(e: &mut Editor, ui: &mut Ui, r: Rect, layout: ChannelLayout, wide: bool) {
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::ZERO, theme::BG_HEADER);
    p.line_segment([r.left_top(), r.left_bottom()], Stroke::new(1.0, theme::LINE));
    p.text(Pos2::new(r.center().x, r.top() + 12.0), Align2::CENTER_CENTER, "Main 1", fonts::semibold(12.0), theme::ACCENT);
    p.text(Pos2::new(r.center().x, r.top() + 27.0), Align2::CENTER_CENTER, layout.badge(), fonts::mono(9.5), theme::ACCENT);
    let meter_top = r.top() + 40.0;
    let meter_h = (r.height() - 40.0 - 62.0).max(40.0);
    let n = layout.channels();
    let mw = if wide { 13.0 } else { 10.0 };
    let total = n as f32 * (mw + 2.0);
    let fader_w = 18.0;
    let x0 = r.left() + ((r.width() - total - fader_w - 6.0) / 2.0).max(4.0);
    let speakers = layout.speakers();
    for (ch, label) in layout.labels().iter().enumerate() {
        let mr = Rect::from_min_size(Pos2::new(x0 + ch as f32 * (mw + 2.0), meter_top), Vec2::new(mw, meter_h));
        paint_meter(&p, mr, e.meters.master.get(ch).copied().unwrap_or(0.0));
        // Long labels (Ltf, LFE …) alternate between two rows so they never overlap.
        let stagger = if label.len() > 2 && ch % 2 == 1 { 9.0 } else { 0.0 };
        let color = match speakers.get(ch) {
            Some(s) if s.top => theme::ACCENT_HOT,
            Some(s) if s.is_lfe() => theme::SOLO,
            _ => theme::TEXT_DIM,
        };
        let pos = Pos2::new(mr.center().x, mr.bottom() + 8.0 + stagger);
        p.text(pos, Align2::CENTER_CENTER, *label, fonts::mono(if wide { 8.5 } else { 7.0 }), color);
    }
    let fr = Rect::from_min_size(Pos2::new(x0 + total + 6.0, meter_top), Vec2::new(fader_w, meter_h));
    let mut db = e.project.timeline.master_gain_db;
    if fader(ui, fr, &mut db, ("master-fader", TrackId(0))) {
        e.edit_live("Master Gain", |tl| tl.master_gain_db = db);
    }
    let peak = e.meters.master.iter().copied().fold(0.0, f32::max);
    let peak_db = if peak > 1e-5 { 20.0 * peak.log10() } else { -96.0 };
    let y = meter_top + meter_h + 26.0;
    p.text(Pos2::new(r.center().x, y), Align2::CENTER_CENTER, format!("{:+.1} dB", e.project.timeline.master_gain_db), fonts::mono(10.0), theme::TEXT_DIM);
    let pk_col = if peak_db > -1.0 { theme::METER_HIGH } else { theme::TEXT_FAINT };
    p.text(Pos2::new(r.center().x, y + 16.0), Align2::CENTER_CENTER, if peak_db < -90.0 { "-∞".to_string() } else { format!("pk {peak_db:.1}") }, fonts::mono(9.5), pk_col);
}

/// Vertical fader (−60 … +12 dB). Returns true when changed.
fn fader(ui: &mut Ui, rect: Rect, db: &mut f32, id: (&str, TrackId)) -> bool {
    let resp = ui.interact(rect, ui.scope_id().with(id), Sense::click_and_drag());
    let p = ui.painter();
    let groove = Rect::from_center_size(rect.center(), Vec2::new(3.0, rect.height() - 8.0));
    p.rect_filled(groove, CornerRadius::same(1), theme::BG_DEEP);
    let to_y = |d: f32| {
        let n = ((d + 60.0) / 72.0).clamp(0.0, 1.0).powf(1.8);
        groove.bottom() - n * groove.height()
    };
    for mark in [0.0, -6.0, -12.0, -24.0] {
        let y = to_y(mark);
        p.line_segment([Pos2::new(groove.left() - 4.0, y), Pos2::new(groove.left() - 1.0, y)], Stroke::new(1.0, theme::TEXT_FAINT));
    }
    let y = to_y(*db);
    let knob = Rect::from_center_size(Pos2::new(rect.center().x, y), Vec2::new(rect.width().min(22.0), 10.0));
    p.rect_filled(knob, CornerRadius::same(2), if resp.dragged() { theme::ACCENT } else { theme::TEXT_DIM });
    p.line_segment([knob.left_center(), knob.right_center()], Stroke::new(1.0, theme::BG_DEEP));
    let mut changed = false;
    if resp.double_clicked() {
        *db = 0.0;
        return true;
    }
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged()) {
        let n = ((groove.bottom() - pos.y) / groove.height()).clamp(0.0, 1.0).powf(1.0 / 1.8);
        let v = (n * 72.0 - 60.0).clamp(-60.0, 12.0);
        let v = if (v).abs() < 0.6 { 0.0 } else { (v * 10.0).round() / 10.0 };
        changed = v != *db;
        *db = v;
    }
    changed
}
