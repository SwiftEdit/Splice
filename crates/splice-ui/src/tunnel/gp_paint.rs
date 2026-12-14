//! Paints the tunnel with GPUI.

use super::{Shape, H, W};
use crate::gp::paint::Painter;
use crate::gp::{Pos2, Rect};
use gpui::Rgba;

fn color(c: [f32; 4]) -> Rgba {
    Rgba { r: c[0], g: c[1], b: c[2], a: c[3] }
}

/// Paints `shapes` (scene space) scaled into `rect`.
pub fn paint(p: &mut Painter, rect: Rect, shapes: &[Shape]) {
    let (sx, sy) = (rect.width() / W, rect.height() / H);
    let pt = |q: [f32; 2]| Pos2::new(rect.left() + q[0] * sx, rect.top() + q[1] * sy);
    let s = sx.min(sy);
    p.clip(rect, |p| {
        for shape in shapes {
            match shape {
                Shape::Rect { min, max, color: c } => p.rect_filled(Rect::from_min_max(pt(*min), pt(*max)), 0.0, color(*c)),
                Shape::Circle { center, radius, color: c } => p.circle_filled(pt(*center), radius * s, color(*c)),
                Shape::Line { a, b, width, color: c } => p.polyline(&[pt(*a), pt(*b)], width * s, color(*c)),
                Shape::Outline { points, width, color: c } => {
                    let mut pts: Vec<Pos2> = points.iter().map(|q| pt(*q)).collect();
                    pts.push(pts[0]);
                    p.polyline(&pts, width * s, color(*c));
                }
                Shape::Polygon { points, color: c } => {
                    let pts: Vec<Pos2> = points.iter().map(|q| pt(*q)).collect();
                    p.convex_polygon(&pts, color(*c));
                }
            }
        }
    });
}
