//! Immediate drawing inside a GPUI `canvas`, with egui-style geometry
//! (`Rect`, `Pos2`, `Align2` from emath), so custom-drawn panels keep the
//! exact pixel geometry of the egui version.

use super::fonts::FontId;
use egui::emath::{Align, Align2, Pos2, Rect, Vec2};
use gpui::{
    point, px, size, App, Background, BorderStyle, Bounds, Corners, Edges, Hsla, PathBuilder, Pixels, Point, RenderImage, ShapedLine, SharedString,
    TextAlign, TextRun, Window,
};
use std::sync::Arc;

pub fn bounds(r: Rect) -> Bounds<Pixels> {
    Bounds { origin: point(px(r.min.x), px(r.min.y)), size: size(px(r.width().max(0.0)), px(r.height().max(0.0))) }
}

pub fn rect(b: Bounds<Pixels>) -> Rect {
    Rect::from_min_size(Pos2::new(f32::from(b.origin.x), f32::from(b.origin.y)), Vec2::new(f32::from(b.size.width), f32::from(b.size.height)))
}

pub fn pt(p: Pos2) -> Point<Pixels> {
    point(px(p.x), px(p.y))
}

pub fn pos(p: Point<Pixels>) -> Pos2 {
    Pos2::new(f32::from(p.x), f32::from(p.y))
}

/// Shapes one line of text (no wrapping).
pub fn shape(window: &Window, text: impl Into<SharedString>, font: &FontId, color: impl Into<Hsla>) -> ShapedLine {
    let text: SharedString = text.into();
    let run = TextRun { len: text.len(), font: font.font.clone(), color: color.into(), background_color: None, underline: None, strikethrough: None };
    window.text_system().shape_line(text, px(font.size), &[run], None)
}

/// Width and row height of `text`.
pub fn measure(window: &Window, text: &str, font: &FontId) -> Vec2 {
    let line = shape(window, text.to_string(), font, gpui::black());
    Vec2::new(f32::from(line.width), font.row_height())
}

/// `text` cut with "…" so it fits `max_width` (unchanged if it already fits).
pub fn elide(window: &Window, text: &str, font: &FontId, max_width: f32) -> String {
    if measure(window, text, font).x <= max_width {
        return text.to_string();
    }
    let chars: Vec<char> = text.chars().collect();
    let (mut lo, mut hi) = (0usize, chars.len());
    while lo < hi {
        let mid = (lo + hi).div_ceil(2);
        let s: String = chars[..mid].iter().chain(std::iter::once(&'…')).collect();
        if measure(window, &s, font).x <= max_width {
            lo = mid;
        } else {
            hi = mid - 1;
        }
    }
    chars[..lo].iter().chain(std::iter::once(&'…')).collect()
}

/// Paint calls for one canvas.
pub struct Painter<'a> {
    pub window: &'a mut Window,
    pub cx: &'a mut App,
}

impl<'a> Painter<'a> {
    pub fn new(window: &'a mut Window, cx: &'a mut App) -> Self {
        Self { window, cx }
    }

    pub fn rect_filled(&mut self, r: Rect, radius: f32, color: impl Into<Background>) {
        if r.width() <= 0.0 || r.height() <= 0.0 {
            return;
        }
        self.window.paint_quad(gpui::fill(bounds(r), color).corner_radii(px(radius)));
    }

    /// Stroke drawn inside `r` (egui `StrokeKind::Inside`).
    pub fn rect_stroke(&mut self, r: Rect, radius: f32, width: f32, color: impl Into<Hsla>) {
        self.window.paint_quad(gpui::quad(
            bounds(r),
            Corners::all(px(radius)),
            gpui::transparent_black(),
            Edges::all(px(width)),
            color.into(),
            BorderStyle::Solid,
        ));
    }

    /// Rect with both fill and inner stroke.
    pub fn rect(&mut self, r: Rect, radius: f32, fill: impl Into<Background>, width: f32, stroke: impl Into<Hsla>) {
        self.window.paint_quad(gpui::quad(bounds(r), Corners::all(px(radius)), fill, Edges::all(px(width)), stroke.into(), BorderStyle::Solid));
    }

    pub fn circle_filled(&mut self, c: Pos2, r: f32, color: impl Into<Background>) {
        self.rect_filled(Rect::from_center_size(c, Vec2::splat(r * 2.0)), r, color);
    }

    pub fn circle_stroke(&mut self, c: Pos2, r: f32, width: f32, color: impl Into<Hsla>) {
        self.rect_stroke(Rect::from_center_size(c, Vec2::splat(r * 2.0 + width)), r + width * 0.5, width, color);
    }

