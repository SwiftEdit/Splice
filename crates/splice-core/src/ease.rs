//! Easing curves: how an animation moves from 0 to 1 over time.
//! Used by fades, keyframes and transitions, in preview and export alike.

use serde::{Deserialize, Serialize};

/// CSS-style cubic bezier from (0,0) to (1,1) with two control points.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Bezier {
    pub x1: f32,
    pub y1: f32,
    pub x2: f32,
    pub y2: f32,
}

impl Bezier {
    pub const fn new(x1: f32, y1: f32, x2: f32, y2: f32) -> Self {
        Self { x1, y1, x2, y2 }
    }

    fn axis(a: f32, b: f32, s: f32) -> f32 {
        let u = 1.0 - s;
        3.0 * u * u * s * a + 3.0 * u * s * s * b + s * s * s
    }

    /// y for a given x (time), solved by bisection: exact and stable.
    pub fn y_at(&self, x: f32) -> f32 {
        let (x1, x2) = (self.x1.clamp(0.0, 1.0), self.x2.clamp(0.0, 1.0));
        let (mut lo, mut hi) = (0.0f32, 1.0f32);
        for _ in 0..24 {
            let mid = (lo + hi) * 0.5;
            if Self::axis(x1, x2, mid) < x {
                lo = mid;
            } else {
                hi = mid;
            }
        }
        Self::axis(self.y1, self.y2, (lo + hi) * 0.5)
    }
}

#[derive(Clone, Copy, Debug, Default, PartialEq, Serialize, Deserialize)]
pub enum Ease {
    #[default]
    Linear,
    /// Starts slowly, ends fast.
    In,
    /// Starts fast, ends slowly.
    Out,
    /// Starts slowly, speeds up, slows down again.
    InOut,
    /// Like `InOut`, but much stronger.
    Sharp,
    /// Overshoots a little and settles.
    Back,
    Bounce,
    Elastic,
    Custom(Bezier),
}

impl Ease {
    /// The presets offered in the curve picker.
    pub const PRESETS: [Ease; 8] = [Ease::Linear, Ease::In, Ease::Out, Ease::InOut, Ease::Sharp, Ease::Back, Ease::Bounce, Ease::Elastic];

    pub fn name(self) -> &'static str {
        match self {
            Ease::Linear => "Linear",
            Ease::In => "Ease In",
            Ease::Out => "Ease Out",
            Ease::InOut => "Smooth",
            Ease::Sharp => "Strong",
            Ease::Back => "Overshoot",
            Ease::Bounce => "Bounce",
            Ease::Elastic => "Elastic",
            Ease::Custom(_) => "Custom",
        }
    }

    /// The bezier a preset starts from when the user edits its handles.
    pub fn bezier(self) -> Bezier {
        match self {
            Ease::Linear => Bezier::new(0.25, 0.25, 0.75, 0.75),
            Ease::In => Bezier::new(0.42, 0.0, 1.0, 1.0),
            Ease::Out => Bezier::new(0.0, 0.0, 0.58, 1.0),
            Ease::InOut => Bezier::new(0.45, 0.0, 0.55, 1.0),
            Ease::Sharp => Bezier::new(0.83, 0.0, 0.17, 1.0),
            Ease::Back => Bezier::new(0.34, 1.56, 0.64, 1.0),
            Ease::Bounce | Ease::Elastic => Bezier::new(0.3, 0.0, 0.2, 1.0),
            Ease::Custom(b) => b,
        }
    }

    /// Maps linear progress `t` (0..=1) to eased progress. `Back` and
    /// `Elastic` briefly go past 1.
    pub fn apply(self, t: f32) -> f32 {
        let t = t.clamp(0.0, 1.0);
        match self {
            Ease::Linear => t,
            Ease::In => t * t * t,
            Ease::Out => 1.0 - (1.0 - t).powi(3),
            Ease::InOut => 0.5 - 0.5 * (std::f32::consts::PI * t).cos(),
            Ease::Sharp => {
                if t < 0.5 {
                    16.0 * t.powi(5)
                } else {
                    1.0 - (-2.0 * t + 2.0).powi(5) / 2.0
                }
            }
            Ease::Back => {
                let (c1, c3) = (1.70158, 2.70158);
                1.0 + c3 * (t - 1.0).powi(3) + c1 * (t - 1.0).powi(2)
            }
            Ease::Bounce => bounce(t),
            Ease::Elastic => {
                if t <= 0.0 || t >= 1.0 {
                    t
                } else {
                    2f32.powf(-10.0 * t) * ((t * 10.0 - 0.75) * (2.0 * std::f32::consts::PI / 3.0)).sin() + 1.0
                }
            }
            Ease::Custom(b) => b.y_at(t),
        }
    }
}

fn bounce(t: f32) -> f32 {
    let (n, d) = (7.5625, 2.75);
    if t < 1.0 / d {
        n * t * t
    } else if t < 2.0 / d {
        let t = t - 1.5 / d;
        n * t * t + 0.75
    } else if t < 2.5 / d {
        let t = t - 2.25 / d;
        n * t * t + 0.9375
    } else {
        let t = t - 2.625 / d;
        n * t * t + 0.984375
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn curves_start_at_0_and_end_at_1() {
        for e in Ease::PRESETS.into_iter().chain([Ease::Custom(Bezier::new(0.1, 0.7, 0.3, 1.0))]) {
            assert!(e.apply(0.0).abs() < 1e-3, "{e:?} start");
            assert!((e.apply(1.0) - 1.0).abs() < 1e-3, "{e:?} end");
        }
        // Smooth: slow at both ends, fast in the middle.
        let s = Ease::InOut;
        assert!(s.apply(0.1) < 0.1 && s.apply(0.9) > 0.9);
        let b = Bezier::new(0.42, 0.0, 0.58, 1.0);
        assert!((b.y_at(0.5) - 0.5).abs() < 1e-3);
    }
}
