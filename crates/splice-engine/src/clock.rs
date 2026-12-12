use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering::Relaxed};

/// Playback position shared between UI, audio and decode threads.
/// Position is stored in samples at the engine rate (48 kHz) as `f64` bits.
#[derive(Default)]
pub struct Clock {
    pos: AtomicU64,
    playing: AtomicBool,
    /// Shuttle speed (J/K/L): 1 = normal, -1 = reverse, 2/4/8 = fast.
    speed: AtomicI32,
    /// Sample position where playback stops (timeline end).
    end: AtomicU64,
}

impl Clock {
    pub fn new() -> Self {
        let c = Self::default();
        c.speed.store(1, Relaxed);
        c
    }

    pub fn position(&self) -> f64 {
        f64::from_bits(self.pos.load(Relaxed))
    }

    pub fn set_position(&self, samples: f64) {
        self.pos.store(samples.max(0.0).to_bits(), Relaxed);
    }

    pub fn is_playing(&self) -> bool {
        self.playing.load(Relaxed)
    }

    pub fn set_playing(&self, on: bool) {
        self.playing.store(on, Relaxed);
    }

    pub fn speed(&self) -> i32 {
        self.speed.load(Relaxed)
    }

    pub fn set_speed(&self, s: i32) {
        self.speed.store(s.clamp(-16, 16), Relaxed);
    }

    pub fn set_end(&self, samples: f64) {
        self.end.store(samples.to_bits(), Relaxed);
    }

    /// Advances by `samples` (scaled by speed). Stops at the start/end.
    pub fn advance(&self, samples: f64) {
        if !self.is_playing() {
            return;
        }
        let end = f64::from_bits(self.end.load(Relaxed));
        let next = self.position() + samples * self.speed() as f64;
        if next <= 0.0 || (end > 0.0 && next >= end) {
            self.set_position(next.clamp(0.0, end.max(0.0)));
            self.set_playing(false);
            return;
        }
        self.set_position(next);
    }
}
