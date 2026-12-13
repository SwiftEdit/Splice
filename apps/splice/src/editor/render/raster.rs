//! Draws the frame polygons (see `splice_core::geom`) into an RGB image on
//! the CPU, the same way the viewer draws them on the GPU.

use splice_core::geom::{DrawPoly, Pt, Src};

/// A decoded picture: RGBA, `w`×`h`.
pub struct Image<'a> {
    pub w: usize,
    pub h: usize,
    pub rgba: &'a [u8],
}

impl Image<'_> {
    /// Bilinear sample at texture coordinates (0..1), clamped to the edge.
    fn sample(&self, u: f32, v: f32) -> [f32; 4] {
        let x = (u * self.w as f32 - 0.5).clamp(0.0, (self.w - 1) as f32);
        let y = (v * self.h as f32 - 0.5).clamp(0.0, (self.h - 1) as f32);
        let (x0, y0) = (x as usize, y as usize);
        let (x1, y1) = ((x0 + 1).min(self.w - 1), (y0 + 1).min(self.h - 1));
        let (fx, fy) = (x - x0 as f32, y - y0 as f32);
        let px = |x: usize, y: usize, c: usize| self.rgba[(y * self.w + x) * 4 + c] as f32;
        let mut out = [0.0; 4];
        for (c, o) in out.iter_mut().enumerate() {
            let top = px(x0, y0, c) + (px(x1, y0, c) - px(x0, y0, c)) * fx;
            let bot = px(x0, y1, c) + (px(x1, y1, c) - px(x0, y1, c)) * fx;
            *o = top + (bot - top) * fy;
        }
        out
    }
}

/// Texture mapping of a polygon as an affine map pixel → uv.
fn uv_map(poly: &DrawPoly) -> Option<[f32; 6]> {
    let (p, t) = (&poly.pts, &poly.uv);
    for i in 1..p.len().saturating_sub(1) {
        let (a, b, c) = (p[0], p[i], p[i + 1]);
        let det = (b[0] - a[0]) * (c[1] - a[1]) - (c[0] - a[0]) * (b[1] - a[1]);
        if det.abs() < 1e-6 {
            continue;
        }
        let (ta, tb, tc) = (t[0], t[i], t[i + 1]);
        let solve = |k: usize| {
            let du = [tb[k] - ta[k], tc[k] - ta[k]];
            let gx = (du[0] * (c[1] - a[1]) - du[1] * (b[1] - a[1])) / det;
            let gy = (du[1] * (b[0] - a[0]) - du[0] * (c[0] - a[0])) / det;
            (gx, gy, ta[k] - gx * a[0] - gy * a[1])
        };
        let (ux, uy, u0) = solve(0);
        let (vx, vy, v0) = solve(1);
        return Some([ux, uy, u0, vx, vy, v0]);
    }
    None
}

/// Horizontal span of a convex polygon at height `y`.
fn span(pts: &[Pt], y: f32) -> Option<(f32, f32)> {
    let mut lo = f32::MAX;
    let mut hi = f32::MIN;
    for i in 0..pts.len() {
        let (a, b) = (pts[i], pts[(i + 1) % pts.len()]);
        if (a[1] <= y && b[1] > y) || (b[1] <= y && a[1] > y) {
            let x = a[0] + (y - a[1]) / (b[1] - a[1]) * (b[0] - a[0]);
            lo = lo.min(x);
            hi = hi.max(x);
        }
    }
    (lo <= hi).then_some((lo, hi))
}

/// Draws `polys` over the RGB rows `y0..y0 + rows` of a `w`-wide frame.
pub fn draw_band(band: &mut [u8], w: usize, y0: usize, polys: &[(DrawPoly, Option<Image>)]) {
    let rows = band.len() / (w * 3);
    for (poly, img) in polys {
        let map = match (&poly.src, img) {
            (Src::Color(_), _) => None,
            (_, Some(_)) => match uv_map(poly) {
                Some(m) => Some(m),
                None => continue,
            },
            _ => continue,
        };
        let color = if let Src::Color(c) = poly.src { [c[0] * 255.0, c[1] * 255.0, c[2] * 255.0, 255.0] } else { [0.0; 4] };
        let top = poly.pts.iter().map(|p| p[1]).fold(f32::MAX, f32::min).floor().max(y0 as f32) as usize;
        let bottom = (poly.pts.iter().map(|p| p[1]).fold(f32::MIN, f32::max).ceil() as usize).min(y0 + rows);
        for y in top..bottom {
            let yc = y as f32 + 0.5;
            let Some((xl, xr)) = span(&poly.pts, yc) else { continue };
            let (x0, x1) = ((xl - 0.5).ceil().max(0.0) as usize, ((xr - 0.5).floor() + 1.0).clamp(0.0, w as f32) as usize);
            let row = &mut band[(y - y0) * w * 3..(y - y0 + 1) * w * 3];
            for x in x0..x1 {
                let xc = x as f32 + 0.5;
                let s = match (&map, img) {
                    (Some(m), Some(img)) => img.sample(m[0] * xc + m[1] * yc + m[2], m[3] * xc + m[4] * yc + m[5]),
                    _ => color,
                };
                let a = s[3] / 255.0 * poly.alpha;
                if a <= 0.0 {
                    continue;
                }
                let d = &mut row[x * 3..x * 3 + 3];
                for c in 0..3 {
                    d[c] = (d[c] as f32 + (s[c] - d[c] as f32) * a).round().clamp(0.0, 255.0) as u8;
                }
            }
        }
    }
}

/// Draws all polygons into a full RGB frame, using every CPU core.
pub fn draw(frame: &mut [u8], w: usize, h: usize, polys: &[(DrawPoly, Option<Image>)]) {
    let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16);
    let rows = h.div_ceil(threads).max(1);
    std::thread::scope(|s| {
        for (i, band) in frame.chunks_mut(rows * w * 3).enumerate() {
            s.spawn(move || draw_band(band, w, i * rows, polys));
        }
    });
}

#[cfg(test)]
mod tests {
    use super::*;
    use splice_core::geom::rect;

    #[test]
    fn textured_quad_fills_its_area() {
        let (w, h) = (64, 36);
        let rgba = vec![200u8, 100, 50, 255].repeat(4);
        let img = Image { w: 2, h: 2, rgba: &rgba };
        let poly = DrawPoly { src: Src::A, pts: rect(16.0, 9.0, 48.0, 27.0), uv: rect(0.0, 0.0, 1.0, 1.0), alpha: 1.0 };
        let mut frame = vec![0u8; w * h * 3];
        draw(&mut frame, w, h, &[(poly, Some(img))]);
        let px = |x: usize, y: usize| &frame[(y * w + x) * 3..(y * w + x) * 3 + 3];
        assert_eq!(px(32, 18), &[200, 100, 50]);
        assert_eq!(px(5, 5), &[0, 0, 0]);
        let lit = frame.chunks(3).filter(|p| p[0] > 0).count();
        assert_eq!(lit, 32 * 18);
    }
}
