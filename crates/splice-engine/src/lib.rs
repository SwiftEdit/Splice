//! Splice playback engine.
//!
//! Design goal: playback must never stutter while you edit.
//!
//! * **Immutable timeline snapshots.** The UI publishes a new `Arc<Timeline>`
//!   after every edit (`ArcSwap`). Audio and decode threads pick it up on their
//!   next block; nothing is locked, nothing is stopped.
//! * **Source-keyed frame cache.** Decoded frames are cached by
//!   `(media, source frame)`, not by timeline position. Cutting, trimming or
//!   moving a clip therefore never invalidates the cache: the frames are still
//!   valid, only *which* ones are needed changes.
//! * **Look-ahead prefetch.** Worker threads keep the next seconds after the
//!   playhead decoded, with persistent sequential decoders per media file.
//! * **Audio is the master clock** and is fully decoded into RAM, so the audio
//!   callback never waits on disk or decoders. Scrubbing glides the read
//!   position after the mouse and every seek is crossfaded, so moving the
//!   playhead never stutters or clicks. Video never blocks: if a frame is
//!   late the viewer keeps the nearest decoded frame instead of freezing.

#[cfg(feature = "dynamic")]
use splice_deps as _;

mod cache;
mod clock;
mod engine;
mod media_store;
mod meters;
mod mixer;
mod motion;
mod output;
mod planner;
mod prefetch;

pub use cache::CacheStats;
pub use engine::{Engine, EngineSettings};
pub use media_store::media_frame_index;
pub use meters::MeterSnapshot;
pub use output::AudioStatus;
