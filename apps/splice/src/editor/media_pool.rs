//! Media pool: bins, smart bins and thumbnail grid. Drag items to the timeline.

use super::Editor;
use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use splice_core::{MediaId, MediaInfo, MediaKind, Timecode};
use splice_ui::widgets::icon_button;
use splice_ui::{fonts, icons, theme};

/// Drag payload: media (optionally an in/out range from the source viewer).
#[derive(Clone, Copy, Debug)]
pub struct DragMedia {
    pub media: MediaId,
    pub range: Option<(i64, i64)>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Smart {
    Video,
    Audio,
    Stills,
    Surround,
}

pub struct PoolState {
    pub bin: String,
    pub smart: Option<Smart>,
    pub search: String,
    pub selected: Option<MediaId>,
}

impl Default for PoolState {
    fn default() -> Self {
        Self { bin: "Master".into(), smart: None, search: String::new(), selected: None }
    }
}

pub(crate) fn visible(state: &PoolState, m: &MediaInfo) -> bool {
    // Built-ins show only in their own bin (not in Master or smart bins).
    if m.bin == super::builtin::BIN {
        return state.smart.is_none() && state.bin == super::builtin::BIN && (state.search.is_empty() || m.name.to_lowercase().contains(&state.search.to_lowercase()));
    }
    let bin_ok = state.smart.is_some() || state.bin == "Master" || m.bin == state.bin;
    let smart_ok = match state.smart {
        None => true,
        Some(Smart::Video) => m.kind == MediaKind::Video,
        Some(Smart::Audio) => m.kind == MediaKind::Audio,
        Some(Smart::Stills) => m.kind == MediaKind::Image,
        Some(Smart::Surround) => m.audio_layout().is_surround(),
    };
    let search_ok = state.search.is_empty() || m.name.to_lowercase().contains(&state.search.to_lowercase());
    bin_ok && smart_ok && search_ok
}

pub fn show(e: &mut Editor, ui: &mut Ui) {
    // egui panels remember the size their content used: claim the whole panel.
    ui.expand_to_include_rect(ui.max_rect());
    let full = ui.max_rect();
    let header = Rect::from_min_size(full.min, Vec2::new(full.width(), 30.0));
    ui.painter().rect_filled(header, CornerRadius::ZERO, theme::BG_HEADER);
    ui.scope_builder(egui::UiBuilder::new().max_rect(header.shrink2(Vec2::new(8.0, 3.0))), |ui| {
        ui.horizontal_centered(|ui| {
            ui.label(egui::RichText::new(format!("{}  Media Pool", icons::PHOTO_VIDEO)).font(fonts::semibold(12.0)));
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if icon_button(ui, icons::IMPORT, "Import media (Ctrl+I)", false).clicked() {
                    e.import_dialog();
                }
                ui.add(egui::TextEdit::singleline(&mut e.pool.search).hint_text(format!("{} Search", icons::SEARCH)).desired_width(130.0));
            });
        });
    });
    let body = Rect::from_min_max(Pos2::new(full.left(), header.bottom()), full.max);
    let bins = Rect::from_min_size(body.min, Vec2::new(124.0, body.height()));
    ui.painter().rect_filled(bins, CornerRadius::ZERO, theme::BG);
    ui.scope_builder(egui::UiBuilder::new().max_rect(bins.shrink2(Vec2::new(6.0, 8.0))), |ui| bin_list(e, ui));
    let grid = Rect::from_min_max(Pos2::new(bins.right() + 1.0, body.top()), body.max);
    ui.scope_builder(egui::UiBuilder::new().max_rect(grid.shrink(8.0)), |ui| media_grid(e, ui));
}

