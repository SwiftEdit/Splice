//! Static layer over the tunnel: vignette, film grain, scanlines and the
//! fade to the background behind the status line. Rendered once on the CPU.

use super::{Rng, BG, H, W};

/// Pixels per scene unit; 2 keeps the overlay sharp on high-DPI screens.
const SCALE: usize = 2;

/// Straight-alpha RGBA layer of `(W*SCALE) × (H*SCALE)` pixels.
pub struct Layer {
    pub width: u32,
    pub height: u32,
    pub rgba: Vec<u8>,
}

/// Composites `src` (color, alpha) over the straight-alpha pixel `dst`.
fn over(dst: &mut [f32; 4], src: [f32; 3], a: f32) {
    if a <= 0.0 {
        return;
    }
    let out_a = a + dst[3] * (1.0 - a);
    for c in 0..3 {
        dst[c] = (src[c] * a + dst[c] * dst[3] * (1.0 - a)) / out_a;
    }
    dst[3] = out_a;
}

pub fn render(seed: u64) -> Layer {
    let (pw, ph) = (W as usize * SCALE, H as usize * SCALE);
    let mut px = vec![[0.0f32; 4]; pw * ph];
    let s = SCALE as f32;
    let black = [0.0; 3];
    let bg = BG.map(|c| c / 255.0);
    let fg = [237.0 / 255.0; 3];

    for y in 0..ph {
        let sy = (y as f32 + 0.5) / s;
        for x in 0..pw {
            let sx = (x as f32 + 0.5) / s;
            // Vignette: transparent within r = 60, 70 % black at r = 420.
            let d = ((sx - W / 2.0).powi(2) + (sy - H / 2.0).powi(2)).sqrt();
            over(&mut px[y * pw + x], black, ((d - 60.0) / 360.0).clamp(0.0, 1.0) * 0.7);
        }
    }

    // Film grain: 260 one-unit specks.
    let mut rng = Rng::new(seed);
    for _ in 0..260 {
        let (gx, gy) = ((rng.next() * W) as usize, (rng.next() * H) as usize);
        for dy in 0..SCALE {
            for dx in 0..SCALE {
                let (x, y) = (gx * SCALE + dx, gy * SCALE + dy);
                if x < pw && y < ph {
                    over(&mut px[y * pw + x], fg, 0.05);
                }
            }
        }
    }

    for y in 0..ph {
        let sy = y as f32 / s;
        // Scanlines: one unit of 12 % black every three units.
        let scan = (y / SCALE) % 3 == 0;
        // Fade to the background over the bottom quarter.
        let top = H * 0.75;
        let fade = if sy < top {
            0.0
        } else {
            let t = (sy - top) / (H - top);
            let stops = [(0.0, 0.0), (0.4, 0.45), (0.75, 0.85), (1.0, 1.0)];
            stops.windows(2).find(|w| t <= w[1].0).map_or(1.0, |w| {
                let k = (t - w[0].0) / (w[1].0 - w[0].0);
                w[0].1 + (w[1].1 - w[0].1) * k
            })
        };
        for x in 0..pw {
            let p = &mut px[y * pw + x];
            if scan {
                over(p, black, 0.12);
            }
            over(p, bg, fade);
        }
    }

    let to8 = |v: f32| (v.clamp(0.0, 1.0) * 255.0).round() as u8;
    let rgba = px.iter().flat_map(|p| [to8(p[0]), to8(p[1]), to8(p[2]), to8(p[3])]).collect();
    Layer { width: pw as u32, height: ph as u32, rgba }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn alpha_at(l: &Layer, x: usize, y: usize) -> u8 {
        l.rgba[(y * l.width as usize + x) * 4 + 3]
    }

    #[test]
    fn layer_shape() {
        let l = render(1);
        assert_eq!((l.width, l.height), (1360, 800));
        assert!(alpha_at(&l, 0, 0) > 150);
        assert!(alpha_at(&l, 680, 799) >= 250);
        assert!(alpha_at(&l, 680, 401) < 40);
    }
}
