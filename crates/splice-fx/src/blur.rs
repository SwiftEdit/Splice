//! Blur family: gaussian (three box passes), directional, zoom, spin,
//! tilt-shift, sharpen, dreamy and glow.

use crate::buf::{luma, par_rows, smoothstep, Buf, Px};

/// Sliding-window box blur of every row, radius `r` pixels.
fn box_rows(px: &mut [Px], w: usize, r: usize) {
    if r == 0 {
        return;
    }
    par_rows(px, w, |_, row| {
        let src = row.to_vec();
        let n = (2 * r + 1) as f32;
        let at = |i: isize| src[i.clamp(0, w as isize - 1) as usize];
        let mut sum = [0.0f32; 4];
        for i in -(r as isize)..=(r as isize) {
            let p = at(i);
            (0..4).for_each(|c| sum[c] += p[c]);
        }
        for x in 0..w {
            row[x] = sum.map(|v| v / n);
            let (add, sub) = (at(x as isize + r as isize + 1), at(x as isize - r as isize));
            (0..4).for_each(|c| sum[c] += add[c] - sub[c]);
        }
    });
}

fn transpose(src: &[Px], w: usize, h: usize) -> Vec<Px> {
    let mut out = vec![[0.0; 4]; w * h];
    for y in 0..h {
        for x in 0..w {
            out[x * h + y] = src[y * w + x];
        }
    }
    out
}

/// Gaussian-like blur with radius `r` pixels (about two sigma).
pub fn gaussian(b: &mut Buf, r: f32) {
    if r < 0.3 {
        return;
    }
    let sigma = r * 0.5;
    let width = (4.0 * sigma * sigma + 1.0).sqrt();
    let br = ((width - 1.0) * 0.5).round().max(1.0) as usize;
    for _ in 0..3 {
        box_rows(&mut b.px, b.w, br);
    }
    let mut t = transpose(&b.px, b.w, b.h);
    for _ in 0..3 {
        box_rows(&mut t, b.h, br);
    }
    b.px = transpose(&t, b.h, b.w);
}

/// Averages `n` samples along offsets `f(k)` (k in -0.5..0.5) per pixel.
fn streak(b: &mut Buf, n: usize, f: impl Fn(f32, f32, f32) -> (f32, f32) + Sync) {
    let src = b.clone_buf();
    b.map(|x, y, p| {
        let (xc, yc) = (x as f32 + 0.5, y as f32 + 0.5);
        let mut acc = [0.0; 4];
        for k in 0..n {
            let s = k as f32 / (n - 1).max(1) as f32 - 0.5;
            let (sx, sy) = f(xc, yc, s);
            let q = src.sample(sx, sy);
            (0..4).for_each(|c| acc[c] += q[c]);
        }
        *p = acc.map(|v| v / n as f32);
    });
}

pub fn directional(b: &mut Buf, len: f32, angle: f32) {
    let l = b.ph(len);
    if l < 0.5 {
        return;
    }
    let (s, c) = angle.to_radians().sin_cos();
    let n = ((l / 1.5) as usize).clamp(4, 40);
    streak(b, n, |x, y, k| (x + c * l * k, y + s * l * k));
}

pub fn zoom(b: &mut Buf, amount: f32, cx: f32, cy: f32) {
    if amount < 0.005 {
        return;
    }
    let (ox, oy) = (b.w as f32 * (0.5 + cx), b.h as f32 * (0.5 + cy));
    let reach = amount * 0.5 * (b.w as f32).hypot(b.h as f32);
    let n = ((reach / 3.0) as usize).clamp(6, 40);
    streak(b, n, |x, y, k| {
        let s = 1.0 - amount * 0.5 * (k + 0.5);
        (ox + (x - ox) * s, oy + (y - oy) * s)
    });
}

pub fn spin(b: &mut Buf, angle: f32) {
    if angle < 0.05 {
        return;
    }
    let (ox, oy) = (b.w as f32 * 0.5, b.h as f32 * 0.5);
    let arc = angle.to_radians() * 0.5 * (b.w as f32).hypot(b.h as f32);
    let n = ((arc / 3.0) as usize).clamp(6, 48);
    let a = angle.to_radians();
    streak(b, n, |x, y, k| {
        let (s, c) = (a * k).sin_cos();
        let (dx, dy) = (x - ox, y - oy);
        (ox + dx * c - dy * s, oy + dx * s + dy * c)
    });
}

pub fn tilt_shift(b: &mut Buf, blur: f32, focus: f32, width: f32) {
    let mut soft = b.clone_buf();
    gaussian(&mut soft, b.ph(blur));
    let h = b.h as f32;
    b.map(|x, y, p| {
        let d = ((y as f32 + 0.5) / h - 0.5 - focus).abs();
        let m = smoothstep(width * 0.5, width * 0.5 + 0.25, d);
        let q = soft.px[y * soft.w + x];
        (0..4).for_each(|c| p[c] += (q[c] - p[c]) * m);
    });
}

pub fn sharpen(b: &mut Buf, amount: f32) {
    let mut soft = b.clone_buf();
    gaussian(&mut soft, b.ph(0.15).max(1.0));
    b.map(|x, y, p| {
        let q = soft.px[y * soft.w + x];
        (0..3).for_each(|c| p[c] += (p[c] - q[c]) * amount);
    });
}

pub fn dreamy(b: &mut Buf, amount: f32, radius: f32) {
    let mut soft = b.clone_buf();
    gaussian(&mut soft, b.ph(radius));
    b.map(|x, y, p| {
        let q = soft.px[y * soft.w + x];
        (0..3).for_each(|c| {
            let screen = 1.0 - (1.0 - p[c]) * (1.0 - q[c]);
            p[c] += (screen * 0.85 + 0.05 - p[c]) * amount;
        });
    });
}

pub fn glow(b: &mut Buf, amount: f32, threshold: f32, radius: f32) {
    let mut bright = b.clone_buf();
    bright.map(|_, _, p| {
        let k = ((luma(p) - threshold) / (1.0 - threshold).max(0.05)).max(0.0);
        *p = [p[0] * k, p[1] * k, p[2] * k, 1.0];
    });
    gaussian(&mut bright, b.ph(radius));
    b.map(|x, y, p| {
        let q = bright.px[y * bright.w + x];
        (0..3).for_each(|c| p[c] += q[c] * amount);
    });
}
