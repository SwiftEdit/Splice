//! Retro and glitch looks, plus the light effects (leak, flicker, burn).
//! Random choices depend on the frame number, so a frame always renders
//! the same way.

use crate::buf::{hash, luma, mix, noise1, noise2, smoothstep, Buf};
use crate::{color, stylize};

pub fn glitch(b: &mut Buf, amount: f32, speed: f32, time: f32) {
    if amount < 0.01 {
        return;
    }
    let slot = (time * speed).floor() as i64;
    let (w, h) = (b.w as f32, b.h as f32);
    let bands = 18 + (hash(slot, 1, 3) * 20.0) as i64;
    let src = b.clone_buf();
    let split = b.ph(0.8 * amount) * if hash(slot, 2, 3) > 0.5 { 1.0 } else { -1.0 };
    b.map(|x, y, p| {
        let band = (y as f32 / h * bands as f32) as i64;
        let r = hash(band, slot, 5);
        let dx = if r < amount * 0.55 { (hash(band, slot, 9) - 0.5) * amount * 0.25 * w } else { 0.0 };
        let (xc, yc) = (x as f32 + 0.5 + dx, y as f32 + 0.5);
        let g = src.sample(xc, yc);
        *p = [src.sample(xc + split, yc)[0], g[1], src.sample(xc - split, yc)[2], g[3]];
        if r > 1.0 - amount * 0.08 {
            let c = hash(band, slot, 13);
            (0..3).for_each(|k| p[k] = mix(p[k], if (k as f32) < c * 3.0 { 1.0 } else { 0.0 }, 0.35));
        }
    });
}

pub fn vhs(b: &mut Buf, amount: f32, time: f32, frame: i64) {
    let (w, h) = (b.w as f32, b.h as f32);
    let src = b.clone_buf();
    let bleed = w * 0.006 * amount;
    let band = h * (0.82 + 0.12 * noise1(time * 0.4, 3).abs());
    b.map(|x, y, p| {
        let yf = y as f32 + 0.5;
        let jitter = noise1(yf * 0.08 + time * 7.0, 5) * w * 0.0025 * amount;
        let tracking = smoothstep(h * 0.04, 0.0, (yf - band).abs()) * amount;
        let xc = x as f32 + 0.5 + jitter + tracking * w * 0.02;
        let c0 = src.sample(xc, yf);
        let c1 = src.sample(xc - bleed, yf);
        let c2 = src.sample(xc - 2.0 * bleed, yf);
        let l = luma(&c0);
        for k in 0..3 {
            let chroma = (c0[k] + c1[k] + c2[k]) / 3.0 - (luma(&c0) + luma(&c1) + luma(&c2)) / 3.0;
            p[k] = mix(c0[k], l + chroma * 0.8, amount);
        }
        p[0] += 0.03 * amount;
        p[2] += 0.02 * amount;
        let n = (hash(x as i64 / 2, y as i64, frame) - 0.5) * 0.12 * amount + tracking * hash(x as i64 / 3, y as i64, frame + 1) * 0.6;
        (0..3).for_each(|k| p[k] += n);
    });
    stylize::scanlines(b, 0.25 * amount, 0.4);
}

pub fn old_film(b: &mut Buf, amount: f32, frame: i64) {
    color::sepia(b, 0.75 * amount);
    stylize::grain(b, 0.35 * amount, 1.6, frame);
    stylize::vignette(b, 0.6 * amount, 0.45);
    let flicker = 1.0 + (hash(frame, 0, 17) - 0.5) * 0.14 * amount;
    let (w, h) = (b.w as f32, b.h as f32);
    let lines: Vec<(f32, f32)> = (0..(hash(frame, 1, 17) * 3.0) as i64).map(|i| (hash(frame, i, 19) * w, if hash(frame, i, 23) > 0.5 { 0.25 } else { -0.2 })).collect();
    let dust: Vec<(f32, f32, f32)> = (0..(hash(frame, 2, 17) * 6.0) as i64).map(|i| (hash(frame, i, 29) * w, hash(frame, i, 31) * h, h * (0.002 + 0.004 * hash(frame, i, 37)))).collect();
    let lw = (h / 540.0).max(1.0);
    b.map(|x, y, p| {
        let (xf, yf) = (x as f32 + 0.5, y as f32 + 0.5);
        let mut k = 0.0;
        for (lx, v) in &lines {
            if (xf - lx).abs() < lw {
                k += v * amount;
            }
        }
        for (dx, dy, r) in &dust {
            if (xf - dx).hypot(yf - dy) < *r {
                k -= 0.5 * amount;
            }
        }
        (0..3).for_each(|c| p[c] = p[c] * flicker + k);
    });
}

