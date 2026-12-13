//! Float picture buffer with parallel per-row processing, bilinear sampling
//! and small noise helpers.

pub type Px = [f32; 4];

pub struct Buf {
    pub w: usize,
    pub h: usize,
    pub px: Vec<Px>,
}

fn threads(pixels: usize) -> usize {
    if pixels < 20_000 {
        return 1;
    }
    std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4).min(16)
}

impl Buf {
    pub fn from_rgba(rgba: &[u8], w: usize, h: usize) -> Self {
        let px = rgba.chunks_exact(4).map(|c| [c[0] as f32 / 255.0, c[1] as f32 / 255.0, c[2] as f32 / 255.0, c[3] as f32 / 255.0]).collect();
        Self { w, h, px }
    }

    pub fn to_rgba(&self) -> Vec<u8> {
        let mut out = Vec::with_capacity(self.px.len() * 4);
        for p in &self.px {
            out.extend(p.iter().map(|v| (v.clamp(0.0, 1.0) * 255.0 + 0.5) as u8));
        }
        out
    }

    /// Length in pixels of `pct` percent of the picture height.
    pub fn ph(&self, pct: f32) -> f32 {
        pct * 0.01 * self.h as f32
    }

    pub fn get(&self, x: isize, y: isize) -> Px {
        let x = x.clamp(0, self.w as isize - 1) as usize;
        let y = y.clamp(0, self.h as isize - 1) as usize;
        self.px[y * self.w + x]
    }

    /// Bilinear sample at pixel coordinates (pixel centres at +0.5), edges clamped.
    pub fn sample(&self, x: f32, y: f32) -> Px {
        let (fx, fy) = (x - 0.5, y - 0.5);
        let (x0, y0) = (fx.floor(), fy.floor());
        let (tx, ty) = (fx - x0, fy - y0);
        let (x0, y0) = (x0 as isize, y0 as isize);
        let (a, b, c, d) = (self.get(x0, y0), self.get(x0 + 1, y0), self.get(x0, y0 + 1), self.get(x0 + 1, y0 + 1));
        let mut o = [0.0; 4];
        for i in 0..4 {
            let top = a[i] + (b[i] - a[i]) * tx;
            let bot = c[i] + (d[i] - c[i]) * tx;
            o[i] = top + (bot - top) * ty;
        }
        o
    }

    /// Runs `f(x, y, pixel)` on every pixel, rows split over all cores.
    pub fn map(&mut self, f: impl Fn(usize, usize, &mut Px) + Sync) {
        let w = self.w;
        par_rows(&mut self.px, w, |y, row| {
            for (x, p) in row.iter_mut().enumerate() {
                f(x, y, p);
            }
        });
    }

    /// New picture where each pixel comes from `f(x, y)` sampled from a copy.
    pub fn remap(&mut self, f: impl Fn(f32, f32) -> (f32, f32) + Sync) {
        let src = Buf { w: self.w, h: self.h, px: self.px.clone() };
        self.map(|x, y, p| {
            let (sx, sy) = f(x as f32 + 0.5, y as f32 + 0.5);
            *p = src.sample(sx, sy);
        });
    }

    pub fn clone_buf(&self) -> Buf {
        Buf { w: self.w, h: self.h, px: self.px.clone() }
    }
}

/// Calls `f(row_index, row)` for every row of a `w`-wide image, in parallel.
pub fn par_rows(px: &mut [Px], w: usize, f: impl Fn(usize, &mut [Px]) + Sync) {
    let h = px.len() / w.max(1);
    let n = threads(px.len());
    let rows = h.div_ceil(n).max(1);
    if n == 1 {
        for (y, row) in px.chunks_mut(w).enumerate() {
            f(y, row);
        }
        return;
    }
    std::thread::scope(|s| {
        for (i, band) in px.chunks_mut(rows * w).enumerate() {
            let f = &f;
            s.spawn(move || {
                for (k, row) in band.chunks_mut(w).enumerate() {
                    f(i * rows + k, row);
                }
            });
        }
    });
}

pub fn luma(p: &Px) -> f32 {
    0.2126 * p[0] + 0.7152 * p[1] + 0.0722 * p[2]
}

pub fn mix(a: f32, b: f32, t: f32) -> f32 {
    a + (b - a) * t
}

pub fn smoothstep(e0: f32, e1: f32, x: f32) -> f32 {
    let t = ((x - e0) / (e1 - e0).max(1e-5)).clamp(0.0, 1.0);
    t * t * (3.0 - 2.0 * t)
}

/// Random number in 0..1 from integer coordinates.
pub fn hash(x: i64, y: i64, seed: i64) -> f32 {
    let mut h = (x as u64).wrapping_mul(0x9E37_79B9_7F4A_7C15) ^ (y as u64).wrapping_mul(0xC2B2_AE3D_27D4_EB4F) ^ (seed as u64).wrapping_mul(0x1656_67B1_9E37_79F9);
    h ^= h >> 31;
    h = h.wrapping_mul(0xBF58_476D_1CE4_E5B9);
    h ^= h >> 29;
    (h >> 40) as f32 / (1u64 << 24) as f32
}

/// Smooth 1D noise in -1..1.
pub fn noise1(t: f32, seed: i64) -> f32 {
    let i = t.floor();
    let f = t - i;
    let (a, b) = (hash(i as i64, 0, seed), hash(i as i64 + 1, 0, seed));
    (mix(a, b, f * f * (3.0 - 2.0 * f))) * 2.0 - 1.0
}

/// Smooth 2D value noise in 0..1.
pub fn noise2(x: f32, y: f32, seed: i64) -> f32 {
    let (ix, iy) = (x.floor(), y.floor());
    let (fx, fy) = (x - ix, y - iy);
    let (ux, uy) = (fx * fx * (3.0 - 2.0 * fx), fy * fy * (3.0 - 2.0 * fy));
    let (ix, iy) = (ix as i64, iy as i64);
    let top = mix(hash(ix, iy, seed), hash(ix + 1, iy, seed), ux);
    let bot = mix(hash(ix, iy + 1, seed), hash(ix + 1, iy + 1, seed), ux);
    mix(top, bot, uy)
}

/// Fully saturated colour of a hue in degrees.
pub fn hue_rgb(deg: f32) -> [f32; 3] {
    let h = deg.rem_euclid(360.0) / 60.0;
    let x = 1.0 - (h % 2.0 - 1.0).abs();
    match h as u32 {
        0 => [1.0, x, 0.0],
        1 => [x, 1.0, 0.0],
        2 => [0.0, 1.0, x],
        3 => [0.0, x, 1.0],
        4 => [x, 0.0, 1.0],
        _ => [1.0, 0.0, x],
    }
}