fn bin_list(e: &mut Editor, ui: &mut Ui) {
    let section = |ui: &mut Ui, t: &str| {
        ui.label(egui::RichText::new(t).font(fonts::semibold(10.0)).color(theme::TEXT_FAINT));
    };
    section(ui, "BINS");
    for bin in e.project.bins.clone() {
        let count = e.project.media.iter().filter(|m| (bin == "Master" && m.bin != super::builtin::BIN) || m.bin == bin).count();
        let active = e.pool.smart.is_none() && e.pool.bin == bin;
        let icon = if active { icons::FOLDER_OPEN } else { icons::FOLDER };
        if row(ui, icon, &bin, count, active).clicked() {
            e.pool.bin = bin.clone();
            e.pool.smart = None;
        }
    }
    ui.add_space(10.0);
    section(ui, "SMART BINS");
    for (smart, icon, label) in [(Smart::Video, icons::MOVIE, "Video"), (Smart::Audio, icons::MUSIC, "Audio"), (Smart::Stills, icons::PHOTO, "Stills"), (Smart::Surround, icons::SPEAKER, "Surround")] {
        let n = e.project.media.iter().filter(|m| visible(&PoolState { smart: Some(smart), ..Default::default() }, m)).count();
        if row(ui, icon, label, n, e.pool.smart == Some(smart)).clicked() {
            e.pool.smart = Some(smart);
        }
    }
    ui.add_space(10.0);
    section(ui, "LIBRARY");
    let active = e.pool.smart.is_none() && e.pool.bin == super::builtin::BIN;
    if row(ui, icons::PACKAGE, super::builtin::BIN, super::builtin::count(), active).on_hover_text("Black, white, chroma colours, bars, tone, countdown and gradients").clicked() {
        e.open_builtin_bin();
    }
}

fn row(ui: &mut Ui, icon: &str, label: &str, count: usize, active: bool) -> egui::Response {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
    let p = ui.painter();
    if active || resp.hovered() {
        p.rect_filled(r, CornerRadius::same(3), if active { theme::BG_WIDGET } else { theme::BG_HOVER });
    }
    let c = if active { theme::TEXT } else { theme::TEXT_DIM };
    p.text(r.left_center() + Vec2::new(6.0, 0.0), Align2::LEFT_CENTER, icon, fonts::regular(13.0), if active { theme::ACCENT } else { c });
    p.text(r.left_center() + Vec2::new(24.0, 0.0), Align2::LEFT_CENTER, label, fonts::regular(11.5), c);
    p.text(r.right_center() - Vec2::new(6.0, 0.0), Align2::RIGHT_CENTER, count.to_string(), fonts::regular(10.0), theme::TEXT_FAINT);
    resp
}

fn media_grid(e: &mut Editor, ui: &mut Ui) {
    let items: Vec<MediaInfo> = e.project.media.iter().filter(|m| visible(&e.pool, m)).cloned().collect();
    if items.is_empty() && !e.assets.busy() {
        let r = ui.max_rect();
        let p = ui.painter();
        p.text(r.center() - Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, icons::IMPORT, fonts::regular(30.0), theme::TEXT_FAINT);
        p.text(r.center() + Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, "Drop media here or press Ctrl+I", fonts::regular(12.0), theme::TEXT_FAINT);
        return;
    }
    let card = Vec2::new(112.0, 92.0);
    egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
        ui.horizontal_wrapped(|ui| {
            ui.spacing_mut().item_spacing = Vec2::new(10.0, 10.0);
            for m in &items {
                media_card(e, ui, m, card);
            }
            if e.assets.busy() {
                let (r, _) = ui.allocate_exact_size(card, Sense::hover());
                let thumb = Rect::from_min_size(r.min, Vec2::new(card.x, 63.0));
                ui.painter().rect_filled(thumb, CornerRadius::same(4), theme::BG_DEEP);
                ui.put(Rect::from_center_size(thumb.center(), Vec2::splat(18.0)), egui::Spinner::new().color(theme::ACCENT));
                ui.painter().text(Pos2::new(r.left(), thumb.bottom() + 12.0), Align2::LEFT_CENTER, "Importing…", fonts::regular(11.0), theme::TEXT_DIM);
            }
        });
    });
}

