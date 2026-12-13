//! Page bar at the bottom: brand, page switcher (Media / Edit / Audio /
//! Deliver), output info.

use super::{interactive_canvas, CanvasEvent, EditorView};
use crate::editor::Page;
use gpui::{div, prelude::*, px, Context, MouseButton, Window};
use splice_ui::gp::{brand, fonts, theme, vec2, Align2, Pos2, Rect, Vec2};
use splice_ui::icons;

pub const HEIGHT: f32 = 40.0;

const PAGES: [(Page, &str, &str); 4] =
    [(Page::Media, icons::PHOTO_VIDEO, "Media"), (Page::Edit, icons::TIMELINE, "Edit"), (Page::Audio, icons::WAVE_SQUARE, "Audio"), (Page::Deliver, icons::ROCKET, "Deliver")];

fn page_rect(rect: Rect, i: usize) -> Rect {
    let w = 86.0;
    let start = rect.center().x - w * PAGES.len() as f32 / 2.0;
    Rect::from_min_size(Pos2::new(start + i as f32 * w, rect.top() + 2.0), Vec2::new(w, rect.height() - 4.0))
}

pub fn show(_v: &mut EditorView, _window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let canvas = interactive_canvas(
        &cx.entity(),
        |v, p, rect, pointer| {
            p.line_segment([rect.left_top(), rect.right_top()], 1.0, theme::LINE);
            // Brand, bottom left.
            let lr = Rect::from_center_size(Pos2::new(rect.left() + 22.0, rect.center().y), Vec2::splat(20.0));
            p.image(&brand::logo(), lr, 0.0);
            p.text(lr.right_center() + vec2(8.0, 0.0), Align2::LEFT_CENTER, "Splice", &fonts::semibold(13.0), theme::TEXT);
            p.text(lr.right_center() + vec2(56.0, 1.0), Align2::LEFT_CENTER, brand::version_label(), &fonts::regular(10.5), theme::TEXT_FAINT);
            // Pages, centred.
            for (i, (page, icon, text)) in PAGES.iter().enumerate() {
                let r = page_rect(rect, i);
                let active = v.e.page == *page;
                if active {
                    p.rect_filled(r.shrink2(vec2(6.0, 2.0)), 5.0, theme::BG_WIDGET);
                }
                let c = if active { theme::ACCENT } else if pointer.over(r) { theme::TEXT } else { theme::TEXT_DIM };
                p.text(r.center() - vec2(0.0, 6.0), Align2::CENTER_CENTER, *icon, &fonts::regular(15.0), c);
                p.text(r.center() + vec2(0.0, 10.0), Align2::CENTER_CENTER, *text, &fonts::regular(10.5), if active { theme::TEXT } else { c });
            }
            // Output info, bottom right (can be hidden in Settings > Interface).
            if v.e.prefs.status_info {
                let audio = v.e.engine.audio_status();
                let out = if audio.null_device { "No audio output".to_string() } else { format!("Audio out {} kHz", audio.rate / 1000) };
                let text = format!("Master {}  ·  {out}", v.e.project.timeline.master_layout.badge());
                p.text(Pos2::new(rect.right() - 14.0, rect.center().y), Align2::RIGHT_CENTER, text, &fonts::regular(11.0), theme::TEXT_DIM);
            }
        },
        |v, ev, rect, _, _| {
            if let CanvasEvent::Down { pos, button: MouseButton::Left, .. } = ev {
                if let Some(i) = (0..PAGES.len()).find(|i| page_rect(rect, *i).contains(pos)) {
                    v.e.page = PAGES[i].0;
                    return true;
                }
            }
            matches!(ev, CanvasEvent::Move { hovered: true, .. })
        },
    );
    div().h(px(HEIGHT)).flex_none().w_full().bg(theme::BG).child(canvas.size_full())
}
