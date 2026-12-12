use crate::ffmpeg::ffmpeg;
use crate::Result;
use splice_core::SAMPLE_RATE;
use std::io::Read;
use std::path::Path;

/// Fully decoded PCM of one media file at the engine sample rate.
/// Keeping audio in RAM means the audio thread never waits for disk I/O.
#[derive(Debug, Default)]
pub struct AudioBuffer {
    pub channels: usize,
    /// Interleaved samples.
    pub samples: Vec<f32>,
}

impl AudioBuffer {
    pub fn frames(&self) -> usize {
        self.samples.len() / self.channels.max(1)
    }

    #[inline]
    pub fn sample(&self, frame: usize, ch: usize) -> f32 {
        self.samples.get(frame * self.channels + ch).copied().unwrap_or(0.0)
    }
}

/// Decodes the first audio stream of `path` to f32 at 48 kHz.
pub fn decode_audio(path: &Path, channels: usize) -> Result<AudioBuffer> {
    let channels = channels.max(1);
    let mut child = ffmpeg()?
        .arg("-i")
        .arg(path)
        .args(["-vn", "-sn", "-dn", "-ac", &channels.to_string()])
        .args(["-ar", &SAMPLE_RATE.to_string(), "-f", "f32le", "-"])
        .spawn()?;
    let mut bytes = Vec::new();
    child.stdout.take().expect("piped").read_to_end(&mut bytes)?;
    let _ = child.wait();
    let samples = bytes.chunks_exact(4).map(|b| f32::from_le_bytes([b[0], b[1], b[2], b[3]])).collect();
    Ok(AudioBuffer { channels, samples })
}
