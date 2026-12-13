//! Decides where the mixer reads audio in each block.
//!
//! * Playing / shuttling: the read position moves at a constant speed.
//! * Scrubbing (dragging the playhead): the read position glides after the
//!   mouse like a tape, so dragging sounds smooth instead of repeating the
//!   same few milliseconds over and over.
//! * Seeks and stops are crossfaded, so they never click.

use crate::clock::Clock;
use splice_core::SAMPLE_RATE;

/// Time the audio needs to catch up with the dragged playhead.
const LAG_SECS: f64 = 0.06;
/// Fastest scrub speed (× normal speed).
const MAX_SCRUB_SPEED: f64 = 6.0;
/// Scrubs farther away than this jump there (with a crossfade).
const JUMP_SECS: f64 = 0.4;
/// Crossfade length for seeks, in device frames.
const XFADE: usize = 256;

#[derive(Default)]
pub struct Motion {
    /// Engine samples per device frame.
    vel: f64,
    level: f32,
    last_end: Option<f64>,
    /// Read position and weight per device frame for this block.
    pub pos: Vec<f64>,
    pub weight: Vec<f32>,
    /// Fading tail of the position before a seek.
    pub old_pos: Vec<f64>,
    pub old_weight: Vec<f32>,
}

impl Motion {
    /// Plans one block. Returns false when the block is silent.
    pub fn plan(&mut self, clock: &Clock, frames: usize, ratio: f64) -> bool {
        self.pos.clear();
        self.weight.clear();
        self.old_pos.clear();
        self.old_weight.clear();
        let playing = clock.is_playing();
        let from = clock.position();
        let mut start = from;
        let (v1, l1, moves) = match clock.scrub_target() {
            Some(target) if clock.scrub_audio() => {
                let dist = target - start;
                if dist.abs() > JUMP_SECS * SAMPLE_RATE as f64 {
                    start = target - dist.signum() * LAG_SECS * 0.5 * SAMPLE_RATE as f64;
                }
                let max = MAX_SCRUB_SPEED * ratio;
                let v = ((target - start) * ratio / (LAG_SECS * SAMPLE_RATE as f64)).clamp(-max, max);
                // Nearly still: fade out instead of holding a frozen sample.
                (v, (v.abs() / (0.3 * ratio)).min(1.0) as f32, true)
            }
            Some(target) => {
                clock.move_from(from, target);
                (0.0, 0.0, false)
            }
            None if playing => (ratio * clock.speed() as f64, 1.0, true),
            None => (self.vel, 0.0, false),
        };
        if !moves && self.level <= 0.0 {
            self.vel = 0.0;
            self.last_end = None;
            return false;
        }
        let jumped = self.last_end.is_some_and(|e| (e - start).abs() > 1.0);
        let (v0, l0) = (self.vel, self.level);
        let inv = 1.0 / frames.max(1) as f64;
        let mut p = start;
        for i in 0..frames {
            let w = (i + 1) as f64 * inv;
            let mut g = l0 + (l1 - l0) * w as f32;
            if jumped {
                g *= ((i + 1) as f32 / XFADE as f32).min(1.0);
            }
            self.pos.push(p);
            self.weight.push(g);
            p += v0 + (v1 - v0) * w;
        }
        if let (true, Some(old)) = (jumped && l0 > 0.0, self.last_end) {
            for i in 0..frames.min(XFADE) {
                self.old_pos.push(old + v0 * i as f64);
                self.old_weight.push(l0 * (1.0 - (i + 1) as f32 / XFADE as f32));
            }
        }
        self.vel = v1;
        self.level = l1;
        if moves {
            self.last_end = Some(p);
            clock.finish_block(from, p);
        } else {
            // Stopping: the fade-out tail does not move the playhead.
            self.last_end = None;
        }
        true
    }

    /// Lowest and highest read position of this block.
    pub fn span(&self) -> (f64, f64) {
        self.pos.iter().chain(&self.old_pos).fold((f64::MAX, f64::MIN), |(lo, hi), p| (lo.min(*p), hi.max(*p + 1.0)))
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn clock() -> Clock {
        let c = Clock::new();
        c.set_end(480_000.0);
        c
    }

    #[test]
    fn scrub_glides_without_jumps() {
        let (c, mut m) = (clock(), Motion::default());
        c.set_position(48_000.0);
        c.set_scrub(Some(52_000.0));
        let mut last = None::<f64>;
        for _ in 0..40 {
            assert!(m.plan(&c, 480, 1.0));
            for w in m.pos.windows(2) {
                assert!((w[1] - w[0]).abs() <= MAX_SCRUB_SPEED + 1e-9, "no step larger than the speed limit");
            }
            if let Some(l) = last {
                assert!((m.pos[0] - l).abs() <= MAX_SCRUB_SPEED + 1e-9, "blocks join up");
            }
            last = m.pos.last().copied();
        }
        assert!((c.position() - 52_000.0).abs() < 50.0, "caught up: {}", c.position());
        // Mouse held still: audio fades to silence instead of looping.
        for _ in 0..10 {
            m.plan(&c, 480, 1.0);
        }
        assert!(m.weight.iter().all(|w| *w < 0.05));
    }

    #[test]
    fn seek_during_playback_crossfades() {
        let (c, mut m) = (clock(), Motion::default());
        c.set_playing(true);
        m.plan(&c, 480, 1.0);
        let end = c.position();
        c.set_position(200_000.0);
        assert!(m.plan(&c, 480, 1.0));
        assert_eq!(m.pos[0], 200_000.0);
        assert!(m.weight[0] < 0.01, "new position fades in");
        assert!(m.old_weight[0] > 0.99 && m.old_pos[0] == end, "old position fades out");
        c.set_playing(false);
        assert!(m.plan(&c, 480, 1.0), "stop renders a fade-out tail");
        assert!(m.weight.last().unwrap() < &0.01);
        assert!(!m.plan(&c, 480, 1.0));
    }
}
