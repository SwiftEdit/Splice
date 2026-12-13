//! Stylize: vignette, grain, edges (sketch, neon, emboss), halftone,
//! mosaic, scanlines, cinema bars and crop.

use crate::blur::gaussian;
use crate::buf::{hash, luma, mix, noise2, smoothstep, Buf};

pub fn vignette(b: &mut Buf, amount: f32, size: f32) {
    let (cx, cy, r) = (b.w as f32 * 0.5, b.h as f32 * 0.5, 0.5 * (b.w as f32).hypot(b.h as f32));
    let start = 0.15 + 0.6 * size;
    b.map(|x, y, p| {
        let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy) / r;
        let k = 1.0 - amount * smoothstep(start, start + 0.55, d);
        (0..3).for_each(|c| p[c] *= k);
    });
}

pub fn grain(b: &mut Buf, amount: f32, size: f32, frame: i64) {
    let cell = b.ph(size * 0.1).max(0.5);
    b.map(|x, y, p| {
        let n = noise2(x as f32 / cell, y as f32 / cell, frame) - 0.5;
        let k = n * amount * 0.45;
        (0..3).for_each(|c| p[c] += k);
    });
}

/// Sobel edge strength of the luma at every pixel.
fn edges(b: &Buf) -> Vec<f32> {
    let l: Vec<f32> = b.px.iter().map(luma).collect();
    let (w, h) = (b.w as isize, b.h as isize);
    let at = |x: isize, y: isize| l[(y.clamp(0, h - 1) * w + x.clamp(0, w - 1)) as usize];
    let mut out = vec![0.0; l.len()];
    for y in 0..h {
        for x in 0..w {
            let gx = at(x + 1, y - 1) + 2.0 * at(x + 1, y) + at(x + 1, y + 1) - at(x - 1, y - 1) - 2.0 * at(x - 1, y) - at(x - 1, y + 1);
            let gy = at(x - 1, y + 1) + 2.0 * at(x, y + 1) + at(x + 1, y + 1) - at(x - 1, y - 1) - 2.0 * at(x, y - 1) - at(x + 1, y - 1);
            out[(y * w + x) as usize] = gx.hypot(gy);
        }
    }
    out
}

/// Edge strength scaled so that it reads the same at every resolution.
fn edge_gain(b: &Buf) -> f32 {
    (b.h as f32 / 540.0).sqrt() * 2.2
}

pub fn sketch(b: &mut Buf, amount: f32) {
    let mut soft = b.clone_buf();
    let r = soft.ph(0.12);
    gaussian(&mut soft, r);
    let e = edges(&soft);
    let g = edge_gain(b);
    b.map(|x, y, p| {
        let v = 0.97 - (e[y * soft.w + x] * g).clamp(0.0, 1.0) * 0.9;
        (0..3).for_each(|c| p[c] = mix(p[c], v, amount));
    });
}

pub fn neon(b: &mut Buf, amount: f32, glow: f32) {
    let e = edges(b);
    let g = edge_gain(b) * 1.4;
    let mut lines = b.clone_buf();
    lines.map(|x, y, p| {
        let k = (e[y * b.w + x] * g).clamp(0.0, 1.0);
        let l = luma(p).max(0.05);
        *p = [(p[0] / l * 0.6).min(1.0) * k, (p[1] / l * 0.6).min(1.0) * k, (p[2] / l * 0.6).min(1.0) * k, 1.0];
    });
    let mut halo = lines.clone_buf();
    gaussian(&mut halo, b.ph(1.2));
    let w = b.w;
    b.map(|x, y, p| {
        let i = y * w + x;
        (0..3).for_each(|c| p[c] = mix(p[c], lines.px[i][c] + halo.px[i][c] * glow * 1.5, amount));
    });
}

pub fn emboss(b: &mut Buf, amount: f32) {
    let src = b.clone_buf();
    let d = (b.h as f32 / 540.0).max(1.0) as isize;
    b.map(|x, y, p| {
        let (x, y) = (x as isize, y as isize);
        let v = 0.5 + (luma(&src.get(x + d, y + d)) - luma(&src.get(x - d, y - d))) * 2.0;
        (0..3).for_each(|c| p[c] = mix(p[c], v, amount));
    });
}

pub fn halftone(b: &mut Buf, dot: f32) {
    let s = b.ph(dot).max(2.0);
    let src = b.clone_buf();
    b.map(|x, y, p| {
        let (cx, cy) = (((x as f32 / s).floor() + 0.5) * s, ((y as f32 / s).floor() + 0.5) * s);
        let q = src.sample(cx, cy);
        let r = s * 0.5 * (1.0 - luma(&q)).max(0.0).sqrt() * 1.25;
        let d = (x as f32 + 0.5 - cx).hypot(y as f32 + 0.5 - cy);
        let ink = smoothstep(r + 0.7, r - 0.7, d);
        (0..3).for_each(|c| p[c] = mix(0.96, q[c] * 0.35, ink));
    });
}

pub fn mosaic(b: &mut Buf, size: f32) {
    let s = b.ph(size).round().max(1.0) as usize;
    if s <= 1 {
        return;
    }
    let (cols, rows) = (b.w.div_ceil(s), b.h.div_ceil(s));
    let mut avg = vec![[0.0f32; 5]; cols * rows];
    for y in 0..b.h {
        for x in 0..b.w {
            let a = &mut avg[(y / s) * cols + x / s];
            let p = b.px[y * b.w + x];
            (0..4).for_each(|c| a[c] += p[c]);
            a[4] += 1.0;
        }
    }
    b.map(|x, y, p| {
        let a = avg[(y / s) * cols + x / s];
        *p = [a[0] / a[4], a[1] / a[4], a[2] / a[4], a[3] / a[4]];
    });
}

pub fn scanlines(b: &mut Buf, amount: f32, spacing: f32) {
    let period = b.ph(spacing).max(2.0);
    b.map(|_, y, p| {
        let line = 0.5 + 0.5 * (std::f32::consts::TAU * (y as f32 + 0.5) / period).cos();
        let k = 1.0 - amount * line * 0.8;
        (0..3).for_each(|c| p[c] *= k);
    });
}

pub fn letterbox(b: &mut Buf, ratio: f32) {
    let (w, h) = (b.w as f32, b.h as f32);
    let (bx, by) = if w / h < ratio { (0.0, (h - w / ratio) * 0.5) } else { ((w - h * ratio) * 0.5, 0.0) };
    b.map(|x, y, p| {
        let (x, y) = (x as f32 + 0.5, y as f32 + 0.5);
        if x < bx || x > w - bx || y < by || y > h - by {
            *p = [0.0, 0.0, 0.0, 1.0];
        }
    });
}

pub fn crop(b: &mut Buf, l: f32, r: f32, t: f32, bo: f32) {
    let (w, h) = (b.w as f32, b.h as f32);
    b.map(|x, y, p| {
        let (u, v) = ((x as f32 + 0.5) / w, (y as f32 + 0.5) / h);
        if u < l || u > 1.0 - r || v < t || v > 1.0 - bo {
            p[3] = 0.0;
        }
    });
}

/// Random pixel mask: cells appear when their random value is below `t`.
pub fn dither(b: &mut Buf, t: f32) {
    let cell = (b.h as f32 / 270.0).max(1.0);
    b.map(|x, y, p| {
        let r = hash((x as f32 / cell) as i64, (y as f32 / cell) as i64, 7);
        if r >= t {
            p[3] = 0.0;
        }
    });
}
