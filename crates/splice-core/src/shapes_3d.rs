//! 3D transitions (cube, flip, doors). A turned picture is split into small
//! triangles, each moved exactly onto its perspective position, so the
//! viewer and the render need nothing more than flat textured triangles.

use crate::geom::{Affine, Piece, Pt, Src};
use crate::shapes::full;
use crate::TransitionKind;
use std::f32::consts::PI;

const GRID: usize = 10;

/// Perspective camera looking at the frame from `f` pixels away.
struct Cam {
    c: Pt,
    f: f32,
    /// Extra distance (pulls the scene back).
    back: f32,
}

impl Cam {
    fn project(&self, p: [f32; 3]) -> Pt {
        let s = self.f / (self.f + p[2] + self.back).max(1.0);
        [self.c[0] + p[0] * s, self.c[1] + p[1] * s]
    }
}

fn rot_y(p: [f32; 3], deg: f32) -> [f32; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    [p[0] * c + p[2] * s, p[1], -p[0] * s + p[2] * c]
}

fn rot_x(p: [f32; 3], deg: f32) -> [f32; 3] {
    let (s, c) = deg.to_radians().sin_cos();
    [p[0], p[1] * c - p[2] * s, p[1] * s + p[2] * c]
}

/// Affine map taking triangle `s` onto triangle `d`.
fn tri_map(s: [Pt; 3], d: [Pt; 3]) -> Option<Affine> {
    let (ux, uy, vx, vy) = (s[1][0] - s[0][0], s[1][1] - s[0][1], s[2][0] - s[0][0], s[2][1] - s[0][1]);
    let det = ux * vy - vx * uy;
    if det.abs() < 1e-6 {
        return None;
    }
    let to_basis = Affine { a: vy / det, b: -vx / det, c: -uy / det, d: ux / det, tx: 0.0, ty: 0.0 };
    let to_basis = Affine::translate(-s[0][0], -s[0][1]).then(to_basis);
    let (px, py, qx, qy) = (d[1][0] - d[0][0], d[1][1] - d[0][1], d[2][0] - d[0][0], d[2][1] - d[0][1]);
    Some(to_basis.then(Affine { a: px, b: qx, c: py, d: qy, tx: d[0][0], ty: d[0][1] }))
}

fn area(p: &[Pt]) -> f32 {
    (0..p.len()).map(|i| p[i][0] * p[(i + 1) % p.len()][1] - p[(i + 1) % p.len()][0] * p[i][1]).sum::<f32>() * 0.5
}

/// One picture placed in 3D by `place` (frame point → 3D, centre-relative),
/// drawn as triangles. Back-facing pictures are skipped. `shade` darkens.
fn face(out: &mut Vec<Piece>, src: Src, w: f32, h: f32, cam: &Cam, (alpha, shade): (f32, f32), place: impl Fn(f32, f32) -> [f32; 3]) {
    let corners = [[0.0, 0.0], [w, 0.0], [w, h], [0.0, h]].map(|p: Pt| cam.project(place(p[0], p[1])));
    if area(&corners) < 1.0 || alpha <= 0.0 {
        return;
    }
    let at = |i: usize, j: usize| {
        let s = [w * i as f32 / GRID as f32, h * j as f32 / GRID as f32];
        (s, cam.project(place(s[0], s[1])))
    };
    for i in 0..GRID {
        for j in 0..GRID {
            let (a, b, c, d) = (at(i, j), at(i + 1, j), at(i + 1, j + 1), at(i, j + 1));
            for tri in [[a, b, c], [a, c, d]] {
                if let Some(m) = tri_map(tri.map(|v| v.0), tri.map(|v| v.1)) {
                    out.push(Piece { src, clip: Some(tri.map(|v| v.0).to_vec()), m, alpha });
                }
            }
        }
    }
    if shade > 0.01 {
        out.push(Piece { src: Src::Color([0.0; 3]), clip: Some(corners.to_vec()), m: Affine::IDENTITY, alpha: shade * alpha });
    }
}

