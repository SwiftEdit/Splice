//! The splash animation (taken over from FADE): a tunnel of video frames
//! rushing towards the viewer, two spiral trails and tumbling clips, in the
//! Splice accent. Renderer-independent: `Scene::shapes` lists what to draw,
//! back to front, in a 680 × 400 space; `egui` and `gp` paint the list.
//!
//! Glows are wider, fainter strokes underneath (no blur in either
//! renderer); vignette, grain and scanlines are a pre-rendered image on top
//! (`atmosphere`).

pub mod atmosphere;
mod draw;
pub mod egui_paint;
pub mod gp_paint;
mod mesh;

pub use draw::Shape;
use mesh::{centroid, cross, dot, norm, rot, sub, Mesh, V3};

pub const W: f32 = 680.0;
pub const H: f32 = 400.0;
/// Focal length.
const F: f32 = 420.0;
/// Frame size in world units.
const FW: f32 = 300.0;
const FH: f32 = 169.0;
const ZN: f32 = 40.0;
const ZF: f32 = 1900.0;
const DZ: f32 = 30.0;
/// `round((ZF - ZN) / DZ)`.
const N: usize = 62;
const SPAN: f32 = N as f32 * DZ;
/// World units per second while loading, and after.
pub const SPEED_LOADING: f32 = 240.0;
pub const SPEED_IDLE: f32 = 90.0;
const CLIP_COUNT: usize = 16;
/// Discs used to fake the centre glow's radial gradient.
const STEPS: u8 = 14;

const FG: [f32; 3] = [237.0, 237.0, 237.0];
/// Splice orange (`theme::ACCENT`).
const ACC: [f32; 3] = [255.0, 106.0, 43.0];
/// Splash background (`theme::BG_DEEP`).
pub const BG: [f32; 3] = [20.0, 20.0, 22.0];

#[derive(Debug, Clone, Copy)]
struct Ring {
    z: f32,
    id: u64,
}

#[derive(Debug, Clone, Copy)]
struct Clip {
    z: f32,
    accent: bool,
    lx: f32,
    ly: f32,
    ang: V3,
    spin: V3,
}

#[derive(Debug, Clone, Copy)]
struct Trail {
    phase: f32,
    color: [f32; 3],
    alpha: f32,
    blur: f32,
}

const TRAILS: [Trail; 2] = [
    Trail { phase: 0.0, color: ACC, alpha: 1.0, blur: 14.0 },
    Trail { phase: std::f32::consts::PI, color: FG, alpha: 0.45, blur: 6.0 },
];

/// Small deterministic PRNG (xorshift64*), enough for scattering clips.
#[derive(Debug, Clone)]
pub struct Rng(u64);

impl Rng {
    pub fn new(seed: u64) -> Self {
        Self(seed | 1)
    }

    /// Uniform in `[0, 1)`.
    #[allow(clippy::should_implement_trait)]
    pub fn next(&mut self) -> f32 {
        self.0 ^= self.0 >> 12;
        self.0 ^= self.0 << 25;
        self.0 ^= self.0 >> 27;
        let x = self.0.wrapping_mul(0x2545_f491_4f6c_dd1d);
        (x >> 40) as f32 / (1u64 << 24) as f32
    }
}

pub struct Scene {
    rings: Vec<Ring>,
    clips: Vec<Clip>,
    next_id: u64,
    /// Distance travelled; drives the tunnel's bends.
    s: f32,
    /// Seconds since start; drives mesh spin.
    t: f32,
    rng: Rng,
    oct: Mesh,
    cube: Mesh,
    light: V3,
}

#[derive(Debug, Clone, Copy)]
struct Bend {
    ox: f32,
    oy: f32,
    rot: f32,
}

fn rgba(c: [f32; 3], a: f32) -> [f32; 4] {
    [c[0] / 255.0, c[1] / 255.0, c[2] / 255.0, a.clamp(0.0, 1.0)]
}

fn fog(z: f32) -> f32 {
    (1.0 - z / ZF).clamp(0.0, 1.0).powf(1.4) * ((z - ZN) / 140.0).clamp(0.0, 1.0)
}

enum Item {
    Ring(usize),
    Diamond(usize),
    Segment(usize, Trail),
    Clip(usize),
}

impl Scene {
    pub fn new(seed: u64) -> Self {
        let mut scene = Self {
            rings: Vec::with_capacity(N),
            clips: Vec::with_capacity(CLIP_COUNT),
            next_id: N as u64,
            s: 0.0,
            t: 0.0,
            rng: Rng::new(seed),
            oct: Mesh::octahedron(),
            cube: Mesh::cube(),
            light: norm([-0.5, -0.65, -0.6]),
        };
        for i in 0..N {
            scene.rings.push(Ring { z: ZN + i as f32 * DZ, id: i as u64 });
        }
        for c in 0..CLIP_COUNT {
            let mut clip = Clip { z: ZN + (c as f32 + 0.5) * (SPAN / CLIP_COUNT as f32), accent: c % 4 == 0, lx: 0.0, ly: 0.0, ang: [0.0; 3], spin: [0.0; 3] };
            scene.place_clip(&mut clip);
            scene.clips.push(clip);
        }
        scene.rings.sort_by(|a, b| b.z.total_cmp(&a.z));
        scene
    }

