//! What each transition draws at progress `t` (already eased, 0..1).
//! Everything is built from moved and clipped copies of the two pictures,
//! so the viewer and the export draw exactly the same thing.

use crate::geom::{circle, half_plane, rect, Affine, Piece, Pt, Src};
use crate::TransitionKind;

fn full(src: Src, alpha: f32) -> Piece {
    Piece { src, clip: None, m: Affine::IDENTITY, alpha }
}

fn clipped(src: Src, clip: Vec<Pt>) -> Piece {
    Piece { src, clip: Some(clip), m: Affine::IDENTITY, alpha: 1.0 }
}

fn moved(src: Src, m: Affine, alpha: f32) -> Piece {
    Piece { src, clip: None, m, alpha }
}

fn solid(rgb: [f32; 3], alpha: f32) -> Piece {
    full(Src::Color(rgb), alpha)
}

fn smooth(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// The pieces of `kind` at progress `t` for a `w`×`h` frame, bottom first.
pub fn pieces(kind: TransitionKind, t: f32, w: f32, h: f32) -> Vec<Piece> {
    use Src::{A, B};
    use TransitionKind::*;
    let c = [w * 0.5, h * 0.5];
    let tc = t.clamp(0.0, 1.0);
    let scale = |s: f32| Affine::about(c, Affine::scale(s, s));
    let shift = |x: f32, y: f32| Affine::translate(x, y);
    match kind {
        CrossDissolve | Crossfade => vec![full(A, 1.0), full(B, tc)],
        DipToBlack | DipToWhite => {
            let col = if kind == DipToBlack { [0.0; 3] } else { [1.0; 3] };
            vec![solid(col, 1.0), full(A, 1.0 - 2.0 * tc), full(B, 2.0 * tc - 1.0)]
        }
        Flash => vec![full(A, 1.0), full(B, smooth(0.4, 0.6, tc)), solid([1.0; 3], (1.0 - (2.0 * tc - 1.0).abs()).powf(0.8))],
        WipeLeft => vec![full(A, 1.0), clipped(B, rect(w * (1.0 - t), 0.0, w, h))],
        WipeRight => vec![full(A, 1.0), clipped(B, rect(0.0, 0.0, w * t, h))],
        WipeUp => vec![full(A, 1.0), clipped(B, rect(0.0, h * (1.0 - t), w, h))],
        WipeDown => vec![full(A, 1.0), clipped(B, rect(0.0, 0.0, w, h * t))],
        SoftWipeLeft | SoftWipeRight => soft_wipe(kind == SoftWipeRight, t, w, h),
        DiagonalDown => {
            let k = std::f32::consts::FRAC_1_SQRT_2;
            vec![full(A, 1.0), clipped(B, half_plane([k, k], t * (w + h) * k, 4.0 * (w + h)))]
        }
        DiagonalUp => {
            let k = std::f32::consts::FRAC_1_SQRT_2;
            vec![full(A, 1.0), clipped(B, half_plane([k, -k], (-h + t * (w + h)) * k, 4.0 * (w + h)))]
        }
        ClockWipe => clock(tc, c, w + h),
        BlindsH => {
            let n = 8.0;
            let sh = h / n;
            let mut v = vec![full(A, 1.0)];
            v.extend((0..8).map(|i| clipped(B, rect(0.0, i as f32 * sh, w, i as f32 * sh + tc * sh))));
            v
        }
        BlindsV => {
            let sw = w / 10.0;
            let mut v = vec![full(A, 1.0)];
            v.extend((0..10).map(|i| clipped(B, rect(i as f32 * sw, 0.0, i as f32 * sw + tc * sw, h))));
            v
        }
        Checkerboard => checker(tc, w, h),
        PushLeft => vec![moved(A, shift(-t * w, 0.0), 1.0), moved(B, shift((1.0 - t) * w, 0.0), 1.0)],
        PushRight => vec![moved(A, shift(t * w, 0.0), 1.0), moved(B, shift(-(1.0 - t) * w, 0.0), 1.0)],
        PushUp => vec![moved(A, shift(0.0, -t * h), 1.0), moved(B, shift(0.0, (1.0 - t) * h), 1.0)],
        PushDown => vec![moved(A, shift(0.0, t * h), 1.0), moved(B, shift(0.0, -(1.0 - t) * h), 1.0)],
        SlideLeft => vec![full(A, 1.0), moved(B, shift((1.0 - t) * w, 0.0), 1.0)],
        SlideRight => vec![full(A, 1.0), moved(B, shift(-(1.0 - t) * w, 0.0), 1.0)],
        SlideUp => vec![full(A, 1.0), moved(B, shift(0.0, (1.0 - t) * h), 1.0)],
        SlideDown => vec![full(A, 1.0), moved(B, shift(0.0, -(1.0 - t) * h), 1.0)],
        RevealLeft => vec![full(B, 1.0), moved(A, shift(-t * w, 0.0), 1.0)],
        RevealRight => vec![full(B, 1.0), moved(A, shift(t * w, 0.0), 1.0)],
        WhipLeft | WhipRight => whip(if kind == WhipLeft { -1.0 } else { 1.0 }, tc, w),
        BandSlide => {
            let bh = h / 6.0;
            let mut v = vec![full(A, 1.0)];
            for i in 0..6 {
                let dir = if i % 2 == 0 { 1.0 } else { -1.0 };
                let band = rect(0.0, i as f32 * bh, w, (i + 1) as f32 * bh);
                v.push(Piece { src: B, clip: Some(band), m: shift(dir * (1.0 - t) * w, 0.0), alpha: 1.0 });
            }
            v
        }
        IrisRound => vec![full(A, 1.0), clipped(B, circle(c, t.max(0.0) * (w.hypot(h) * 0.5), 96))],
        CircleClose => vec![full(B, 1.0), clipped(A, circle(c, (1.0 - t).max(0.0) * (w.hypot(h) * 0.5), 96))],
        IrisBox => vec![full(A, 1.0), clipped(B, rect(c[0] * (1.0 - t), c[1] * (1.0 - t), c[0] * (1.0 + t), c[1] * (1.0 + t)))],
        IrisDiamond => {
            let (rx, ry) = (t.max(0.0) * w, t.max(0.0) * h);
            vec![full(A, 1.0), clipped(B, vec![[c[0], c[1] - ry], [c[0] + rx, c[1]], [c[0], c[1] + ry], [c[0] - rx, c[1]]])]
        }
        BarnDoorH => vec![
            full(B, 1.0),
            Piece { src: A, clip: Some(rect(-w, -h, c[0], 2.0 * h)), m: shift(-t * c[0], 0.0), alpha: 1.0 },
            Piece { src: A, clip: Some(rect(c[0], -h, 2.0 * w, 2.0 * h)), m: shift(t * c[0], 0.0), alpha: 1.0 },
        ],
        BarnDoorV => vec![
            full(B, 1.0),
            Piece { src: A, clip: Some(rect(-w, -h, 2.0 * w, c[1])), m: shift(0.0, -t * c[1]), alpha: 1.0 },
            Piece { src: A, clip: Some(rect(-w, c[1], 2.0 * w, 2.0 * h)), m: shift(0.0, t * c[1]), alpha: 1.0 },
        ],
        SplitH => vec![full(A, 1.0), clipped(B, rect(c[0] * (1.0 - t), -h, c[0] * (1.0 + t), 2.0 * h))],
        SplitV => vec![full(A, 1.0), clipped(B, rect(-w, c[1] * (1.0 - t), 2.0 * w, c[1] * (1.0 + t)))],
        ZoomIn => vec![moved(B, scale(0.5 + 0.5 * t), smooth(0.0, 0.7, tc)), moved(A, scale(1.0 + 1.5 * t), 1.0 - tc)],
        ZoomOut => vec![moved(A, scale(1.0 - 0.4 * t), 1.0 - tc), moved(B, scale(1.6 - 0.6 * t), smooth(0.0, 0.8, tc))],
        Spin => {
            let mut v = Vec::new();
            if tc < 0.5 {
                v.push(moved(A, Affine::about(c, Affine::rotate(t * 180.0).then(Affine::scale(1.0 - 2.0 * tc, 1.0 - 2.0 * tc))), 1.0));
            } else {
                let s = 2.0 * tc - 1.0;
                v.push(moved(B, Affine::about(c, Affine::rotate(-(1.0 - t) * 180.0).then(Affine::scale(s, s))), 1.0));
            }
            v
        }
        SpinZoom => vec![
            moved(A, Affine::about(c, Affine::rotate(t * 45.0).then(Affine::scale(1.0 + t, 1.0 + t))), 1.0 - tc),
            moved(B, Affine::about(c, Affine::rotate(-(1.0 - t) * 45.0).then(Affine::scale(1.5 - 0.5 * t, 1.5 - 0.5 * t))), tc),
        ],
        Roll => vec![full(A, 1.0), moved(B, Affine::about([0.0, h], Affine::rotate(-(1.0 - t) * 90.0)), 1.0)],
        Shrink => vec![full(B, 1.0), moved(A, scale((1.0 - t).max(0.0)), 1.0)],
        Grow => vec![full(A, 1.0), moved(B, scale(t.max(0.0)), 1.0)],
        Squeeze => vec![moved(A, Affine::about(c, Affine::scale((1.0 - t).max(0.0), 1.0)), 1.0), moved(B, Affine::about(c, Affine::scale(t.max(0.0), 1.0)), 1.0)],
        Stretch => vec![moved(A, Affine::about(c, Affine::scale(1.0 + 2.0 * t, 1.0)), 1.0 - tc), moved(B, Affine::about(c, Affine::scale(1.0 + 2.0 * (1.0 - t), 1.0)), tc)],
    }
}

fn soft_wipe(right: bool, t: f32, w: f32, h: f32) -> Vec<Piece> {
    let f = w * 0.18;
    let n = 12;
    let e = t * (w + f);
    let mut v = vec![full(Src::A, 1.0)];
    let span = |x0: f32, x1: f32| if right { rect(x0, -h, x1, 2.0 * h) } else { rect(w - x1, -h, w - x0, 2.0 * h) };
    if e - f > 0.0 {
        v.push(clipped(Src::B, span(-w, e - f)));
    }
    for k in 0..n {
        let x0 = e - f + k as f32 * f / n as f32;
        let mut p = clipped(Src::B, span(x0, x0 + f / n as f32));
        p.alpha = 1.0 - (k as f32 + 0.5) / n as f32;
        v.push(p);
    }
    v
}

fn clock(t: f32, c: Pt, r: f32) -> Vec<Piece> {
    let mut v = vec![full(Src::A, 1.0)];
    let total = t * 360.0;
    let dir = |deg: f32| {
        let (s, co) = deg.to_radians().sin_cos();
        [c[0] + r * s, c[1] - r * co]
    };
    let mut a0 = 0.0;
    while a0 < total - 1e-3 {
        let a1 = (a0 + 45.0).min(total);
        v.push(clipped(Src::B, vec![c, dir(a0), dir(a1)]));
        a0 = a1;
    }
    v
}

fn checker(t: f32, w: f32, h: f32) -> Vec<Piece> {
    let cols = 8;
    let rows = ((8.0 * h / w).round() as usize).max(1);
    let (cw, ch) = (w / cols as f32, h / rows as f32);
    let mut v = vec![full(Src::A, 1.0)];
    let steps = (cols + rows - 2).max(1) as f32;
    for i in 0..cols {
        for j in 0..rows {
            let delay = (i + j) as f32 / steps * 0.5;
            let k = ((t - delay) / 0.5).clamp(0.0, 1.0);
            if k <= 0.0 {
                continue;
            }
            let (cx, cy) = ((i as f32 + 0.5) * cw, (j as f32 + 0.5) * ch);
            let (hw, hh) = (cw * 0.5 * k + 0.5, ch * 0.5 * k + 0.5);
            v.push(clipped(Src::B, rect(cx - hw, cy - hh, cx + hw, cy + hh)));
        }
    }
    v
}

/// Push with ghost copies that fade with speed: reads as motion blur.
fn whip(dir: f32, t: f32, w: f32) -> Vec<Piece> {
    let speed = (std::f32::consts::PI * t).sin();
    let mut v = Vec::new();
    for (src, base) in [(Src::A, dir * t * w), (Src::B, -dir * (1.0 - t) * w)] {
        v.push(moved(src, Affine::translate(base, 0.0), 1.0));
        for k in 1..=5 {
            let off = -dir * k as f32 * 0.035 * w * speed;
            v.push(moved(src, Affine::translate(base + off, 0.0), 0.28 * speed));
        }
    }
    v
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::geom::{resolve, Picture};

    #[test]
    fn every_transition_starts_on_a_and_ends_on_b() {
        let frame = (1920.0, 1080.0);
        let pic = Picture { to_frame: Affine::scale(1920.0, 1080.0), alpha: 1.0 };
        for (_, kinds) in TransitionKind::GROUPS {
            for k in kinds.iter().copied() {
                let end = resolve(&pieces(k, 1.0, frame.0, frame.1), Some(&pic), Some(&pic), frame);
                assert!(end.iter().any(|p| p.src == Src::B && p.alpha > 0.99), "{k:?} shows B at the end");
                // At the start B is either not drawn or fully covered by A.
                let start = resolve(&pieces(k, 0.0, frame.0, frame.1), Some(&pic), Some(&pic), frame);
                let shown = |p: &crate::geom::DrawPoly| p.alpha > 0.01 && area(&visible(&p.pts, frame)) > 10.0;
                if let Some(last_b) = start.iter().rposition(|p| p.src == Src::B && shown(p)) {
                    let cover: f32 = start[last_b..].iter().filter(|p| p.src == Src::A && p.alpha > 0.99).map(|p| area(&visible(&p.pts, frame))).sum();
                    assert!(cover >= frame.0 * frame.1 * 0.99, "{k:?} hides B at the start");
                }
            }
        }
    }

    fn visible(p: &[Pt], f: (f32, f32)) -> Vec<Pt> {
        crate::geom::clip_poly(p, &rect(0.0, 0.0, f.0, f.1))
    }

    fn area(p: &[Pt]) -> f32 {
        (0..p.len()).map(|i| p[i][0] * p[(i + 1) % p.len()][1] - p[(i + 1) % p.len()][0] * p[i][1]).sum::<f32>().abs() / 2.0
    }
}
