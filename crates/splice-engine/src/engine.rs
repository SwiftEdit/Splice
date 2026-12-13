use crate::cache::{CacheStats, FrameCache, FrameKey};
use crate::clock::Clock;
use crate::media_store::{media_frame_index, MediaEntry, MediaMap};
use crate::meters::{MeterSnapshot, Meters};
use crate::output::{AudioOutput, AudioStatus};
use crate::planner::{keys_at, plan, Plan, PlanInput};
use crate::prefetch::Worker;
use arc_swap::ArcSwap;
use parking_lot::{Condvar, Mutex};
use splice_core::{MediaId, MediaInfo, Timeline, SAMPLE_RATE};
use splice_media::{AudioBuffer, VideoFrame};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering::Relaxed};
use std::sync::Arc;
use std::time::Duration;

#[derive(Clone, Debug)]
pub struct EngineSettings {
    /// RAM for decoded frames.
    pub cache_bytes: usize,
    /// Seconds decoded ahead of the playhead.
    pub lookahead_secs: f64,
    pub decode_threads: usize,
    /// Maximum proxy (preview) resolution.
    pub proxy_max: (u32, u32),
}

impl Default for EngineSettings {
    fn default() -> Self {
        let threads = std::thread::available_parallelism().map(|n| n.get()).unwrap_or(4);
        Self { cache_bytes: 2 << 30, lookahead_secs: 4.0, decode_threads: threads.clamp(2, 6), proxy_max: (960, 540) }
    }
}

/// State shared by UI, decode workers and the audio thread.
pub struct Shared {
    pub timeline: ArcSwap<Timeline>,
    pub media: ArcSwap<MediaMap>,
    pub cache: FrameCache,
    pub clock: Clock,
    pub meters: Meters,
    pub settings: Mutex<EngineSettings>,
    source: Mutex<Option<(MediaId, i64)>>,
    wake: (Mutex<()>, Condvar),
    frames_decoded: AtomicU64,
    shutdown: AtomicBool,
}

impl Shared {
    pub fn is_shutdown(&self) -> bool {
        self.shutdown.load(Relaxed)
    }

    pub fn wait_for_work(&self, timeout: Duration) {
        let mut g = self.wake.0.lock();
        self.wake.1.wait_for(&mut g, timeout);
    }

    fn wake_workers(&self) {
        self.wake.1.notify_all();
    }

    pub fn notify_frame(&self) {
        self.frames_decoded.fetch_add(1, Relaxed);
    }

    pub fn playhead(&self, tl: &Timeline) -> i64 {
        tl.rate.sample_to_frame(self.clock.display_position() as i64)
    }

    pub fn plan(&self) -> Plan {
        let tl = self.timeline.load();
        let media = self.media.load();
        let lookahead = (self.settings.lock().lookahead_secs * tl.rate.as_f64()) as i64;
        plan(&PlanInput {
            timeline: &tl,
            media: &media,
            playhead: self.playhead(&tl),
            playing: self.clock.is_playing(),
            speed: self.clock.speed(),
            lookahead,
            source: *self.source.lock(),
        })
    }
}

/// Public facade used by the editor UI.
pub struct Engine {
    shared: Arc<Shared>,
    audio: AudioOutput,
    _workers: Vec<std::thread::JoinHandle<()>>,
}

impl Engine {
    pub fn new(timeline: Timeline, settings: EngineSettings) -> Self {
        let shared = Arc::new(Shared {
            timeline: ArcSwap::from_pointee(timeline),
            media: ArcSwap::from_pointee(MediaMap::new()),
            cache: FrameCache::new(settings.cache_bytes),
            clock: Clock::new(),
            meters: Meters::default(),
            settings: Mutex::new(settings.clone()),
            source: Mutex::new(None),
            wake: (Mutex::new(()), Condvar::new()),
            frames_decoded: AtomicU64::new(0),
            shutdown: AtomicBool::new(false),
        });
        let n = settings.decode_threads;
        let workers = (0..n).map(|i| Worker::spawn(i, n, shared.clone())).collect();
        let audio = AudioOutput::start(shared.clone());
        let engine = Self { shared, audio, _workers: workers };
        engine.update_end();
        engine
    }

    // ---- timeline & media -------------------------------------------------

    /// Publishes a new timeline snapshot. Playback continues seamlessly.
    pub fn set_timeline(&self, tl: Arc<Timeline>) {
        self.shared.timeline.store(tl);
        self.update_end();
        self.shared.wake_workers();
    }

    pub fn timeline(&self) -> Arc<Timeline> {
        self.shared.timeline.load_full()
    }

    fn update_end(&self) {
        let tl = self.shared.timeline.load();
        self.shared.clock.set_end(tl.rate.frame_to_sample(tl.duration()) as f64);
    }

    pub fn add_media(&self, info: MediaInfo, audio: Option<Arc<AudioBuffer>>) {
        let max = self.shared.settings.lock().proxy_max;
        let id = info.id;
        self.shared.media.rcu(|m| {
            let mut m = MediaMap::clone(m);
            m.insert(id, MediaEntry::new(info.clone(), audio.clone(), max));
            m
        });
        self.shared.wake_workers();
    }

