use std::sync::atomic::{AtomicBool, AtomicI32, AtomicU64, Ordering::Relaxed};

/// Playback position shared between UI, audio and decode threads.
/// Position is stored in samples at the engine rate (48 kHz) as `f64` bits.
pub struct Clock {
    pos: AtomicU64,
    playing: AtomicBool,
    /// Shuttle speed (J/K/L): 1 = normal, -1 = reverse, 2/4/8 = fast.
    speed: AtomicI32,
    /// Sample position where playback stops (timeline end).
    end: AtomicU64,
    /// Where the user is dragging the playhead to (NaN = not scrubbing).
    scrub: AtomicU64,
    /// Play audio while scrubbing.
    scrub_audio: AtomicBool,
}

impl Default for Clock {
    fn default() -> Self {
        Self {
            pos: AtomicU64::new(0f64.to_bits()),
            playing: AtomicBool::new(false),
            speed: AtomicI32::new(1),
            end: AtomicU64::new(0f64.to_bits()),
            scrub: AtomicU64::new(f64::NAN.to_bits()),
            scrub_audio: AtomicBool::new(true),
        }
    }
}

impl Clock {
    pub fn new() -> Self {
        Self::default()
    }

    pub fn position(&self) -> f64 {
        f64::from_bits(self.pos.load(Relaxed))
    }

    /// Position the viewer shows: the scrub target while dragging, so the
    /// picture follows the mouse even though the audio glides behind it.
    pub fn display_position(&self) -> f64 {
        self.scrub_target().unwrap_or_else(|| self.position())
    }

    pub fn set_position(&self, samples: f64) {
        self.pos.store(samples.max(0.0).to_bits(), Relaxed);
    }

    /// Moves from `from` to `to` unless someone seeked in between.
    pub fn move_from(&self, from: f64, to: f64) {
        let _ = self.pos.compare_exchange(from.to_bits(), to.max(0.0).to_bits(), Relaxed, Relaxed);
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

    pub fn end(&self) -> f64 {
        f64::from_bits(self.end.load(Relaxed))
    }

    pub fn set_end(&self, samples: f64) {
        self.end.store(samples.to_bits(), Relaxed);
    }

    pub fn scrub_target(&self) -> Option<f64> {
        Some(f64::from_bits(self.scrub.load(Relaxed))).filter(|v| !v.is_nan())
    }

    pub fn set_scrub(&self, target: Option<f64>) {
        let end = self.end();
        let v = target.map(|t| t.clamp(0.0, end.max(0.0))).unwrap_or(f64::NAN);
        self.scrub.store(v.to_bits(), Relaxed);
    }

    pub fn scrub_audio(&self) -> bool {
        self.scrub_audio.load(Relaxed)
    }

    pub fn set_scrub_audio(&self, on: bool) {
        self.scrub_audio.store(on, Relaxed);
    }

    /// Ends a played block at `to`; stops at the start or the end.
    pub fn finish_block(&self, from: f64, to: f64) {
        let end = self.end();
        if self.is_playing() && self.scrub_target().is_none() && (to <= 0.0 || (end > 0.0 && to >= end)) {
            self.move_from(from, to.clamp(0.0, end.max(0.0)));
            self.set_playing(false);
            return;
        }
        self.move_from(from, to);
    }
}
