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
    // Output info, bottom right (can be hidden in Settings > Interface).
    if e.prefs.status_info {
        let audio = e.engine.audio_status();
        let out = if audio.null_device { "No audio output".to_string() } else { format!("Audio out {} kHz", audio.rate / 1000) };
        let text = format!("Master {}  ·  {out}", e.project.timeline.master_layout.badge());
        p.text(Pos2::new(rect.right() - 14.0, rect.center().y), Align2::RIGHT_CENTER, text, fonts::regular(11.0), theme::TEXT_DIM);
    }
}
