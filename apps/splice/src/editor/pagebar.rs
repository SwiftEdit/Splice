use super::Editor;
use egui::{Align2, CornerRadius, Pos2, Rect, Sense, Stroke, Vec2};
use splice_ui::{fonts, icons, theme};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Page {
    Media,
    Edit,
    Audio,
    Deliver,
}

const PAGES: [(Page, &str, &str); 4] =
    [(Page::Media, icons::PHOTO_VIDEO, "Media"), (Page::Edit, icons::TIMELINE, "Edit"), (Page::Audio, icons::WAVE_SQUARE, "Audio"), (Page::Deliver, icons::ROCKET, "Deliver")];

pub fn show(e: &mut Editor, ui: &mut egui::Ui) {
    let rect = ui.max_rect();
    let p = ui.painter().clone();
    p.line_segment([rect.left_top(), rect.right_top()], Stroke::new(1.0, theme::LINE));
    // Brand, bottom left.
    let logo = splice_ui::brand::logo_texture(ui.ctx());
    let lr = Rect::from_center_size(Pos2::new(rect.left() + 22.0, rect.center().y), Vec2::splat(20.0));
    p.image(logo.id(), lr, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), egui::Color32::WHITE);
    p.text(lr.right_center() + Vec2::new(8.0, 0.0), Align2::LEFT_CENTER, "Splice", fonts::semibold(13.0), theme::TEXT);
    p.text(lr.right_center() + Vec2::new(56.0, 1.0), Align2::LEFT_CENTER, splice_ui::brand::version_label(), fonts::regular(10.5), theme::TEXT_FAINT);
    // Pages, centred.
    let w = 86.0;
    let start = rect.center().x - w * PAGES.len() as f32 / 2.0;
    for (i, (page, icon, label)) in PAGES.iter().enumerate() {
        let r = Rect::from_min_size(Pos2::new(start + i as f32 * w, rect.top() + 2.0), Vec2::new(w, rect.height() - 4.0));
        let resp = ui.interact(r, ui.scope_id().with(("page", i)), Sense::click());
        let active = e.page == *page;
        if active {
            p.rect_filled(r.shrink2(Vec2::new(6.0, 2.0)), CornerRadius::same(5), theme::BG_WIDGET);
        }
        let c = if active { theme::ACCENT } else if resp.hovered() { theme::TEXT } else { theme::TEXT_DIM };
        p.text(r.center() - Vec2::new(0.0, 6.0), Align2::CENTER_CENTER, icon, fonts::regular(15.0), c);
        p.text(r.center() + Vec2::new(0.0, 10.0), Align2::CENTER_CENTER, label, fonts::regular(10.5), if active { theme::TEXT } else { c });
        if resp.clicked() {
            e.page = *page;
        }
    }
    // Engine status, bottom right: the cache readout proves playback stays smooth.
    let stats = e.engine.cache_stats();
    let audio = e.engine.audio_status();
    let gb = |b: usize| b as f32 / (1u64 << 30) as f32;
    let ph = e.engine.playhead();
    let ahead = e.engine.ready_map(ph + 1..ph + 50);
    let needed = ahead.iter().filter(|r| r.is_some()).count();
    let ready = ahead.iter().filter(|r| **r == Some(true)).count();
    let pct = if needed == 0 { 100 } else { ready * 100 / needed };
    let dot = if pct >= 90 { theme::CACHE_READY } else if pct >= 50 { theme::METER_MID } else { theme::CACHE_MISSING };
    let text = format!(
        "Cache {:.2} / {:.1} GB  ·  Next 2 s buffered: {pct}%  ·  Master {}  ·  {}",
        gb(stats.bytes),
        gb(stats.budget),
        e.project.timeline.master_layout.badge(),
        if audio.null_device { "No audio output".to_string() } else { format!("Audio out {} kHz", audio.rate / 1000) },
    );
    let tr = p.text(Pos2::new(rect.right() - 14.0, rect.center().y), Align2::RIGHT_CENTER, text, fonts::regular(11.0), theme::TEXT_DIM);
    p.circle_filled(Pos2::new(tr.left() - 10.0, rect.center().y), 4.0, dot);
    p.text(Pos2::new(tr.left() - 20.0, rect.center().y), Align2::RIGHT_CENTER, icons::DATABASE, fonts::regular(13.0), theme::TEXT_DIM);
}
