//! Top view of the room with every speaker: ear-level ring, height ring
//! (rounded squares) and subwoofers, used by the layout designer.

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Sense, Stroke, StrokeKind, Ui, Vec2};
use splice_core::{ChannelLayout, Speaker, SPEAKERS};
use splice_ui::{fonts, theme};

/// Interactive diagram: returns the speaker that was clicked.
pub fn interactive(ui: &mut Ui, size: Vec2, layout: ChannelLayout) -> Option<Speaker> {
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click());
    let hover = resp.hover_pos();
    let hit = paint(ui, rect, layout, hover);
    if let Some(s) = hit {
        resp.clone().on_hover_text(format!("{} ({})", s.name, s.ff));
    }
    hit.filter(|_| resp.clicked())
}

/// Position of a speaker: contextual when active, nominal otherwise.
pub fn position(layout: ChannelLayout, s: Speaker) -> Option<[f32; 3]> {
    if layout.has(s) {
        let i = layout.speakers().iter().position(|x| x.bit == s.bit)?;
        return layout.speaker_positions_3d()[i];
    }
    let a = s.azimuth?.to_radians();
    let r = if s.top { if s.ff == "TC" { 0.0 } else { 0.62 } } else { 1.0 };
    Some([a.sin() * r, a.cos() * r, 1.0])
}

fn paint(ui: &Ui, rect: Rect, layout: ChannelLayout, hover: Option<Pos2>) -> Option<Speaker> {
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(8), theme::BG_DEEP);
    let c = rect.center() + Vec2::new(0.0, 4.0);
    let r = (rect.height() * 0.5 - 30.0).min(rect.width() * 0.5 - 34.0);
    let faint = Stroke::new(1.0, theme::LINE_SOFT);
    p.circle_stroke(c, r, faint);
    p.circle_stroke(c, r * 0.62, Stroke::new(1.0, theme::ACCENT_HOT.linear_multiply(0.25)));
    let screen = Rect::from_center_size(c - Vec2::new(0.0, r + 18.0), Vec2::new(r * 0.9, 4.0));
    p.rect_filled(screen, CornerRadius::same(2), theme::TEXT_FAINT);
    p.circle_stroke(c, 16.0, Stroke::new(1.0, theme::TEXT_FAINT));
    let mut hit = None;
    let mut sub_x = rect.left() + 10.0;
    for s in SPEAKERS.iter().copied() {
        let on = layout.has(s);
        let shape = match position(layout, s) {
            Some([x, y, _]) => Rect::from_center_size(c + Vec2::new(x * r, -y * r), Vec2::splat(if s.top { 22.0 } else { 24.0 })),
            None => {
                let b = Rect::from_min_size(Pos2::new(sub_x, rect.bottom() - 26.0), Vec2::new(46.0, 18.0));
                sub_x += 52.0;
                b
            }
        };
        let hovered = hover.is_some_and(|h| shape.expand(2.0).contains(h));
        if hovered {
            hit = Some(s);
        }
        let round = if s.top || s.is_lfe() { CornerRadius::same(5) } else { CornerRadius::same(12) };
        let base = if s.top { theme::ACCENT_HOT } else { theme::ACCENT };
        let fill = if on { base } else if hovered { theme::BG_HOVER } else { theme::BG_WIDGET };
        p.rect_filled(shape, round, fill);
        if !on {
            p.rect_stroke(shape, round, Stroke::new(1.0, base.linear_multiply(0.45)), StrokeKind::Inside);
        }
        let label = if s.is_lfe() { if s.ff == "LFE" { "SUB" } else { "SUB 2" } } else { s.label };
        let font = fonts::semibold(if label.len() > 2 { 7.5 } else { 9.0 });
        p.text(shape.center(), Align2::CENTER_CENTER, label, font, if on { Color32::BLACK } else { theme::TEXT_DIM });
    }
    let info = format!("{}  ·  {} ch", layout.badge(), layout.channels());
    p.text(rect.right_bottom() - Vec2::new(10.0, 10.0), Align2::RIGHT_BOTTOM, info, fonts::mono(10.5), theme::ACCENT);
    hit
}
