//! Keyframe animation of clip properties. Every keyframe carries the curve
//! used on the way to the next keyframe.

use crate::ease::Ease;
use serde::{Deserialize, Serialize};

#[derive(Clone, Copy, Debug, PartialEq, Eq, Hash, PartialOrd, Ord, Serialize, Deserialize)]
pub enum Param {
    X,
    Y,
    Zoom,
    Rotation,
    Opacity,
    Volume,
}

impl Param {
    pub const VIDEO: [Param; 5] = [Param::X, Param::Y, Param::Zoom, Param::Rotation, Param::Opacity];

    pub fn name(self) -> &'static str {
        match self {
            Param::X => "Position X",
            Param::Y => "Position Y",
            Param::Zoom => "Zoom",
            Param::Rotation => "Rotation",
            Param::Opacity => "Opacity",
            Param::Volume => "Volume",
        }
    }
}

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Key {
    /// Frame relative to the clip start.
    pub frame: i64,
    pub value: f32,
    /// Curve from this keyframe to the next one.
    pub ease: Ease,
}

/// Keyframes of all animated properties of one clip.
#[derive(Clone, Debug, Default, PartialEq, Serialize, Deserialize)]
pub struct Animation {
    pub curves: Vec<(Param, Vec<Key>)>,
}

impl Animation {
    pub fn is_empty(&self) -> bool {
        self.curves.iter().all(|(_, k)| k.is_empty())
    }

    pub fn keys(&self, p: Param) -> &[Key] {
        self.curves.iter().find(|(q, _)| *q == p).map(|(_, k)| k.as_slice()).unwrap_or(&[])
    }

    fn keys_mut(&mut self, p: Param) -> &mut Vec<Key> {
        if let Some(i) = self.curves.iter().position(|(q, _)| *q == p) {
            return &mut self.curves[i].1;
        }
        self.curves.push((p, Vec::new()));
        &mut self.curves.last_mut().unwrap().1
    }

    pub fn is_animated(&self, p: Param) -> bool {
        !self.keys(p).is_empty()
    }

    /// Value at a (fractional) clip-local frame; `base` when not animated.
    pub fn value(&self, p: Param, local: f64, base: f32) -> f32 {
        let keys = self.keys(p);
        let (Some(first), Some(last)) = (keys.first(), keys.last()) else { return base };
        if local <= first.frame as f64 {
            return first.value;
        }
        if local >= last.frame as f64 {
            return last.value;
        }
        let i = keys.partition_point(|k| (k.frame as f64) <= local) - 1;
        let (a, b) = (keys[i], keys[i + 1]);
        let t = ((local - a.frame as f64) / (b.frame - a.frame).max(1) as f64) as f32;
        a.value + (b.value - a.value) * a.ease.apply(t)
    }

    /// Adds or replaces the keyframe at `frame`.
    pub fn set_key(&mut self, p: Param, frame: i64, value: f32) {
        let keys = self.keys_mut(p);
        match keys.iter_mut().find(|k| k.frame == frame) {
            Some(k) => k.value = value,
            None => {
                let ease = keys.iter().rev().find(|k| k.frame < frame).map(|k| k.ease).unwrap_or(Ease::InOut);
                keys.push(Key { frame, value, ease });
                keys.sort_by_key(|k| k.frame);
            }
        }
    }

    pub fn remove_key(&mut self, p: Param, frame: i64) {
        self.keys_mut(p).retain(|k| k.frame != frame);
        self.curves.retain(|(_, k)| !k.is_empty());
    }

    pub fn clear(&mut self, p: Param) {
        self.curves.retain(|(q, _)| *q != p);
    }

    /// Sets the curve of the segment that contains `frame`.
    pub fn set_ease(&mut self, p: Param, frame: i64, ease: Ease) {
        let keys = self.keys_mut(p);
        if let Some(k) = keys.iter_mut().rev().find(|k| k.frame <= frame) {
            k.ease = ease;
        }
    }

    /// The keyframe whose segment contains `frame` (curve that applies there).
    pub fn segment(&self, p: Param, frame: i64) -> Option<(Key, Key)> {
        let keys = self.keys(p);
        keys.windows(2).find(|w| w[0].frame <= frame && frame < w[1].frame).map(|w| (w[0], w[1]))
    }

    /// All keyframe positions (for the timeline and prev/next navigation).
    pub fn frames(&self) -> Vec<i64> {
        let mut f: Vec<i64> = self.curves.iter().flat_map(|(_, k)| k.iter().map(|k| k.frame)).collect();
        f.sort_unstable();
        f.dedup();
        f
    }

    /// Keeps keyframes inside a trimmed clip: shifts by `delta` frames.
    pub fn shift(&mut self, delta: i64) {
        for (_, keys) in &mut self.curves {
            keys.iter_mut().for_each(|k| k.frame += delta);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn keyframes_interpolate_with_their_curve() {
        let mut a = Animation::default();
        assert_eq!(a.value(Param::Zoom, 5.0, 1.0), 1.0);
        a.set_key(Param::Zoom, 0, 1.0);
        a.set_key(Param::Zoom, 10, 2.0);
        a.set_ease(Param::Zoom, 0, Ease::Linear);
        assert!((a.value(Param::Zoom, 5.0, 0.0) - 1.5).abs() < 1e-5);
        a.set_ease(Param::Zoom, 3, Ease::InOut);
        assert!(a.value(Param::Zoom, 2.0, 0.0) < 1.2, "smooth start");
        assert_eq!(a.value(Param::Zoom, 50.0, 0.0), 2.0);
        a.remove_key(Param::Zoom, 0);
        a.remove_key(Param::Zoom, 10);
        assert!(a.is_empty());
    }
}
