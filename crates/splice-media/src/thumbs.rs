use crate::ffmpeg::ffmpeg;
use crate::{Result, VideoFrame};
use std::io::Read;
use std::path::Path;
use std::sync::Arc;

/// Small thumbnails spread over a clip, drawn as a filmstrip on the timeline.
#[derive(Debug, Default, Clone)]
pub struct Filmstrip {
    /// Seconds between two thumbnails.
    pub interval: f64,
    pub frames: Vec<VideoFrame>,
}

impl Filmstrip {
    /// Thumbnail closest to a source time.
    pub fn at(&self, secs: f64) -> Option<&VideoFrame> {
        if self.frames.is_empty() {
            return None;
        }
        let i = if self.interval > 0.0 { (secs / self.interval).floor().max(0.0) as usize } else { 0 };
        self.frames.get(i.min(self.frames.len() - 1))
    }
}

/// Extracts up to `count` thumbnails of `size` in one FFmpeg pass.
pub fn extract_filmstrip(path: &Path, duration: f64, still: bool, count: usize, size: (u32, u32)) -> Result<Filmstrip> {
    let interval = if still { 0.0 } else { (duration / count as f64).max(0.5) };
    let scale = format!("scale={}:{}:flags=bilinear", size.0, size.1);
    let vf = if still { scale } else { format!("fps=1/{interval:.4},{scale}") };
    let mut child = ffmpeg()?
        .arg("-i")
        .arg(path)
        .args(["-an", "-sn", "-vf", &vf, "-frames:v", &count.max(1).to_string()])
        .args(["-pix_fmt", "rgba", "-f", "rawvideo", "-"])
        .spawn()?;
    let mut bytes = Vec::new();
    child.stdout.take().expect("piped").read_to_end(&mut bytes)?;
    let _ = child.wait();
    let frame_len = (size.0 * size.1 * 4) as usize;
    let frames = bytes
        .chunks_exact(frame_len)
        .map(|c| VideoFrame { width: size.0, height: size.1, rgba: Arc::new(c.to_vec()) })
        .collect();
    Ok(Filmstrip { interval, frames })
}
