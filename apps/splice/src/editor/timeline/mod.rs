//! The timeline panel.

mod clips;
pub(crate) mod headers;
pub(crate) mod interact;
pub(crate) mod layout;
pub(crate) mod ruler;
mod toolbar;

pub use layout::TimelineView;

use super::Editor;
use egui::{CornerRadius, Pos2, Rect, Stroke, Ui, Vec2};
use layout::{rows, Geometry, RULER_H, SCROLLBAR_H, TOOLBAR_H};
use splice_ui::theme;

pub fn show(e: &mut Editor, ui: &mut Ui) {
    // egui panels remember the size their content used: claim the whole panel.
    ui.expand_to_include_rect(ui.max_rect());
    let full = ui.max_rect();
    let toolbar = Rect::from_min_size(full.min, Vec2::new(full.width(), TOOLBAR_H));
    let below = Rect::from_min_max(Pos2::new(full.left(), toolbar.bottom()), full.max);
    let header_w = e.prefs.header_width.clamp(150.0, 340.0);
    let area_left = below.left() + header_w;
    let g = Geometry {
        corner: Rect::from_min_size(below.min, Vec2::new(header_w, RULER_H)),
        ruler: Rect::from_min_max(Pos2::new(area_left, below.top()), Pos2::new(below.right(), below.top() + RULER_H)),
        headers: Rect::from_min_max(Pos2::new(below.left(), below.top() + RULER_H), Pos2::new(area_left, below.bottom())),
        tracks: Rect::from_min_max(Pos2::new(area_left, below.top() + RULER_H), Pos2::new(below.right(), below.bottom() - SCROLLBAR_H)),
        scrollbar: Rect::from_min_max(Pos2::new(area_left, below.bottom() - SCROLLBAR_H), below.max),
    };
    let p = ui.painter();
    p.rect_filled(below, CornerRadius::ZERO, theme::BG_DEEP);
    toolbar::show(e, ui, toolbar);
    let row_list = rows(&e.project.timeline, &e.prefs);
    e.tl_view.auto_fit(&e.project.timeline, g.tracks.width());
    e.tl_view.handle_scroll(ui, &g, &row_list);
    if e.prefs.follow_playhead {
        e.tl_view.follow_playhead(e.engine.playhead(), e.engine.is_playing(), g.tracks.width());
    }

    // Rows and clips (clipped to the tracks area).
    interact::tracks(e, ui, &g, &row_list);
    headers::show(e, ui, &g, &row_list);
    ruler::show(e, ui, &g);
    // Playhead across ruler + tracks.
    let x = e.tl_view.x(e.engine.playhead() as f64, g.tracks.left());
    if x >= g.tracks.left() - 1.0 && x <= g.tracks.right() {
        let p = ui.painter();
        p.line_segment([Pos2::new(x, g.ruler.top() + 8.0), Pos2::new(x, g.tracks.bottom())], Stroke::new(1.0, theme::PLAYHEAD));
        let head = vec![Pos2::new(x - 6.0, g.ruler.top() + 6.0), Pos2::new(x + 6.0, g.ruler.top() + 6.0), Pos2::new(x + 6.0, g.ruler.top() + 14.0), Pos2::new(x, g.ruler.top() + 20.0), Pos2::new(x - 6.0, g.ruler.top() + 14.0)];
        p.add(egui::Shape::convex_polygon(head, theme::PLAYHEAD, Stroke::NONE));
    }
    layout::scrollbar(e, ui, &g);
    ui.painter().line_segment([g.headers.right_top(), g.headers.right_bottom()], Stroke::new(1.0, theme::LINE));
}
