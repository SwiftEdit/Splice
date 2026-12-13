//! 2D geometry shared by the viewer and the export renderer: affine
//! transforms, convex polygon clipping and the textured polygons a frame is
//! drawn from. Coordinates are timeline pixels, y pointing down.

use crate::{Clip, MediaInfo};

pub type Pt = [f32; 2];

/// x' = a·x + b·y + tx, y' = c·x + d·y + ty
#[derive(Clone, Copy, Debug, PartialEq)]
pub struct Affine {
    pub a: f32,
    pub b: f32,
    pub c: f32,
    pub d: f32,
    pub tx: f32,
    pub ty: f32,
}

impl Affine {
    pub const IDENTITY: Affine = Affine { a: 1.0, b: 0.0, c: 0.0, d: 1.0, tx: 0.0, ty: 0.0 };

    pub fn translate(x: f32, y: f32) -> Self {
        Self { tx: x, ty: y, ..Self::IDENTITY }
    }

    pub fn scale(sx: f32, sy: f32) -> Self {
        Self { a: sx, d: sy, ..Self::IDENTITY }
    }

    /// Clockwise on screen (y down) for positive degrees.
    pub fn rotate(deg: f32) -> Self {
        let (s, c) = deg.to_radians().sin_cos();
        Self { a: c, b: -s, c: s, d: c, tx: 0.0, ty: 0.0 }
    }

    /// `self` first, then `next`.
    pub fn then(self, n: Affine) -> Affine {
        Affine {
            a: n.a * self.a + n.b * self.c,
            b: n.a * self.b + n.b * self.d,
            c: n.c * self.a + n.d * self.c,
            d: n.c * self.b + n.d * self.d,
            tx: n.a * self.tx + n.b * self.ty + n.tx,
            ty: n.c * self.tx + n.d * self.ty + n.ty,
        }
    }

    pub fn about(center: Pt, m: Affine) -> Affine {
        Affine::translate(-center[0], -center[1]).then(m).then(Affine::translate(center[0], center[1]))
    }

    pub fn apply(&self, p: Pt) -> Pt {
        [self.a * p[0] + self.b * p[1] + self.tx, self.c * p[0] + self.d * p[1] + self.ty]
    }

    pub fn inverse(&self) -> Affine {
        let det = self.a * self.d - self.b * self.c;
        let k = if det.abs() < 1e-12 { 0.0 } else { 1.0 / det };
        let (a, b, c, d) = (self.d * k, -self.b * k, -self.c * k, self.a * k);
        Affine { a, b, c, d, tx: -(a * self.tx + b * self.ty), ty: -(c * self.tx + d * self.ty) }
    }
}

pub fn rect(x0: f32, y0: f32, x1: f32, y1: f32) -> Vec<Pt> {
    vec![[x0, y0], [x1, y0], [x1, y1], [x0, y1]]
}

pub fn circle(c: Pt, r: f32, n: usize) -> Vec<Pt> {
    (0..n).map(|i| i as f32 / n as f32 * std::f32::consts::TAU).map(|a| [c[0] + r * a.cos(), c[1] + r * a.sin()]).collect()
}

fn cross(o: Pt, a: Pt, b: Pt) -> f32 {
    (a[0] - o[0]) * (b[1] - o[1]) - (a[1] - o[1]) * (b[0] - o[0])
}

fn area2(p: &[Pt]) -> f32 {
    (0..p.len()).map(|i| cross([0.0, 0.0], p[i], p[(i + 1) % p.len()])).sum()
}

/// Intersection of a polygon with a convex polygon (Sutherland–Hodgman).
pub fn clip_poly(subject: &[Pt], clipper: &[Pt]) -> Vec<Pt> {
    let a = area2(clipper);
    if a.abs() < 1e-6 {
        return Vec::new();
    }
    let mut out = subject.to_vec();
    let sign = a.signum();
    for i in 0..clipper.len() {
        let (e0, e1) = (clipper[i], clipper[(i + 1) % clipper.len()]);
        let inside = |p: Pt| cross(e0, e1, p) * sign >= 0.0;
        let input = std::mem::take(&mut out);
        for j in 0..input.len() {
            let (p, q) = (input[j], input[(j + 1) % input.len()]);
            let (pin, qin) = (inside(p), inside(q));
            if pin {
                out.push(p);
            }
            if pin != qin {
                let (dp, dq) = (cross(e0, e1, p), cross(e0, e1, q));
                let t = dp / (dp - dq);
                out.push([p[0] + (q[0] - p[0]) * t, p[1] + (q[1] - p[1]) * t]);
            }
        }
        if out.len() < 3 {
            return Vec::new();
        }
    }
    out
}

/// Everything on the side of the line where `n·p <= d` (n unit length).
pub fn half_plane(n: Pt, d: f32, size: f32) -> Vec<Pt> {
    let p0 = [n[0] * d, n[1] * d];
    let u = [-n[1] * size, n[0] * size];
    let back = [-n[0] * size, -n[1] * size];
    vec![[p0[0] - u[0], p0[1] - u[1]], [p0[0] + u[0], p0[1] + u[1]], [p0[0] + u[0] + back[0], p0[1] + u[1] + back[1]], [p0[0] - u[0] + back[0], p0[1] - u[1] + back[1]]]
}

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum Src {
    A,
    B,
    Color([f32; 3]),
}

