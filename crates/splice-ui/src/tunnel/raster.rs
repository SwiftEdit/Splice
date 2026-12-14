//! Renders a whole tunnel frame (scene + atmosphere) into one opaque RGBA
//! image on the CPU, for frontends that show it as a single picture.
//! GPUI's renderer leaves see-through pixels where a full-window
//! translucent image lies over faint shapes, so the GPUI splash composites
//! here, on a worker thread, instead of layering images on the GPU.

use super::atmosphere::Layer;
use super::{Shape, H, W};
use resvg::tiny_skia::{
    Color, FillRule, FilterQuality, LineCap, LineJoin, Paint, PathBuilder, Pixmap, PixmapPaint, Rect, Stroke, Transform,
};

/// The atmosphere layer as a premultiplied pixmap (convert once, reuse).
pub fn atmosphere_pixmap(layer: &Layer) -> Option<Pixmap> {
    let mut pm = Pixmap::new(layer.width, layer.height)?;
    for (dst, src) in pm.data_mut().chunks_exact_mut(4).zip(layer.rgba.chunks_exact(4)) {
        let a = u16::from(src[3]);
        let pre = |c: u8| ((u16::from(c) * a + 127) / 255) as u8;
        dst.copy_from_slice(&[pre(src[0]), pre(src[1]), pre(src[2]), src[3]]);
    }
    Some(pm)
}

fn paint(c: [f32; 4]) -> Paint<'static> {
    let mut p = Paint::default();
    p.set_color(Color::from_rgba(c[0], c[1], c[2], c[3]).unwrap_or(Color::BLACK));
    p.anti_alias = true;
    p
}

/// `shapes` and `atmosphere` at `width` × `height` pixels; RGBA, opaque.
pub fn render(shapes: &[Shape], atmosphere: Option<&Pixmap>, width: u32, height: u32) -> Option<Vec<u8>> {
    let mut pm = Pixmap::new(width.max(1), height.max(1))?;
    let (sx, sy) = (width as f32 / W, height as f32 / H);
    let tf = Transform::from_scale(sx, sy);
    let circle = |pm: &mut Pixmap, c: [f32; 2], r: f32, color: [f32; 4]| {
        if let Some(path) = PathBuilder::from_circle(c[0], c[1], r) {
            pm.fill_path(&path, &paint(color), FillRule::Winding, tf, None);
        }
    };
    // The transform scales strokes too, so widths stay in scene units.
    let stroke = |width: f32| Stroke { width, line_cap: LineCap::Round, line_join: LineJoin::Round, ..Stroke::default() };
    for shape in shapes {
        match shape {
            Shape::Rect { min, max, color } => {
                if let Some(r) = Rect::from_ltrb(min[0], min[1], max[0], max[1]) {
                    pm.fill_rect(r, &paint(*color), tf, None);
                }
            }
            Shape::Circle { center, radius, color } => circle(&mut pm, *center, *radius, *color),
            Shape::Glow { center, radius, steps, color } => {
                for i in 0..*steps {
                    circle(&mut pm, *center, radius * (1.0 - f32::from(i) / f32::from(*steps)), *color);
                }
            }
            Shape::Line { a, b, width, color } => {
                let mut pb = PathBuilder::new();
                pb.move_to(a[0], a[1]);
                pb.line_to(b[0], b[1]);
                if let Some(path) = pb.finish() {
                    pm.stroke_path(&path, &paint(*color), &stroke(*width), tf, None);
                }
            }
            Shape::Outline { points, width, color } => {
                if let Some(path) = polygon(points) {
                    pm.stroke_path(&path, &paint(*color), &stroke(*width), tf, None);
                }
            }
            Shape::Polygon { points, color } => {
                if let Some(path) = polygon(points) {
                    pm.fill_path(&path, &paint(*color), FillRule::Winding, tf, None);
                }
            }
        }
    }
    if let Some(a) = atmosphere {
        let k = Transform::from_scale(width as f32 / a.width() as f32, height as f32 / a.height() as f32);
        pm.draw_pixmap(0, 0, a.as_ref(), &PixmapPaint { quality: FilterQuality::Bilinear, ..PixmapPaint::default() }, k, None);
    }
    // Opaque (the scene starts with its background), so premultiplied
    // equals straight alpha.
    Some(pm.take())
}

fn polygon(points: &[[f32; 2]]) -> Option<resvg::tiny_skia::Path> {
    let (first, rest) = points.split_first()?;
    let mut pb = PathBuilder::new();
    pb.move_to(first[0], first[1]);
    rest.iter().for_each(|p| pb.line_to(p[0], p[1]));
    pb.close();
    pb.finish()
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn frames_are_opaque() {
        let scene = super::super::Scene::new(3);
        let atmo = atmosphere_pixmap(&super::super::atmosphere::render(3));
        let px = render(&scene.shapes(), atmo.as_ref(), 340, 200).unwrap();
        assert_eq!(px.len(), 340 * 200 * 4);
        assert!(px.chunks_exact(4).all(|p| p[3] == 255));
    }
}