    pub fn remove_media(&self, id: MediaId) {
        self.shared.media.rcu(|m| {
            let mut m = MediaMap::clone(m);
            m.remove(&id);
            m
        });
        self.shared.cache.clear_media(id);
    }

    // ---- transport ----------------------------------------------------------

    pub fn play(&self) {
        let tl = self.timeline();
        if self.playhead() >= tl.duration() - 1 && self.shared.clock.speed() > 0 {
            self.seek(0);
        }
        self.shared.clock.set_playing(true);
        self.shared.wake_workers();
    }

    pub fn pause(&self) {
        self.shared.clock.set_playing(false);
        self.shared.clock.set_speed(1);
        self.shared.wake_workers();
    }

    pub fn toggle(&self) {
        if self.is_playing() {
            self.pause()
        } else {
            self.shared.clock.set_speed(1);
            self.play()
        }
    }

    /// J/K/L shuttle. Positive = forward.
    pub fn shuttle(&self, speed: i32) {
        self.shared.clock.set_speed(speed);
        self.play();
    }

    pub fn is_playing(&self) -> bool {
        self.shared.clock.is_playing()
    }

    pub fn speed(&self) -> i32 {
        self.shared.clock.speed()
    }

    pub fn seek(&self, frame: i64) {
        let tl = self.shared.timeline.load();
        self.shared.clock.set_position(tl.rate.frame_to_sample(frame.max(0)) as f64);
        self.shared.wake_workers();
    }

    /// Drag the playhead: picture jumps, audio glides after it (tape scrub).
    /// Call every frame while the mouse button is down, then `end_scrub`.
    pub fn scrub(&self, frame: i64) {
        let tl = self.shared.timeline.load();
        self.shared.clock.set_scrub(Some(tl.rate.frame_to_sample(frame.max(0)) as f64));
        self.shared.wake_workers();
    }

    pub fn end_scrub(&self) {
        if self.is_scrubbing() {
            self.shared.clock.set_scrub(None);
            self.shared.wake_workers();
        }
    }

    pub fn is_scrubbing(&self) -> bool {
        self.shared.clock.scrub_target().is_some()
    }

    /// Hear the audio while dragging the playhead.
    pub fn set_scrub_audio(&self, on: bool) {
        self.shared.clock.set_scrub_audio(on);
    }

    pub fn playhead(&self) -> i64 {
        self.shared.playhead(&self.shared.timeline.load())
    }

    /// Exact playhead in (fractional) timeline frames, for smooth fades.
    pub fn playhead_f64(&self) -> f64 {
        let tl = self.shared.timeline.load();
        self.shared.clock.display_position() * tl.rate.as_f64() / SAMPLE_RATE as f64
    }

    // ---- video --------------------------------------------------------------

    /// Frame for display; never blocks. Falls back to the nearest earlier
    /// decoded frame so the picture holds instead of flashing.
    pub fn video_frame(&self, media: MediaId, frame: i64) -> Option<Arc<VideoFrame>> {
        let key = (media, frame);
        self.shared.cache.get(&key).or_else(|| self.shared.cache.nearest(&key, 90))
    }

    pub fn has_frame(&self, media: MediaId, frame: i64) -> bool {
        self.shared.cache.contains(&(media, frame))
    }

    /// Tells the engine which frame the source viewer shows (pre-decodes around it).
    pub fn set_source_interest(&self, interest: Option<(MediaId, i64)>) {
        let mut g = self.shared.source.lock();
        if *g != interest {
            *g = interest;
            drop(g);
            self.shared.wake_workers();
        }
    }

    pub fn media_frame_index(&self, info: &MediaInfo, source_tl_frame: i64) -> i64 {
        media_frame_index(info, source_tl_frame, self.shared.timeline.load().rate)
    }

    /// For each timeline frame: are all visible layers decoded? (`None` = no video there)
    pub fn ready_map(&self, frames: impl Iterator<Item = i64>) -> Vec<Option<bool>> {
        let tl = self.shared.timeline.load();
        let media = self.shared.media.load();
        let groups: Vec<Vec<FrameKey>> = frames.map(|f| keys_at(&tl, &media, f)).collect();
        self.shared.cache.ready_many(&groups)
    }

    // ---- status ---------------------------------------------------------------

    pub fn cache_stats(&self) -> CacheStats {
        self.shared.cache.stats()
    }

    pub fn frames_decoded(&self) -> u64 {
        self.shared.frames_decoded.load(Relaxed)
    }

    pub fn set_cache_budget(&self, bytes: usize) {
        self.shared.settings.lock().cache_bytes = bytes;
        self.shared.cache.set_budget(bytes);
    }

    /// Seconds decoded ahead of the playhead.
    pub fn set_lookahead(&self, secs: f64) {
        self.shared.settings.lock().lookahead_secs = secs.clamp(1.0, 20.0);
        self.shared.wake_workers();
    }

    pub fn settings(&self) -> EngineSettings {
        self.shared.settings.lock().clone()
    }

    pub fn take_meters(&self) -> MeterSnapshot {
        self.shared.meters.take()
    }

    pub fn audio_status(&self) -> &AudioStatus {
        &self.audio.status
    }
}

impl Drop for Engine {
    fn drop(&mut self) {
        self.shared.shutdown.store(true, Relaxed);
        self.shared.wake_workers();
    }
}