/// One part of a transition: a region of a picture (in frame coordinates,
/// before `m`), moved by `m`, drawn with `alpha`.
#[derive(Clone, Debug)]
pub struct Piece {
    pub src: Src,
    pub clip: Option<Vec<Pt>>,
    pub m: Affine,
    pub alpha: f32,
}

/// Where a clip's picture sits in the frame.
#[derive(Clone, Copy, Debug)]
pub struct Picture {
    /// Texture coordinates (0..1) → frame pixels.
    pub to_frame: Affine,
    pub alpha: f32,
}

impl Picture {
    /// `t` is the clip's (animated) transform; `frame` the timeline size.
    pub fn new(t: &crate::Transform, info: &MediaInfo, frame: (f32, f32), alpha: f32) -> Self {
        let (w, h) = (info.width.max(1) as f32, info.height.max(1) as f32);
        let fit = (frame.0 / w).min(frame.1 / h) * t.zoom;
        let fx = if t.flip_h { -1.0 } else { 1.0 };
        let fy = if t.flip_v { -1.0 } else { 1.0 };
        let to_frame = Affine::translate(-0.5, -0.5)
            .then(Affine::scale(w * fit * fx, h * fit * fy))
            .then(Affine::rotate(t.rotation))
            .then(Affine::translate(frame.0 * 0.5 + t.x, frame.1 * 0.5 - t.y));
        Self { to_frame, alpha: alpha * t.opacity }
    }
}

/// A convex polygon ready to draw: positions in frame pixels, texture
/// coordinates for pictures (unused for colours).
#[derive(Clone, Debug)]
pub struct DrawPoly {
    pub src: Src,
    pub pts: Vec<Pt>,
    pub uv: Vec<Pt>,
    pub alpha: f32,
}

/// Turns transition pieces into drawable polygons for pictures `a` and `b`.
pub fn resolve(pieces: &[Piece], a: Option<&Picture>, b: Option<&Picture>, frame: (f32, f32)) -> Vec<DrawPoly> {
    let full = rect(0.0, 0.0, frame.0, frame.1);
    let mut out = Vec::with_capacity(pieces.len());
    for piece in pieces {
        let alpha = piece.alpha.clamp(0.0, 1.0);
        if alpha <= 0.002 {
            continue;
        }
        let pic = match piece.src {
            Src::A => a,
            Src::B => b,
            Src::Color(_) => None,
        };
        let (region, uv) = match (piece.src, pic) {
            (Src::Color(_), _) => {
                let r = piece.clip.as_ref().map(|c| clip_poly(&full, c)).unwrap_or(full.clone());
                let n = r.len();
                (r, vec![[0.0, 0.0]; n])
            }
            (_, Some(p)) => {
                let quad: Vec<Pt> = rect(0.0, 0.0, 1.0, 1.0).into_iter().map(|q| p.to_frame.apply(q)).collect();
                let r = match &piece.clip {
                    Some(c) => clip_poly(&quad, c),
                    None => quad,
                };
                let inv = p.to_frame.inverse();
                let uv = r.iter().map(|q| inv.apply(*q)).collect();
                (r, uv)
            }
            _ => continue,
        };
        if region.len() < 3 {
            continue;
        }
        let a = alpha * pic.map(|p| p.alpha).unwrap_or(1.0);
        out.push(DrawPoly { src: piece.src, pts: region.iter().map(|q| piece.m.apply(*q)).collect(), uv, alpha: a });
    }
    out
}

/// Picture of `clip` at clip-local frame `local`, keyframes and fades applied.
pub fn clip_picture(clip: &Clip, info: &MediaInfo, frame: (f32, f32), timeline_frame: f64) -> Picture {
    let local = timeline_frame - clip.start as f64;
    Picture::new(&clip.transform_at(local), info, frame, clip.fade_gain(timeline_frame))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn affine_inverse_and_clipping() {
        let m = Affine::rotate(30.0).then(Affine::translate(5.0, 7.0)).then(Affine::scale(2.0, 3.0));
        let p = m.inverse().apply(m.apply([3.0, -4.0]));
        assert!((p[0] - 3.0).abs() < 1e-4 && (p[1] + 4.0).abs() < 1e-4);
        let r = clip_poly(&rect(0.0, 0.0, 10.0, 10.0), &rect(5.0, -5.0, 20.0, 5.0));
        assert!((area2(&r).abs() / 2.0 - 25.0).abs() < 1e-3);
        let hp = clip_poly(&rect(0.0, 0.0, 10.0, 10.0), &half_plane([1.0, 0.0], 4.0, 100.0));
        assert!((area2(&hp).abs() / 2.0 - 40.0).abs() < 1e-3);
    }
}
