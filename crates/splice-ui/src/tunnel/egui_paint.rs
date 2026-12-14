//! Paints the tunnel with egui.

use super::{Shape, H, W};
use egui::{Color32, Painter, Pos2, Rect, Shape as EShape, Stroke};

fn color(c: [f32; 4]) -> Color32 {
    Color32::from_rgba_unmultiplied((c[0] * 255.0) as u8, (c[1] * 255.0) as u8, (c[2] * 255.0) as u8, (c[3] * 255.0).round() as u8)
}

/// Paints `shapes` (scene space) scaled into `rect`.
pub fn paint(p: &Painter, rect: Rect, shapes: &[Shape]) {
    let (sx, sy) = (rect.width() / W, rect.height() / H);
    let pt = |q: [f32; 2]| Pos2::new(rect.left() + q[0] * sx, rect.top() + q[1] * sy);
    let s = sx.min(sy);
    let p = p.with_clip_rect(rect);
    for shape in shapes {
        match shape {
            Shape::Rect { min, max, color: c } => {
                p.rect_filled(Rect::from_min_max(pt(*min), pt(*max)), 0.0, color(*c));
            }
            Shape::Circle { center, radius, color: c } => {
                p.circle_filled(pt(*center), radius * s, color(*c));
            }
            Shape::Glow { center, radius, steps, color: c } => {
                for i in 0..*steps {
                    let r = radius * (1.0 - f32::from(i) / f32::from(*steps));
                    p.circle_filled(pt(*center), r * s, color(*c));
                }
            }
            Shape::Line { a, b, width, color: c } => {
                p.line_segment([pt(*a), pt(*b)], Stroke::new(width * s, color(*c)));
            }
            Shape::Outline { points, width, color: c } => {
                p.add(EShape::closed_line(points.iter().map(|q| pt(*q)).collect(), Stroke::new(width * s, color(*c))));
            }
            Shape::Polygon { points, color: c } => {
                p.add(EShape::convex_polygon(points.iter().map(|q| pt(*q)).collect(), color(*c), Stroke::NONE));
            }
        }
    }
}