fn media_card(e: &mut Editor, ui: &mut Ui, m: &MediaInfo, size: Vec2) {
    let (r, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let selected = e.pool.selected == Some(m.id);
    let p = ui.painter().clone();
    let thumb = Rect::from_min_size(r.min, Vec2::new(size.x, 63.0));
    p.rect_filled(thumb, CornerRadius::same(4), theme::BG_DEEP);
    let assets = e.assets.get(m.id);
    if let Some(tex) = assets.and_then(|a| a.thumb()) {
        let tsize = tex.resolution_vec2();
        let fit = (thumb.width() / tsize.x).min(thumb.height() / tsize.y);
        let ir = Rect::from_center_size(thumb.center(), tsize * fit);
        p.image(tex.id(), ir, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
    } else if let Some(w) = assets.and_then(|a| a.waveform.clone()) {
        p.rect_filled(thumb, CornerRadius::same(4), theme::CLIP_AUDIO_DARK);
        let cols = thumb.width() as usize;
        for x in (0..cols).step_by(2) {
            let t0 = m.duration * x as f64 / cols as f64;
            let t1 = m.duration * (x + 2) as f64 / cols as f64;
            let pk = (0..w.channels.len()).map(|c| w.peak(c, t0, t1)).fold(0.0, f32::max).min(1.0);
            let hh = pk * 26.0;
            let xx = thumb.left() + x as f32;
            p.line_segment([Pos2::new(xx, thumb.center().y - hh), Pos2::new(xx, thumb.center().y + hh)], Stroke::new(1.0, theme::WAVE));
        }
    }
    let kind_icon = match m.kind {
        MediaKind::Video => icons::MOVIE,
        MediaKind::Audio => icons::MUSIC,
        MediaKind::Image => icons::PHOTO,
    };
    p.text(thumb.left_top() + Vec2::new(5.0, 4.0), Align2::LEFT_TOP, kind_icon, fonts::regular(11.0), Color32::from_white_alpha(200));
    if m.kind != MediaKind::Image {
        let dur = Timecode::duration(m.duration);
        let dr = p.text(thumb.right_bottom() - Vec2::new(5.0, 4.0), Align2::RIGHT_BOTTOM, &dur, fonts::mono(9.5), Color32::WHITE);
        p.rect_filled(dr.expand(2.0), CornerRadius::same(2), Color32::from_black_alpha(150));
        p.text(thumb.right_bottom() - Vec2::new(5.0, 4.0), Align2::RIGHT_BOTTOM, dur, fonts::mono(9.5), Color32::WHITE);
    }
    if m.audio_layout().is_surround() {
        let br = p.text(thumb.right_top() + Vec2::new(-5.0, 4.0), Align2::RIGHT_TOP, m.audio_layout().badge(), fonts::semibold(9.5), Color32::BLACK);
        p.rect_filled(br.expand(2.0), CornerRadius::same(2), theme::ACCENT);
        p.text(thumb.right_top() + Vec2::new(-5.0, 4.0), Align2::RIGHT_TOP, m.audio_layout().badge(), fonts::semibold(9.5), Color32::BLACK);
    }
    if selected {
        p.rect_stroke(thumb, CornerRadius::same(4), Stroke::new(2.0, theme::SELECT), StrokeKind::Outside);
    } else if resp.hovered() {
        p.rect_stroke(thumb, CornerRadius::same(4), Stroke::new(1.0, theme::LINE_SOFT), StrokeKind::Outside);
    }
    let name = elide(&m.name, 18);
    p.text(Pos2::new(r.left() + 1.0, thumb.bottom() + 14.0), Align2::LEFT_CENTER, name, fonts::regular(11.0), if selected { theme::TEXT } else { theme::TEXT_DIM });
    if resp.clicked() || resp.drag_started() {
        e.pool.selected = Some(m.id);
        e.load_source(m.id);
    }
    if resp.drag_started() {
        resp.dnd_set_drag_payload(DragMedia { media: m.id, range: None });
    }
    if resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    let id = m.id;
    resp.on_hover_text(format!("{}\n{} · {}", m.name, m.resolution_label(), m.audio_layout().name())).context_menu(|ui| {
        if ui.button(format!("{}  Append to Timeline", icons::ARROW_RIGHT)).clicked() {
            e.append_media(id, None);
        }
        if ui.button(format!("{}  Open in Source Viewer", icons::EYE)).clicked() {
            e.load_source(id);
        }
        ui.menu_button(format!("{}  Move to Bin", icons::FOLDER), |ui| {
            for bin in e.project.bins.clone().into_iter().filter(|b| b != "Master") {
                if ui.button(&bin).clicked() {
                    move_to_bin(e, id, &bin);
                }
            }
        });
        ui.separator();
        if ui.button(format!("{}  Remove from Pool", icons::TRASH)).clicked() {
            remove_from_pool(e, id);
        }
    });
}

/// Context menu "Move to Bin".
pub(crate) fn move_to_bin(e: &mut Editor, id: MediaId, bin: &str) {
    if let Some(m) = e.project.media.iter_mut().find(|m| m.id == id) {
        m.bin = bin.to_string();
    }
}

/// Context menu "Remove from Pool" (refused while the timeline uses it).
pub(crate) fn remove_from_pool(e: &mut Editor, id: MediaId) {
    if e.project.timeline.clips.iter().any(|c| c.media == id) {
        e.toast("Clip is used in the timeline. Remove it there first.");
    } else {
        e.project.media.retain(|m| m.id != id);
        e.engine.remove_media(id);
        e.dirty = true;
    }
}

pub fn elide(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}
