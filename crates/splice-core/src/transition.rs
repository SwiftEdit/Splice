//! Transitions between two clips on the same track. A transition belongs to
//! the clip that comes *in* (B) and is centred on its start: the outgoing
//! clip (A) keeps playing past its end, B starts early (media handles; the
//! first/last frame is held when the file has no more material). A clip with
//! a transition but no clip right before it transitions in from the tracks
//! below.

use crate::ease::Ease;
use crate::{Clip, Timeline, TrackId};
use serde::{Deserialize, Serialize};

pub use crate::transition_kind::TransitionKind;

#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transition {
    pub kind: TransitionKind,
    /// Length in frames, centred on the cut.
    pub duration: i64,
    pub ease: Ease,
}

impl Transition {
    pub fn new(kind: TransitionKind, duration: i64) -> Self {
        Self { kind, duration: duration.max(2), ease: kind.default_ease() }
    }

    /// Frames before the cut.
    pub fn pre(&self) -> i64 {
        self.duration / 2
    }

    /// Frames after the cut.
    pub fn post(&self) -> i64 {
        self.duration - self.pre()
    }
}

/// What one track shows at a frame.
#[derive(Clone, Copy, Debug)]
pub enum Layer<'a> {
    Clip(&'a Clip),
    /// Transition from `a` (or nothing) to `b`; `t` is the eased progress.
    Mix { a: Option<&'a Clip>, b: &'a Clip, kind: TransitionKind, t: f32 },
}

impl Clip {
    /// Timeline range of this clip's incoming transition.
    pub fn transition_window(&self) -> Option<(i64, i64)> {
        let tr = self.transition?;
        Some((self.start - tr.pre(), self.start + tr.post()))
    }
}

impl Timeline {
    /// The clip right before `b` on its track (ends exactly where `b` starts).
    pub fn clip_before(&self, b: &Clip) -> Option<&Clip> {
        self.clips_on(b.track).find(|c| c.enabled && c.id != b.id && c.end() == b.start)
    }

    /// The clip right after `a` that has a transition from `a`.
    pub fn transition_after(&self, a: &Clip) -> Option<&Clip> {
        self.clips_on(a.track).find(|c| c.enabled && c.id != a.id && c.start == a.end() && c.transition.is_some())
    }

    /// What `track` shows at (fractional) frame `f`, transitions included.
    pub fn layer_at(&self, track: TrackId, f: f64) -> Option<Layer<'_>> {
        let frame = f.floor() as i64;
        for b in self.clips_on(track).filter(|c| c.enabled) {
            let (Some(tr), Some((w0, w1))) = (b.transition, b.transition_window()) else { continue };
            if frame >= w0 && frame < w1 {
                let t = ((f - w0 as f64) / tr.duration.max(1) as f64) as f32;
                return Some(Layer::Mix { a: self.clip_before(b), b, kind: tr.kind, t: tr.ease.apply(t) });
            }
        }
        self.clip_at(track, frame).filter(|c| c.enabled).map(Layer::Clip)
    }

    /// Range a clip is heard or seen, including transition overlaps.
    pub fn play_range(&self, c: &Clip) -> (i64, i64) {
        let pre = c.transition.map(|t| t.pre()).unwrap_or(0);
        let post = self.transition_after(c).and_then(|b| b.transition).map(|t| t.post()).unwrap_or(0);
        (c.start - pre, c.end() + post)
    }

    /// Equal-power audio crossfades of `c` (computed once per block).
    pub fn crossfade(&self, c: &Clip) -> Crossfade {
        let span = |b: &Clip| Some((b.transition_window()?.0 as f64, b.transition?.duration.max(1) as f64));
        Crossfade { fade_in: span(c), fade_out: self.transition_after(c).and_then(span) }
    }
}

/// Transition windows (start, length) a clip fades in and out over.
#[derive(Clone, Copy, Debug, Default)]
pub struct Crossfade {
    pub fade_in: Option<(f64, f64)>,
    pub fade_out: Option<(f64, f64)>,
}

impl Crossfade {
    pub fn gain(&self, f: f64) -> f32 {
        let mut g = 1.0;
        if let Some((w0, d)) = self.fade_in {
            g *= (((f - w0) / d).clamp(0.0, 1.0) as f32 * std::f32::consts::FRAC_PI_2).sin();
        }
        if let Some((w0, d)) = self.fade_out {
            g *= (((f - w0) / d).clamp(0.0, 1.0) as f32 * std::f32::consts::FRAC_PI_2).cos();
        }
        g
    }
}
