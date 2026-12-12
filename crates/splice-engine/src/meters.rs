use parking_lot::Mutex;
use splice_core::TrackId;
use std::collections::HashMap;

/// Peak levels written by the mixer, read by the UI meters.
#[derive(Default)]
pub struct Meters {
    inner: Mutex<MeterSnapshot>,
}

#[derive(Clone, Default, Debug)]
pub struct MeterSnapshot {
    /// Per audio track, per channel peak (linear).
    pub tracks: HashMap<TrackId, Vec<f32>>,
    pub master: Vec<f32>,
}

impl Meters {
    /// Called from the audio thread: never blocks (skips if the UI holds the lock).
    pub fn publish(&self, tracks: &[(TrackId, Vec<f32>)], master: &[f32]) {
        if let Some(mut g) = self.inner.try_lock() {
            for (id, peaks) in tracks {
                let e = g.tracks.entry(*id).or_default();
                e.resize(peaks.len(), 0.0);
                e.iter_mut().zip(peaks).for_each(|(a, b)| *a = a.max(*b));
            }
            g.master.resize(master.len(), 0.0);
            g.master.iter_mut().zip(master).for_each(|(a, b)| *a = a.max(*b));
        }
    }

    /// Takes the peaks accumulated since the last call.
    pub fn take(&self) -> MeterSnapshot {
        std::mem::take(&mut *self.inner.lock())
    }
}
