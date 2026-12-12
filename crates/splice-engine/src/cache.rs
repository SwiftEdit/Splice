use parking_lot::Mutex;
use splice_core::MediaId;
use splice_media::VideoFrame;
use std::collections::HashMap;
use std::sync::Arc;

pub type FrameKey = (MediaId, i64);

/// RAM cache of decoded frames, keyed by source position (see crate docs).
pub struct FrameCache {
    inner: Mutex<Inner>,
}

#[derive(Default)]
struct Inner {
    map: HashMap<FrameKey, Entry>,
    bytes: usize,
    budget: usize,
    tick: u64,
    hits: u64,
    misses: u64,
}

struct Entry {
    frame: Arc<VideoFrame>,
    used: u64,
}

#[derive(Clone, Copy, Debug, Default)]
pub struct CacheStats {
    pub bytes: usize,
    pub budget: usize,
    pub frames: usize,
    pub hits: u64,
    pub misses: u64,
}

impl FrameCache {
    pub fn new(budget: usize) -> Self {
        Self { inner: Mutex::new(Inner { budget, ..Default::default() }) }
    }

    pub fn set_budget(&self, budget: usize) {
        self.inner.lock().budget = budget;
    }

    pub fn contains(&self, key: &FrameKey) -> bool {
        self.inner.lock().map.contains_key(key)
    }

    /// Exact lookup for display (counts hits/misses).
    pub fn get(&self, key: &FrameKey) -> Option<Arc<VideoFrame>> {
        let mut g = self.inner.lock();
        g.tick += 1;
        let tick = g.tick;
        match g.map.get_mut(key) {
            Some(e) => {
                e.used = tick;
                let f = e.frame.clone();
                g.hits += 1;
                Some(f)
            }
            None => {
                g.misses += 1;
                None
            }
        }
    }

    /// Closest cached frame at or before `key` (within `max_back` frames);
    /// used so the viewer holds a picture instead of flashing black.
    pub fn nearest(&self, key: &FrameKey, max_back: i64) -> Option<Arc<VideoFrame>> {
        let g = self.inner.lock();
        (0..=max_back).find_map(|d| g.map.get(&(key.0, key.1 - d))).map(|e| e.frame.clone())
    }

    /// Inserts a frame and evicts least-recently-used frames not in `wanted`.
    pub fn insert(&self, key: FrameKey, frame: Arc<VideoFrame>, wanted: &dyn Fn(&FrameKey) -> bool) {
        let mut g = self.inner.lock();
        g.tick += 1;
        let used = g.tick;
        g.bytes += frame.byte_size();
        if let Some(old) = g.map.insert(key, Entry { frame, used }) {
            g.bytes -= old.frame.byte_size();
        }
        if g.bytes > g.budget {
            evict(&mut g, wanted);
        }
    }

    /// For each list of keys, whether all are cached (`None` = nothing to show).
    pub fn ready_many(&self, groups: &[Vec<FrameKey>]) -> Vec<Option<bool>> {
        let g = self.inner.lock();
        groups.iter().map(|ks| (!ks.is_empty()).then(|| ks.iter().all(|k| g.map.contains_key(k)))).collect()
    }

    pub fn clear_media(&self, media: MediaId) {
        let mut g = self.inner.lock();
        g.map.retain(|k, _| k.0 != media);
        g.bytes = g.map.values().map(|e| e.frame.byte_size()).sum();
    }

    pub fn stats(&self) -> CacheStats {
        let g = self.inner.lock();
        CacheStats { bytes: g.bytes, budget: g.budget, frames: g.map.len(), hits: g.hits, misses: g.misses }
    }
}

fn evict(g: &mut Inner, wanted: &dyn Fn(&FrameKey) -> bool) {
    let target = g.budget * 9 / 10;
    let mut victims: Vec<(u64, FrameKey)> =
        g.map.iter().filter(|(k, _)| !wanted(k)).map(|(k, e)| (e.used, *k)).collect();
    victims.sort_unstable_by_key(|v| v.0);
    for (_, key) in victims {
        if g.bytes <= target {
            break;
        }
        if let Some(e) = g.map.remove(&key) {
            g.bytes -= e.frame.byte_size();
        }
    }
}
