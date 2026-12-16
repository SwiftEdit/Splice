//! Media I/O for Splice.
//!
//! Decoding is done by streaming raw frames out of an `ffmpeg` process. That
//! keeps the editor 100 % Rust with no C build dependencies, supports every
//! codec FFmpeg knows, and isolates crashes in broken files from the editor.

#[cfg(feature = "dynamic")]
use splice_deps as _;

pub mod audio;
pub mod cache;
pub mod ffmpeg;
pub mod frame;
pub mod probe;
pub mod thumbs;
pub mod video;
pub mod waveform;

pub use audio::{decode_audio, AudioBuffer};
pub use frame::VideoFrame;
pub use probe::probe;
pub use thumbs::{extract_filmstrip, Filmstrip};
pub use video::{proxy_size, VideoReader};
pub use waveform::Waveform;

/// Result type of this crate.
pub type Result<T> = std::result::Result<T, MediaError>;

#[derive(Debug)]
pub enum MediaError {
    FfmpegMissing,
    Io(std::io::Error),
    Probe(String),
}

impl std::fmt::Display for MediaError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::FfmpegMissing => write!(f, "FFmpeg was not found (bundle it next to Splice or install it)"),
            Self::Io(e) => write!(f, "I/O error: {e}"),
            Self::Probe(e) => write!(f, "could not read media: {e}"),
        }
    }
}

impl std::error::Error for MediaError {}

impl From<std::io::Error> for MediaError {
    fn from(e: std::io::Error) -> Self {
        Self::Io(e)
    }
}
