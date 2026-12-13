//! Keying: makes parts of the picture transparent.

use crate::buf::{hue_rgb, luma, smoothstep, Buf};

pub fn chroma(b: &mut Buf, hue: f32, tolerance: f32, softness: f32, spill: f32) {
    let key = hue_rgb(hue);
    let kl = luma(&[key[0], key[1], key[2], 1.0]);
    let kc = key.map(|v| v - kl);
    let kn = (kc[0] * kc[0] + kc[1] * kc[1] + kc[2] * kc[2]).sqrt().max(1e-4);
    b.map(|_, _, p| {
        let (mx, mn) = (p[0].max(p[1]).max(p[2]), p[0].min(p[1]).min(p[2]));
        let sat = mx - mn;
        if sat < 1e-4 {
            return;
        }
        // Hue of the pixel (degrees), compared with the key hue.
        let h = if mx == p[0] {
            60.0 * ((p[1] - p[2]) / sat).rem_euclid(6.0)
        } else if mx == p[1] {
            60.0 * ((p[2] - p[0]) / sat + 2.0)
        } else {
            60.0 * ((p[0] - p[1]) / sat + 4.0)
        };
        let d = ((h - hue + 180.0).rem_euclid(360.0) - 180.0).abs() / 180.0;
        let lo = tolerance * 0.5;
        let hue_match = 1.0 - smoothstep(lo, lo + softness * 0.5 + 0.01, d);
        let strength = hue_match * smoothstep(0.05, 0.2, sat);
        p[3] *= 1.0 - strength;
        // Spill: remove the key colour's tint from what stays.
        let l = luma(p);
        let along = ((p[0] - l) * kc[0] + (p[1] - l) * kc[1] + (p[2] - l) * kc[2]) / (kn * kn);
        if along > 0.0 {
            (0..3).for_each(|c| p[c] -= kc[c] * along * spill);
        }
    });
}

pub fn luma_key(b: &mut Buf, threshold: f32, softness: f32, invert: f32) {
    let s = softness.max(0.002) * 0.5;
    b.map(|_, _, p| {
        let a = smoothstep(threshold - s, threshold + s, luma(p));
        p[3] *= if invert >= 0.5 { 1.0 - a } else { a };
    });
}
