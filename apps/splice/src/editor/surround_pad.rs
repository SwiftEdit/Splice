//! 2-D surround panner: drag the puck around the room, speakers light up
//! with the gain they receive.

use egui::{Align2, Color32, CornerRadius, Rect, Sense, Stroke, Ui, Vec2};
use splice_core::{ChannelLayout, PanMatrix, SurroundPan};
use splice_ui::{fonts, theme};

/// Returns `true` if the pan changed.
pub fn show(ui: &mut Ui, pan: &mut SurroundPan, src: ChannelLayout, dst: ChannelLayout) -> bool {
    let size = Vec2::new(ui.available_width().min(300.0), 210.0);
    let (rect, resp) = ui.allocate_exact_size(size, Sense::click_and_drag());
    let p = ui.painter();
    p.rect_filled(rect, CornerRadius::same(6), theme::BG_DEEP);
    let c = rect.center();
    let r = (rect.height() * 0.5 - 22.0).min(rect.width() * 0.5 - 30.0);
    // Room
    p.circle_stroke(c, r, Stroke::new(1.0, theme::LINE_SOFT));
    p.circle_stroke(c, r * 0.5, Stroke::new(1.0, theme::LINE_SOFT.linear_multiply(0.5)));
    p.line_segment([c - Vec2::new(r, 0.0), c + Vec2::new(r, 0.0)], Stroke::new(1.0, theme::LINE_SOFT.linear_multiply(0.5)));
    p.line_segment([c - Vec2::new(0.0, r), c + Vec2::new(0.0, r)], Stroke::new(1.0, theme::LINE_SOFT.linear_multiply(0.5)));
    p.text(c + Vec2::new(0.0, r + 12.0), Align2::CENTER_CENTER, "LISTENER", fonts::regular(8.5), theme::TEXT_FAINT);
    p.text(c - Vec2::new(0.0, r + 12.0), Align2::CENTER_CENTER, "SCREEN", fonts::regular(8.5), theme::TEXT_FAINT);
    // Speakers lit by the actual pan matrix (sum of gains from all source channels).
    let m = PanMatrix::build(src, dst, pan);
    let mut subs = 0.0;
    for (i, ((pos, label), spk)) in dst.speaker_positions().iter().zip(dst.labels()).zip(dst.speakers()).enumerate() {
        let g: f32 = (0..m.src).map(|s| m.get(i, s)).sum::<f32>().min(1.0);
        let Some((x, y)) = pos else {
            let lr = Rect::from_min_size(rect.right_bottom() - Vec2::new(50.0 + subs, 22.0), Vec2::new(44.0, 16.0));
            subs += 50.0;
            p.rect_filled(lr, CornerRadius::same(3), theme::ACCENT.linear_multiply(0.15 + g * 0.85));
            p.text(lr.center(), Align2::CENTER_CENTER, label, fonts::semibold(9.0), Color32::BLACK);
            continue;
        };
        let sp = c + Vec2::new(x * r, -y * r);
        let fill = theme::ACCENT.linear_multiply(0.1 + g * 0.9);
        if spk.top {
            // Height speakers: rounded squares on the inner ring.
            let sq = Rect::from_center_size(sp, Vec2::splat(20.0));
            p.rect_filled(sq, CornerRadius::same(4), theme::BG_WIDGET);
            p.rect_filled(sq, CornerRadius::same(4), fill);
            p.rect_stroke(sq, CornerRadius::same(4), Stroke::new(1.0, theme::ACCENT_HOT), egui::StrokeKind::Inside);
        } else {
            p.circle_filled(sp, 11.0, theme::BG_WIDGET);
            p.circle_filled(sp, 11.0, fill);
        }
        let font = fonts::semibold(if label.len() > 2 { 7.5 } else { 8.5 });
        p.text(sp, Align2::CENTER_CENTER, label, font, if g > 0.35 { Color32::BLACK } else { theme::TEXT });
    }
    // Puck(s)
    let to_screen = |x: f32, y: f32| c + Vec2::new(x * r, -y * r);
    if src.channels() == 2 && !src.is_surround() {
        for s in [-0.5, 0.5] {
            let x = (pan.x + s * pan.width).clamp(-1.0, 1.0);
            p.circle_filled(to_screen(x, pan.y), 5.0, theme::ACCENT_SOFT);
        }
    }
    let puck = to_screen(pan.x, pan.y);
    let lift = 8.0 + pan.z * 4.0;
    if pan.z > 0.01 {
        p.circle_stroke(puck, lift + 5.0, Stroke::new(1.5, theme::ACCENT_HOT.linear_multiply(0.4 + pan.z * 0.6)));
    }
    p.circle_filled(puck, 8.0, theme::ACCENT);
    p.circle_stroke(puck, 8.0, Stroke::new(2.0, Color32::WHITE));
    if src.is_surround() {
        p.text(rect.left_top() + Vec2::new(8.0, 8.0), Align2::LEFT_TOP, "Multichannel source – channels map 1:1, no panning", fonts::regular(10.0), theme::TEXT_FAINT);
        return false;
    }
    if let Some(pos) = resp.interact_pointer_pos().filter(|_| resp.dragged() || resp.clicked()) {
        let v = (pos - c) / r;
        let mut v = Vec2::new(v.x, -v.y);
        if v.length() > 1.0 {
            v = v.normalized();
        }
        pan.x = v.x;
        pan.y = v.y;
        return true;
    }
    if resp.double_clicked() {
        *pan = SurroundPan { lfe: pan.lfe, width: pan.width, z: pan.z, ..Default::default() };
        return true;
    }
    false
}