pub fn crt(b: &mut Buf, amount: f32, frame: i64) {
    let (cx, cy) = (b.w as f32 * 0.5, b.h as f32 * 0.5);
    let k = 0.12 * amount;
    let src = b.clone_buf();
    b.map(|x, y, p| {
        let (u, v) = ((x as f32 + 0.5 - cx) / cx, (y as f32 + 0.5 - cy) / cy);
        let s = 1.0 + k * (u * u + v * v);
        let (su, sv) = (u * s, v * s);
        if su.abs() > 1.0 || sv.abs() > 1.0 {
            *p = [0.0, 0.0, 0.0, 1.0];
            return;
        }
        *p = src.sample(cx + su * cx, cy + sv * cy);
        let mask = [(x % 3 == 0) as i32, (x % 3 == 1) as i32, (x % 3 == 2) as i32];
        (0..3).for_each(|c| p[c] *= mix(1.0, 0.75 + 0.45 * mask[c] as f32, amount));
    });
    stylize::scanlines(b, 0.45 * amount, 0.35);
    stylize::vignette(b, 0.5 * amount, 0.55);
    let f = 1.0 + (hash(frame, 0, 41) - 0.5) * 0.04 * amount;
    b.map(|_, _, p| (0..3).for_each(|c| p[c] *= f));
}

pub fn night_vision(b: &mut Buf, amount: f32, frame: i64) {
    b.map(|_, _, p| {
        let l = (luma(p) * 1.8).powf(0.8).min(1.2);
        let g = [l * 0.25, l, l * 0.3];
        (0..3).for_each(|c| p[c] = mix(p[c], g[c], amount));
    });
    stylize::grain(b, 0.5 * amount, 1.2, frame);
    stylize::vignette(b, 0.9 * amount, 0.3);
}

pub fn light_leak(b: &mut Buf, amount: f32, speed: f32, time: f32) {
    let t = time * speed;
    let blobs = [(noise1(t, 51) * 0.5 + 0.1, noise1(t, 53) * 0.3, [1.0, 0.45, 0.15]), (noise1(t, 57) * 0.5 + 0.9, noise1(t, 59) * 0.4 + 0.6, [1.0, 0.75, 0.35])];
    leak(b, amount, &blobs);
}

fn leak(b: &mut Buf, amount: f32, blobs: &[(f32, f32, [f32; 3])]) {
    let (w, h) = (b.w as f32, b.h as f32);
    b.map(|x, y, p| {
        let (u, v) = ((x as f32 + 0.5) / h, (y as f32 + 0.5) / h);
        for (bx, by, col) in blobs {
            let d = (u - bx * w / h).hypot(v - by);
            let k = (1.0 - d / 0.9).max(0.0).powf(2.0) * amount * 1.4;
            (0..3).for_each(|c| p[c] = 1.0 - (1.0 - p[c]) * (1.0 - col[c] * k).max(0.0));
        }
    });
}

pub fn flicker(b: &mut Buf, amount: f32, speed: f32, time: f32) {
    let k = 1.0 + noise1(time * speed, 61) * amount * 0.4 + if hash((time * speed) as i64, 0, 63) > 0.92 { amount * 0.35 } else { 0.0 };
    color::exposure(b, k.max(0.05).log2());
}

/// Film burn (style 0) or a strong light leak (style 1) for transitions.
pub fn burn(b: &mut Buf, amount: f32, phase: f32, style: f32) {
    if amount < 0.01 {
        return;
    }
    if style >= 0.5 {
        let blobs = [(-0.3 + phase * 2.4, 0.4, [1.0, 0.55, 0.2]), (1.4 - phase * 1.2, 0.8, [1.0, 0.8, 0.45])];
        return leak(b, amount * 1.3, &blobs);
    }
    let (w, h) = (b.w as f32, b.h as f32);
    b.map(|x, y, p| {
        let (u, v) = ((x as f32 + 0.5) / h, (y as f32 + 0.5) / h);
        let n = noise2(u * 3.0 + phase * 2.0, v * 3.0, 71) * 0.6 + noise2(u * 9.0, v * 9.0 - phase * 3.0, 73) * 0.4;
        let edge = (u * h / w - 0.5).abs().max((v - 0.5).abs()) * 2.0;
        let heat = smoothstep(1.0 - amount * 1.3, 1.25 - amount * 1.1, n * 0.7 + edge * 0.5 + amount * 0.3);
        let col = [1.0, mix(0.35, 0.95, heat), mix(0.05, 0.8, heat * heat)];
        (0..3).for_each(|c| p[c] = 1.0 - (1.0 - p[c] * (1.0 + amount)) * (1.0 - col[c] * heat));
    });
}