    /// Line of `width`; horizontal and vertical lines are plain quads.
    pub fn line_segment(&mut self, [a, b]: [Pos2; 2], width: f32, color: impl Into<Hsla>) {
        let color = color.into();
        let h = width * 0.5;
        if a.y == b.y {
            let r = Rect::from_min_max(Pos2::new(a.x.min(b.x), a.y - h), Pos2::new(a.x.max(b.x), a.y + h));
            self.rect_filled(r, 0.0, color);
        } else if a.x == b.x {
            let r = Rect::from_min_max(Pos2::new(a.x - h, a.y.min(b.y)), Pos2::new(a.x + h, a.y.max(b.y)));
            self.rect_filled(r, 0.0, color);
        } else {
            self.polyline(&[a, b], width, color);
        }
    }

    pub fn polyline(&mut self, points: &[Pos2], width: f32, color: impl Into<Hsla>) {
        if points.len() < 2 {
            return;
        }
        let mut b = PathBuilder::stroke(px(width));
        b.move_to(pt(points[0]));
        for p in &points[1..] {
            b.line_to(pt(*p));
        }
        if let Ok(path) = b.build() {
            self.window.paint_path(path, color.into());
        }
    }

    pub fn convex_polygon(&mut self, points: &[Pos2], fill: impl Into<Background>) {
        if points.len() < 3 {
            return;
        }
        let mut b = PathBuilder::fill();
        b.move_to(pt(points[0]));
        for p in &points[1..] {
            b.line_to(pt(*p));
        }
        b.close();
        if let Ok(path) = b.build() {
            self.window.paint_path(path, fill);
        }
    }

    /// Paints `text` anchored at `pos`; returns the rect it covers.
    pub fn text(&mut self, pos: Pos2, align: Align2, text: impl Into<SharedString>, font: &FontId, color: impl Into<Hsla>) -> Rect {
        let line = shape(self.window, text, font, color);
        let size = Vec2::new(f32::from(line.width), font.row_height());
        let r = anchor(align, pos, size);
        let _ = line.paint(pt(r.min), px(size.y), TextAlign::Left, None, self.window, self.cx);
        r
    }

    /// Like [`Self::text`], cut with "…" so it never exceeds `max_width`.
    pub fn text_fit(&mut self, pos: Pos2, align: Align2, text: &str, font: &FontId, color: impl Into<Hsla>, max_width: f32) -> Rect {
        let fitted = elide(self.window, text, font, max_width.max(1.0));
        self.text(pos, align, fitted, font, color)
    }

    /// Draws the whole image stretched into `r`.
    pub fn image(&mut self, image: &Arc<RenderImage>, r: Rect, radius: f32) {
        let b = bounds(r);
        let _ = self.window.paint_image(b, b, Corners::all(px(radius)), image.clone(), 0, false);
    }

    /// Draws the image placed at `image_rect`, visible only inside `clip`.
    pub fn image_clipped(&mut self, image: &Arc<RenderImage>, image_rect: Rect, clip: Rect) {
        let _ = self.window.paint_image(bounds(clip), bounds(image_rect), Corners::default(), image.clone(), 0, false);
    }

    /// Horizontal gradient through `stops` (evenly spaced).
    pub fn gradient_h(&mut self, r: Rect, stops: &[Hsla]) {
        let n = stops.len().saturating_sub(1).max(1);
        let w = r.width() / n as f32;
        for i in 0..n {
            let seg = Rect::from_min_size(Pos2::new(r.left() + w * i as f32, r.top()), Vec2::new(w + 0.5, r.height()));
            let (a, b) = (stops[i], stops[(i + 1).min(stops.len() - 1)]);
            let bg = gpui::linear_gradient(90.0, gpui::linear_color_stop(a, 0.0), gpui::linear_color_stop(b, 1.0));
            self.rect_filled(seg.intersect(r), 0.0, bg);
        }
    }

    /// Runs `f` with drawing clipped to `r`.
    pub fn clip<R>(&mut self, r: Rect, f: impl FnOnce(&mut Painter) -> R) -> R {
        let mask = gpui::ContentMask { bounds: bounds(r) };
        let cx = &mut *self.cx;
        self.window.with_content_mask(Some(mask), |window| f(&mut Painter::new(window, cx)))
    }
}

/// egui `Align2::anchor_size`.
pub fn anchor(align: Align2, pos: Pos2, size: Vec2) -> Rect {
    let x = match align.x() {
        Align::Min => pos.x,
        Align::Center => pos.x - size.x * 0.5,
        Align::Max => pos.x - size.x,
    };
    let y = match align.y() {
        Align::Min => pos.y,
        Align::Center => pos.y - size.y * 0.5,
        Align::Max => pos.y - size.y,
    };
    Rect::from_min_size(Pos2::new(x, y), size)
}

/// A full-size canvas that paints with `f(painter, rect)`.
pub fn paint_canvas(f: impl FnOnce(&mut Painter, Rect) + 'static) -> gpui::Canvas<()> {
    gpui::canvas(|_, _, _| (), move |b, (), window, cx| f(&mut Painter::new(window, cx), rect(b)))
}
