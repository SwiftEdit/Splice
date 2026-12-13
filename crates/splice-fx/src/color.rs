//! Colour: the clip's correction and look, plus the colour effects.

use crate::buf::{hue_rgb, luma, mix, smoothstep, Buf, Px};
use splice_core::{ColorAdjust, Look, Toning};

/// Applies the correction `a` and toning `t` to one pixel.
fn grade_px(p: &mut Px, a: &ColorAdjust, t: &Toning) {
    let mut c = [p[0], p[1], p[2]];
    if a.exposure != 0.0 {
        let k = 2f32.powf(a.exposure);
        c = c.map(|v| v * k);
    }
    c[0] += a.temperature * 0.1 + a.tint * 0.03;
    c[1] -= a.tint * 0.07;
    c[2] -= a.temperature * 0.1 - a.tint * 0.03;
    if a.highlights != 0.0 || a.shadows != 0.0 {
        let l = luma(&[c[0], c[1], c[2], 1.0]).clamp(0.0, 1.0);
        let d = a.shadows * 0.3 * (1.0 - l) * (1.0 - l) + a.highlights * 0.3 * l * l;
        c = c.map(|v| v + d);
    }
    if a.contrast != 0.0 {
        let k = 1.0 + a.contrast;
        c = c.map(|v| 0.5 + (v - 0.5) * k);
    }
    let l = luma(&[c[0], c[1], c[2], 1.0]);
    if t.mono {
        c = [l; 3];
    }
    let sat = 1.0 + a.saturation;
    let spread = c.iter().fold(0.0f32, |m, v| m.max(v - l).max(l - v));
    let vib = 1.0 + a.vibrance * (1.0 - (spread * 2.0).min(1.0));
    c = c.map(|v| l + (v - l) * sat * vib);
    if a.hue != 0.0 {
        let (s, co) = a.hue.to_radians().sin_cos();
        let (i, q) = (0.596 * c[0] - 0.274 * c[1] - 0.322 * c[2], 0.211 * c[0] - 0.523 * c[1] + 0.312 * c[2]);
        let (i, q) = (i * co - q * s, i * s + q * co);
        let y = 0.299 * c[0] + 0.587 * c[1] + 0.114 * c[2];
        c = [y + 0.956 * i + 0.621 * q, y - 0.272 * i - 0.647 * q, y - 1.106 * i + 1.703 * q];
    }
    if t.amount > 0.0 {
        let l = l.clamp(0.0, 1.0);
        for k in 0..3 {
            c[k] += ((t.shadows[k] - 0.5) * (1.0 - l) + (t.highlights[k] - 0.5) * l) * t.amount * 0.6;
        }
    }
    if a.fade > 0.0 {
        c = c.map(|v| a.fade * 0.22 + v * (1.0 - a.fade * 0.3));
    }
    p[0] = c[0];
    p[1] = c[1];
    p[2] = c[2];
}

/// Look (blended by its amount) followed by the clip's own correction.
pub fn grade(b: &mut Buf, look: Option<&Look>, adjust: &ColorAdjust) {
    let none = Toning::default();
    let look = look.filter(|l| l.amount > 0.001).map(|l| (l.kind.grade(), l.amount));
    let own = !adjust.is_neutral();
    if look.is_none() && !own {
        return;
    }
    b.map(|_, _, p| {
        if let Some(((a, t), k)) = &look {
            let orig = *p;
            grade_px(p, a, t);
            (0..3).for_each(|c| p[c] = mix(orig[c], p[c], *k));
        }
        if own {
            grade_px(p, adjust, &none);
        }
    });
}

fn blend(p: &mut Px, to: [f32; 3], k: f32) {
    (0..3).for_each(|c| p[c] = mix(p[c], to[c], k));
}

pub fn exposure(b: &mut Buf, stops: f32) {
    if stops.abs() < 0.01 {
        return;
    }
    let k = 2f32.powf(stops);
    b.map(|_, _, p| (0..3).for_each(|c| p[c] *= k));
}

pub fn black_white(b: &mut Buf, k: f32) {
    if k < 0.005 {
        return;
    }
    b.map(|_, _, p| {
        let l = luma(p);
        blend(p, [l; 3], k)
    });
}

pub fn sepia(b: &mut Buf, k: f32) {
    b.map(|_, _, p| {
        let (r, g, bl) = (p[0], p[1], p[2]);
        blend(p, [r * 0.393 + g * 0.769 + bl * 0.189, r * 0.349 + g * 0.686 + bl * 0.168, r * 0.272 + g * 0.534 + bl * 0.131], k)
    });
}

pub fn tint(b: &mut Buf, hue: f32, k: f32) {
    let c = hue_rgb(hue);
    b.map(|_, _, p| {
        let l = luma(p);
        blend(p, c.map(|v| l * (0.35 + 0.65 * v) * 1.2), k)
    });
}

pub fn duotone(b: &mut Buf, hue: f32, contrast: f32) {
    let dark = hue_rgb(hue).map(|v| v * 0.25 + 0.03);
    let light = hue_rgb(hue + 150.0).map(|v| v * 0.45 + 0.55);
    b.map(|_, _, p| {
        let l = (0.5 + (luma(p) - 0.5) * contrast).clamp(0.0, 1.0);
        blend(p, [mix(dark[0], light[0], l), mix(dark[1], light[1], l), mix(dark[2], light[2], l)], 1.0)
    });
}

pub fn invert(b: &mut Buf, k: f32) {
    b.map(|_, _, p| {
        let inv = [1.0 - p[0], 1.0 - p[1], 1.0 - p[2]];
        blend(p, inv, k)
    });
}

pub fn posterize(b: &mut Buf, levels: f32) {
    let n = levels.max(2.0) - 1.0;
    b.map(|_, _, p| (0..3).for_each(|c| p[c] = (p[c].clamp(0.0, 1.0) * n).round() / n));
}

pub fn thermal(b: &mut Buf, k: f32) {
    const STOPS: [[f32; 3]; 6] = [[0.05, 0.0, 0.25], [0.35, 0.0, 0.6], [0.85, 0.1, 0.35], [1.0, 0.5, 0.0], [1.0, 0.9, 0.1], [1.0, 1.0, 0.9]];
    b.map(|_, _, p| {
        let l = smoothstep(0.0, 1.0, luma(p)) * 5.0;
        let i = (l.floor() as usize).min(4);
        let f = l - i as f32;
        let (a, c) = (STOPS[i], STOPS[i + 1]);
        blend(p, [mix(a[0], c[0], f), mix(a[1], c[1], f), mix(a[2], c[2], f)], k)
    });
}