pub fn pieces(kind: TransitionKind, t: f32, w: f32, h: f32) -> Vec<Piece> {
    use TransitionKind::*;
    let tc = t.clamp(0.0, 1.0);
    let bell = (PI * tc).sin();
    let c = [w * 0.5, h * 0.5];
    let mut v = Vec::new();
    let cam = |back: f32| Cam { c, f: 2.0 * w.max(h), back };
    match kind {
        CubeLeft | CubeRight | CubeUp | CubeDown => {
            let horizontal = matches!(kind, CubeLeft | CubeRight);
            let d = if horizontal { w * 0.5 } else { h * 0.5 };
            let cam = cam(d + bell * d * 0.8);
            let ang = 90.0 * tc * if matches!(kind, CubeLeft | CubeDown) { 1.0 } else { -1.0 };
            let turn = |p: [f32; 3]| if horizontal { rot_y(p, ang) } else { rot_x(p, ang) };
            let a = |x: f32, y: f32| turn([x - c[0], y - c[1], -d]);
            let b = |x: f32, y: f32| {
                let (u, vv) = (x - c[0], y - c[1]);
                turn(match kind {
                    CubeLeft => [d, vv, u],
                    CubeRight => [-d, vv, -u],
                    CubeUp => [u, d, vv],
                    _ => [u, -d, -vv],
                })
            };
            let shade = |k: f32| 0.55 * (1.0 - (k * PI * 0.5).cos());
            // Farther face first.
            let (fa, fb) = (shade(tc), shade(1.0 - tc));
            if tc < 0.5 {
                face(&mut v, Src::B, w, h, &cam, (1.0, fb), b);
                face(&mut v, Src::A, w, h, &cam, (1.0, fa), a);
            } else {
                face(&mut v, Src::A, w, h, &cam, (1.0, fa), a);
                face(&mut v, Src::B, w, h, &cam, (1.0, fb), b);
            }
        }
        FlipH | FlipV => {
            let cam = cam(bell * w.max(h) * 0.35);
            let ang = 180.0 * tc;
            let (src, a) = if ang < 90.0 { (Src::A, ang) } else { (Src::B, ang - 180.0) };
            let shade = 0.5 * (a.abs() / 90.0);
            face(&mut v, src, w, h, &cam, (1.0, shade), |x, y| {
                let p = [x - c[0], y - c[1], 0.0];
                if kind == FlipH { rot_y(p, a) } else { rot_x(p, a) }
            });
        }
        DoorOpen | DoorClose | FallBack | SwingIn => {
            let cam = cam(0.0);
            let (under, over) = if matches!(kind, DoorOpen | FallBack) { (Src::B, Src::A) } else { (Src::A, Src::B) };
            let k = if under == Src::B { tc } else { 1.0 - tc };
            v.push(full(under, 1.0));
            // At 90 degrees the picture would still show as a side wall: fade it.
            let alpha = 1.0 - crate::shapes::smooth(0.7, 1.0, k);
            face(&mut v, over, w, h, &cam, (alpha, 0.5 * k), |x, y| match kind {
                DoorOpen => {
                    let p = rot_y([x, y - c[1], 0.0], -90.0 * k);
                    [p[0] - c[0], p[1], p[2]]
                }
                DoorClose => {
                    let p = rot_y([x - w, y - c[1], 0.0], 90.0 * k);
                    [p[0] + c[0], p[1], p[2]]
                }
                FallBack => {
                    let p = rot_x([x - c[0], y - h, 0.0], -90.0 * k);
                    [p[0], p[1] + c[1], p[2]]
                }
                _ => {
                    let p = rot_x([x - c[0], y, 0.0], 90.0 * k);
                    [p[0], p[1] - c[1], p[2]]
                }
            });
        }
        _ => v.push(full(Src::B, 1.0)),
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn triangle_map_is_exact() {
        let s = [[0.0, 0.0], [10.0, 0.0], [0.0, 10.0]];
        let d = [[5.0, 5.0], [25.0, 8.0], [3.0, 30.0]];
        let m = tri_map(s, d).unwrap();
        for i in 0..3 {
            let p = m.apply(s[i]);
            assert!((p[0] - d[i][0]).abs() < 1e-3 && (p[1] - d[i][1]).abs() < 1e-3);
        }
    }
}
