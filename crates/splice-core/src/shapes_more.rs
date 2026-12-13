//! Geometry of the newer transitions: shapes, extra wipes and slides, and
//! the simple blends under the effect-based ones (see `transition_fx`).

use crate::geom::{circle, clip_poly, half_plane, rect, Affine, Piece, Pt, Src};
use crate::shapes::{clipped, full, moved, smooth};
use crate::TransitionKind;
use std::f32::consts::{FRAC_1_SQRT_2, PI};

/// Random number in 0..1 for grid cells and glitch steps.
pub(crate) fn rand(a: i64, b: i64) -> f32 {
    let mut h = (a as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (b as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

fn over(pieces: impl IntoIterator<Item = Vec<Pt>>) -> Vec<Piece> {
    let mut v = vec![full(Src::A, 1.0)];
    v.extend(pieces.into_iter().filter(|p| p.len() >= 3).map(|p| clipped(Src::B, p)));
    v
}

pub fn pieces(kind: TransitionKind, t: f32, w: f32, h: f32) -> Vec<Piece> {
    use Src::{A, B};
    use TransitionKind::*;
    let tc = t.clamp(0.0, 1.0);
    let c = [w * 0.5, h * 0.5];
    let hd = w.hypot(h) * 0.5;
    let scale = |s: f32| Affine::about(c, Affine::scale(s, s));
    match kind {
        GreyFade | RgbSplit | Ripple | Wave | FilmBurn | LightLeak => vec![full(A, 1.0), full(B, smooth(0.3, 0.7, tc))],
        Swirl => vec![full(A, 1.0), full(B, smooth(0.35, 0.65, tc))],
        BlurDissolve => vec![full(A, 1.0), full(B, tc)],
        DitherDissolve | LumaFade if tc <= 0.0 => vec![full(A, 1.0)],
        DitherDissolve | LumaFade => vec![full(A, 1.0), full(B, 1.0)],
        LightFlash | Shake => vec![full(A, 1.0), full(B, smooth(0.45, 0.55, tc))],
        Pixelate => vec![full(A, 1.0), full(B, if tc >= 0.5 { 1.0 } else { 0.0 })],
        Glitch => {
            let show = rand((tc * 24.0).floor() as i64, 91) < smooth(0.2, 0.8, tc);
            vec![full(A, 1.0), full(B, if show || tc >= 1.0 { 1.0 } else { 0.0 })]
        }
        ZoomBlurIn => vec![moved(A, scale(1.0 + smooth(0.0, 0.5, tc)), 1.0), moved(B, scale(1.0 + 0.6 * (1.0 - tc)), smooth(0.4, 0.6, tc))],
        ZoomBlurOut => vec![moved(B, scale(1.0 + 0.5 * (1.0 - tc)), 1.0), moved(A, scale(1.0 - 0.5 * tc), 1.0 - smooth(0.3, 0.7, tc))],
        SpinBlur => {
            let s = 1.0 + 1.1 * (PI * tc).sin();
            let spin = |deg: f32| Affine::about(c, Affine::rotate(deg).then(Affine::scale(s, s)));
            vec![moved(A, spin(180.0 * t), 1.0), moved(B, spin(-180.0 * (1.0 - t)), smooth(0.45, 0.55, tc))]
        }
        WhipLeft | WhipRight | WhipUp | WhipDown => {
            let (dx, dy) = match kind {
                WhipLeft => (-w, 0.0),
                WhipRight => (w, 0.0),
                WhipUp => (0.0, -h),
                _ => (0.0, h),
            };
            vec![moved(A, Affine::translate(dx * t, dy * t), 1.0), moved(B, Affine::translate(-dx * (1.0 - t), -dy * (1.0 - t)), 1.0)]
        }
        Swap => {
            let s = (PI * tc).sin();
            let place = |dir: f32| Affine::about(c, Affine::scale(1.0 - 0.3 * s, 1.0 - 0.3 * s)).then(Affine::translate(dir * 0.32 * w * s, 0.0));
            let (a, b) = (moved(A, place(-1.0), 1.0), moved(B, place(1.0), 1.0));
            if tc < 0.5 { vec![b, a] } else { vec![a, b] }
        }
        BandWipe => over((0..8).map(|i| {
            let (y0, y1) = (h * i as f32 / 8.0, h * (i + 1) as f32 / 8.0);
            if i % 2 == 0 { rect(-1.0, y0, w * tc, y1) } else { rect(w * (1.0 - tc), y0, w + 1.0, y1) }
        })),
        RadialWipe => over(sweep([0.0, 0.0], 0.0, 90.0 * tc, hd * 2.5)),
        ZigZag => {
            let (n, td) = (8, w * 0.06);
            let tw = h / n as f32;
            let e = -td + tc * (w + td);
            let mut v = vec![rect(-w, -h, e, 2.0 * h)];
            v.extend((0..n).map(|i| {
                let y0 = i as f32 * tw;
                vec![[e, y0], [e + td, y0 + tw * 0.5], [e, y0 + tw]]
            }));
            over(v)
        }
        Stripes => {
            let n = 12;
            let len = (w + h) * FRAC_1_SQRT_2;
            let sp = len / n as f32;
            over((0..n).map(|i| {
                let k = ((tc - i as f32 / n as f32 * 0.5) / 0.5).clamp(0.0, 1.0);
                let d0 = i as f32 * sp;
                let big = 4.0 * (w + h);
                clip_poly(&half_plane([FRAC_1_SQRT_2, FRAC_1_SQRT_2], d0 + k * (sp + 1.0), big), &half_plane([-FRAC_1_SQRT_2, -FRAC_1_SQRT_2], -d0, big))
            }))
        }
        Heart => heart(c, tc * hd * 1.75),
        Star => star(c, tc * hd * 3.3),
        Hexagon => over([circle(c, tc * hd * 1.16, 6)]),
        Triangle => {
            let r = tc * hd * 2.05;
            over([[-90.0f32, 30.0, 150.0].iter().map(|a| [c[0] + r * a.to_radians().cos(), c[1] + r * a.to_radians().sin()]).collect()])
        }
        Plus => {
            let (l, th) = (tc * hd * 2.0, tc * hd * 0.75);
            over([rect(c[0] - l, c[1] - th, c[0] + l, c[1] + th), rect(c[0] - th, c[1] - l, c[0] + th, c[1] + l)])
        }
        Eye => {
            let r = w.max(h);
            let o = tc * r;
            over([clip_poly(&circle([c[0], c[1] - r + o], r, 96), &circle([c[0], c[1] + r - o], r, 96))])
        }
        Dots | DiamondGrid => grid(kind == Dots, tc, w, h),
        RandomBlocks => {
            let (cols, rows) = (12, ((12.0 * h / w).round() as i64).max(1));
            let (cw, ch) = (w / cols as f32, h / rows as f32);
            over((0..cols).flat_map(|i| (0..rows).map(move |j| (i, j))).filter(|&(i, j)| rand(i, j * 31 + 7) < tc).map(|(i, j)| rect(i as f32 * cw - 0.5, j as f32 * ch - 0.5, (i + 1) as f32 * cw + 0.5, (j + 1) as f32 * ch + 0.5)))
        }
        _ => crate::shapes_3d::pieces(kind, t, w, h),
    }
}

/// Wedges from `c` between two angles (degrees, clockwise from +x).
fn sweep(c: Pt, a0: f32, a1: f32, r: f32) -> Vec<Vec<Pt>> {
    let dir = |deg: f32| [c[0] + r * deg.to_radians().cos(), c[1] + r * deg.to_radians().sin()];
    let mut out = Vec::new();
    let mut a = a0;
    while a < a1 - 1e-3 {
        let b = (a + 30.0).min(a1);
        out.push(vec![c, dir(a), dir(b)]);
        a = b;
    }
    out
}

fn heart(c: Pt, r: f32) -> Vec<Piece> {
    let o = [c[0], c[1] - 0.1 * r];
    let at = |x: f32, y: f32| [o[0] + x * r, o[1] + y * r];
    over([circle(at(-0.5, -0.25), 0.56 * r, 48), circle(at(0.5, -0.25), 0.56 * r, 48), vec![at(-1.03, -0.12), at(1.03, -0.12), at(0.0, 1.1)]])
}

fn star(c: Pt, r: f32) -> Vec<Piece> {
    let pt = |deg: f32, rad: f32| [c[0] + rad * deg.to_radians().cos(), c[1] + rad * deg.to_radians().sin()];
    let inner: Vec<Pt> = (0..5).map(|i| pt(-54.0 + 72.0 * i as f32, 0.382 * r)).collect();
    let mut parts = vec![inner.clone()];
    parts.extend((0..5).map(|i| vec![inner[(i + 4) % 5], pt(-90.0 + 72.0 * i as f32, r), inner[i]]));
    over(parts)
}

fn grid(dots: bool, t: f32, w: f32, h: f32) -> Vec<Piece> {
    let cols = 10;
    let rows = ((10.0 * h / w).round() as usize).max(1);
    let (cw, ch) = (w / cols as f32, h / rows as f32);
    let far = (w * 0.5).hypot(h * 0.5);
    let mut parts = Vec::new();
    for i in 0..cols {
        for j in 0..rows {
            let p = [(i as f32 + 0.5) * cw, (j as f32 + 0.5) * ch];
            let delay = (p[0] - w * 0.5).hypot(p[1] - h * 0.5) / far * 0.5;
            let k = ((t - delay) / 0.5).clamp(0.0, 1.0);
            if k <= 0.0 {
                continue;
            }
            parts.push(if dots {
                circle(p, k * cw.hypot(ch) * 0.5 * 1.06, 24)
            } else {
                let (rx, ry) = (k * cw * 1.02, k * ch * 1.02);
                vec![[p[0], p[1] - ry], [p[0] + rx, p[1]], [p[0], p[1] + ry], [p[0] - rx, p[1]]]
            });
        }
    }
    over(parts)
}