    /// A scene with a time-based seed (a different look on every start).
    pub fn random() -> Self {
        let seed = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).map_or(1, |d| d.as_secs() ^ u64::from(d.subsec_nanos()));
        Self::new(seed)
    }

    fn place_clip(&mut self, o: &mut Clip) {
        let r = &mut self.rng;
        let mut lx = (r.next() * 2.0 - 1.0) * 120.0;
        let ly = (r.next() * 2.0 - 1.0) * 62.0;
        // Keep the centre of the tunnel clear.
        if lx.abs() < 55.0 && ly.abs() < 32.0 {
            lx += if lx < 0.0 { -65.0 } else { 65.0 };
        }
        o.lx = lx;
        o.ly = ly;
        o.ang = [r.next() * 6.0, r.next() * 6.0, r.next() * 6.0];
        o.spin = [(r.next() - 0.5) * 1.6, (r.next() - 0.5) * 1.6, (r.next() - 0.5) * 1.2];
    }

    /// Moves the camera forward by `speed * dt` world units.
    pub fn advance(&mut self, dt: f32, speed: f32) {
        let d = speed * dt;
        self.s += d;
        self.t += dt;
        for ring in &mut self.rings {
            ring.z -= d;
            if ring.z < ZN {
                ring.z += SPAN;
                ring.id = self.next_id;
                self.next_id += 1;
            }
        }
        let mut clips = std::mem::take(&mut self.clips);
        for clip in &mut clips {
            clip.z -= d;
            if clip.z < ZN {
                clip.z += SPAN;
                self.place_clip(clip);
            }
        }
        self.clips = clips;
        self.rings.sort_by(|a, b| b.z.total_cmp(&a.z));
    }

    fn bend(&self, z: f32) -> Bend {
        let k = (z / ZF).clamp(0.0, 1.0);
        let q = z + self.s;
        Bend { ox: 170.0 * (q * 0.0021).sin() * k, oy: 95.0 * (q * 0.0017 + 1.3).sin() * k, rot: 0.5 * (q * 0.0011).sin() + z * 0.0005 }
    }

    fn world(lx: f32, ly: f32, z: f32, b: Bend) -> V3 {
        let (sn, cs) = b.rot.sin_cos();
        [lx * cs - ly * sn + b.ox, lx * sn + ly * cs + b.oy, z]
    }

    fn screen(p: V3) -> [f32; 2] {
        [W / 2.0 + F * p[0] / p[2], H / 2.0 + F * p[1] / p[2]]
    }

    fn project(lx: f32, ly: f32, z: f32, b: Bend) -> [f32; 2] {
        Self::screen(Self::world(lx, ly, z, b))
    }

    fn rect_points(z: f32, b: Bend, sc: f32) -> Vec<[f32; 2]> {
        let (hw, hh) = (FW / 2.0 * sc, FH / 2.0 * sc);
        vec![Self::project(-hw, -hh, z, b), Self::project(hw, -hh, z, b), Self::project(hw, hh, z, b), Self::project(-hw, hh, z, b)]
    }

    fn trail_point(&self, z: f32, phase: f32) -> [f32; 2] {
        let a = (z + self.s) * 0.006 + phase;
        Self::project(FW / 2.0 * 0.78 * a.cos(), FH / 2.0 * 0.78 * a.sin(), z, self.bend(z))
    }

    /// Everything to draw this frame, back to front (painter's algorithm).
    pub fn shapes(&self) -> Vec<Shape> {
        let mut out = Vec::with_capacity(900);
        out.push(Shape::Rect { min: [0.0, 0.0], max: [W, H], color: rgba(BG, 1.0) });
        // Faint accent glow in the centre: stacked discs adding up to ~0.07.
        for i in 0..STEPS {
            let r = 320.0 * (1.0 - f32::from(i) / f32::from(STEPS));
            out.push(Shape::Circle { center: [W / 2.0, H / 2.0], radius: r, color: rgba(ACC, 0.077 / f32::from(STEPS)) });
        }
        for (_, item) in self.items() {
            self.item(&mut out, &item);
        }
        out
    }

    fn ring(&self, out: &mut Vec<Shape>, ring: Ring) {
        let a = fog(ring.z);
        if a <= 0.003 {
            return;
        }
        let b = self.bend(ring.z);
        let lw = (F / ring.z * 0.9).clamp(0.4, 2.4);
        out.push(Shape::Outline { points: Self::rect_points(ring.z, b, 1.0), width: lw, color: rgba(FG, a * 0.55) });
        out.push(Shape::Outline { points: Self::rect_points(ring.z, b, 0.9), width: lw * 0.6, color: rgba(FG, a * 0.14) });
    }

    fn segment(&self, out: &mut Vec<Shape>, r1: Ring, r2: Ring, tr: Trail) {
        let a = fog(r1.z).min(fog(r2.z));
        if a <= 0.01 {
            return;
        }
        let (p1, p2) = (self.trail_point(r1.z, tr.phase), self.trail_point(r2.z, tr.phase));
        let width = (F / r2.z * 2.2).clamp(0.6, 5.0);
        // Glow: two soft, wide passes under the core stroke.
        for (extra, alpha) in [(tr.blur * 0.55, 0.10), (tr.blur * 0.25, 0.22)] {
            out.push(Shape::Line { a: p1, b: p2, width: width + extra, color: rgba(tr.color, a * tr.alpha * alpha) });
        }
        out.push(Shape::Line { a: p1, b: p2, width, color: rgba(tr.color, a * tr.alpha) });
    }

    #[allow(clippy::too_many_arguments)]
    fn mesh(&self, out: &mut Vec<Shape>, mesh: &Mesh, (lx, ly, z): (f32, f32, f32), scale: V3, ang: V3, base: [f32; 3], alpha: f32, glow: bool) {
        if alpha <= 0.01 || z < ZN * 0.8 {
            return;
        }
        let b = self.bend(z);
        let pts: Vec<V3> = mesh
            .v
            .iter()
            .map(|v| {
                let r = rot([v[0] * scale[0], v[1] * scale[1], v[2] * scale[2]], ang);
                Self::world(lx + r[0], ly + r[1], z + r[2], b)
            })
            .collect();
        let mut visible: Vec<(&Vec<usize>, V3, f32)> = mesh
            .f
            .iter()
            .filter_map(|fc| {
                let n = cross(sub(pts[fc[1]], pts[fc[0]]), sub(pts[fc[2]], pts[fc[0]]));
                let ce = centroid(&pts, fc);
                (dot(n, ce) < 0.0).then(|| (fc, norm(n), ce[2]))
            })
            .collect();
        visible.sort_by(|a, b| b.2.total_cmp(&a.2));
        for (fc, n, _) in visible {
            let k = 0.28 + 0.72 * dot(n, self.light).max(0.0);
            let points: Vec<[f32; 2]> = fc.iter().map(|&i| Self::screen(pts[i])).collect();
            if glow {
                out.push(Shape::Outline { points: points.clone(), width: 4.0, color: rgba(ACC, alpha * 0.18) });
            }
            out.push(Shape::Polygon { points: points.clone(), color: rgba([base[0] * k, base[1] * k, base[2] * k], alpha) });
            out.push(Shape::Outline { points, width: 0.6, color: rgba([255.0; 3], alpha * 0.1) });
        }
    }

    fn item(&self, out: &mut Vec<Shape>, item: &Item) {
        match *item {
            Item::Ring(i) => self.ring(out, self.rings[i]),
            Item::Segment(i, tr) => self.segment(out, self.rings[i], self.rings[i + 1], tr),
            Item::Diamond(i) => {
                let r = self.rings[i];
                let (id, t) = (r.id as f32, self.t);
                self.mesh(out, &self.oct, (-FW / 2.0, -FH / 2.0, r.z), [10.0, 10.0, 13.0], [t * 1.3 + id, t * 0.9 + id * 0.7, t * 0.5], ACC, fog(r.z), true);
            }
            Item::Clip(i) => {
                let (o, t) = (self.clips[i], self.t);
                let ang = [o.ang[0] + o.spin[0] * t, o.ang[1] + o.spin[1] * t, o.ang[2] + o.spin[2] * t];
                self.mesh(out, &self.cube, (o.lx, o.ly, o.z), [26.0, 8.0, 7.0], ang, if o.accent { ACC } else { FG }, fog(o.z) * 0.95, o.accent);
            }
        }
    }

    fn items(&self) -> Vec<(f32, Item)> {
        let mut items = Vec::with_capacity(N * 4 + CLIP_COUNT);
        for (i, r) in self.rings.iter().enumerate() {
            items.push((r.z, Item::Ring(i)));
            if r.id % 6 == 0 {
                items.push((r.z - 1.0, Item::Diamond(i)));
            }
        }
        for i in 0..self.rings.len() - 1 {
            let z = (self.rings[i].z + self.rings[i + 1].z) / 2.0;
            for tr in TRAILS {
                items.push((z, Item::Segment(i, tr)));
            }
        }
        for (i, c) in self.clips.iter().enumerate() {
            items.push((c.z, Item::Clip(i)));
        }
        items.sort_by(|a, b| b.0.total_cmp(&a.0));
        items
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn tunnel_constants() {
        assert_eq!(N, ((ZF - ZN) / DZ).round() as usize);
    }

    #[test]
    fn rings_wrap_and_stay_sorted() {
        let mut s = Scene::new(7);
        for _ in 0..600 {
            s.advance(1.0 / 60.0, SPEED_LOADING);
        }
        assert!(s.rings.windows(2).all(|w| w[0].z >= w[1].z));
        assert!(s.rings.iter().all(|r| (ZN..ZN + SPAN).contains(&r.z)));
        assert!(s.clips.iter().all(|c| (ZN..ZN + SPAN).contains(&c.z)));
        assert!(s.shapes().len() > 100);
    }
}
