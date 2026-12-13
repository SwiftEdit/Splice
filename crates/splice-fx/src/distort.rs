//! Distortions: every output pixel is sampled from somewhere else.

use crate::buf::{noise1, Buf};
use std::f32::consts::{PI, TAU};

pub fn mirror(b: &mut Buf, mode: f32) {
    let (w, h) = (b.w as f32, b.h as f32);
    let m = mode.round() as i32;
    b.remap(|x, y| {
        let sx = if (m == 0 || m == 2) && x > w * 0.5 { w - x } else { x };
        let sy = if (m == 1 || m == 2) && y > h * 0.5 { h - y } else { y };
        (sx, sy)
    });
}

pub fn kaleidoscope(b: &mut Buf, segments: f32, rotation: f32) {
    let (cx, cy) = (b.w as f32 * 0.5, b.h as f32 * 0.5);
    let seg = TAU / segments.round().max(2.0);
    let rot = rotation.to_radians();
    b.remap(|x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let r = dx.hypot(dy);
        let mut a = (dy.atan2(dx) - rot).rem_euclid(seg);
        if a > seg * 0.5 {
            a = seg - a;
        }
        let a = a + rot - PI * 0.5;
        (cx + r * a.cos(), cy + r * a.sin())
    });
}

pub fn wave(b: &mut Buf, amount: f32, freq: f32, speed: f32, time: f32) {
    let (a, h) = (b.ph(amount), b.h as f32);
    let phase = time * speed * TAU;
    b.remap(|x, y| (x + a * (TAU * freq * y / h + phase).sin(), y + a * 0.3 * (TAU * freq * 0.7 * x / h + phase * 0.8).sin()));
}

pub fn ripple(b: &mut Buf, amount: f32, freq: f32, speed: f32, time: f32) {
    let (a, h) = (b.ph(amount), b.h as f32);
    let (cx, cy) = (b.w as f32 * 0.5, h * 0.5);
    let phase = time * speed * TAU;
    b.remap(|x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let r = dx.hypot(dy).max(1e-3);
        let off = a * (TAU * freq * r / h - phase).sin();
        (x + dx / r * off, y + dy / r * off)
    });
}

pub fn swirl(b: &mut Buf, angle: f32, radius: f32) {
    let (cx, cy) = (b.w as f32 * 0.5, b.h as f32 * 0.5);
    let rr = radius * 0.5 * (b.w as f32).hypot(b.h as f32);
    let ang = angle.to_radians();
    b.remap(|x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let r = dx.hypot(dy);
        if r >= rr {
            return (x, y);
        }
        let k = 1.0 - r / rr;
        let (s, c) = (ang * k * k).sin_cos();
        (cx + dx * c - dy * s, cy + dx * s + dy * c)
    });
}

pub fn fisheye(b: &mut Buf, amount: f32) {
    let (cx, cy) = (b.w as f32 * 0.5, b.h as f32 * 0.5);
    let rr = cx.hypot(cy);
    b.remap(|x, y| {
        let (dx, dy) = (x - cx, y - cy);
        let r = dx.hypot(dy) / rr;
        let s = 1.0 - amount * 0.4 * (1.0 - r * r);
        (cx + dx * s, cy + dy * s)
    });
}

pub fn shake(b: &mut Buf, amount: f32, speed: f32, time: f32) {
    let a = b.ph(amount);
    let t = time * speed;
    let (ox, oy) = (noise1(t, 11) * a, noise1(t, 23) * a);
    let rot = noise1(t * 0.7, 37) * amount * 0.4f32.to_radians();
    let (cx, cy) = (b.w as f32 * 0.5, b.h as f32 * 0.5);
    let zoom = 1.0 + 2.2 * a / b.h as f32 + rot.abs();
    let (s, c) = rot.sin_cos();
    b.remap(|x, y| {
        let (dx, dy) = ((x - cx) / zoom, (y - cy) / zoom);
        (cx + dx * c - dy * s + ox, cy + dx * s + dy * c + oy)
    });
}

/// Samples the red and blue channels from other places than green.
fn split(b: &mut Buf, f: impl Fn(f32, f32, f32) -> (f32, f32) + Sync) {
    let src = b.clone_buf();
    b.map(|x, y, p| {
        let (xc, yc) = (x as f32 + 0.5, y as f32 + 0.5);
        let (rx, ry) = f(xc, yc, 1.0);
        let (bx, by) = f(xc, yc, -1.0);
        p[0] = src.sample(rx, ry)[0];
        p[2] = src.sample(bx, by)[2];
    });
}

pub fn chromatic(b: &mut Buf, amount: f32) {
    let (cx, cy) = (b.w as f32 * 0.5, b.h as f32 * 0.5);
    let k = amount * 0.008;
    split(b, |x, y, s| (cx + (x - cx) * (1.0 + k * s), cy + (y - cy) * (1.0 + k * s)));
}

pub fn rgb_split(b: &mut Buf, amount: f32, angle: f32) {
    let d = b.ph(amount);
    let (sn, cs) = angle.to_radians().sin_cos();
    split(b, |x, y, s| (x + cs * d * s, y + sn * d * s));
}
