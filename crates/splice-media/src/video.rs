use crate::ffmpeg::ffmpeg;
use crate::{Result, VideoFrame};
use std::io::Read;
use std::path::Path;
use std::process::{Child, ChildStdout};
use std::sync::Arc;

/// Largest preview (proxy) resolution decoded for playback.
pub const PROXY_MAX: (u32, u32) = (1280, 720);

/// Fits `w×h` into `max` keeping the aspect ratio; dimensions are even.
pub fn proxy_size(w: u32, h: u32, max: (u32, u32)) -> (u32, u32) {
    if w == 0 || h == 0 {
        return (2, 2);
    }
    let s = (max.0 as f32 / w as f32).min(max.1 as f32 / h as f32).min(1.0);
    let even = |v: f32| ((v.round() as u32) / 2 * 2).max(2);
    (even(w as f32 * s), even(h as f32 * s))
}

/// Sequential decoder: streams RGBA frames from `start` onwards.
/// Reading forward is cheap; seeking means opening a new reader.
pub struct VideoReader {
    child: Child,
    stdout: ChildStdout,
    pub width: u32,
    pub height: u32,
    /// Media frame index of the next frame `next()` returns.
    pub position: i64,
    still: bool,
    finished: bool,
}

impl VideoReader {
    /// Opens `path` at media frame `start` (counted at `fps`).
    pub fn open(path: &Path, start: i64, fps: f64, size: (u32, u32), still: bool) -> Result<Self> {
        let mut cmd = ffmpeg()?;
        if !still && start > 0 {
            cmd.args(["-ss", &format!("{:.6}", start as f64 / fps)]);
        }
        cmd.arg("-i").arg(path).args(["-an", "-sn", "-dn"]);
        let scale = format!("scale={}:{}:flags=bilinear", size.0, size.1);
        let vf = if still { scale } else { format!("fps={fps:.6},{scale}") };
        cmd.args(["-vf", &vf, "-pix_fmt", "rgba", "-f", "rawvideo"]);
        if still {
            cmd.args(["-frames:v", "1"]);
        }
        let mut child = cmd.arg("-").spawn()?;
        let stdout = child.stdout.take().expect("piped stdout");
        Ok(Self { child, stdout, width: size.0, height: size.1, position: start, still, finished: false })
    }

    /// Decodes the next frame; `None` at the end of the stream.
    pub fn next(&mut self) -> Option<VideoFrame> {
        if self.finished {
            return None;
        }
        let mut buf = vec![0u8; (self.width * self.height * 4) as usize];
        if self.stdout.read_exact(&mut buf).is_err() {
            self.finished = true;
            return None;
        }
        self.position += 1;
        if self.still {
            self.finished = true;
        }
        Some(VideoFrame { width: self.width, height: self.height, rgba: Arc::new(buf) })
    }

    /// Skips frames until `target` (only forward and only a few frames;
    /// callers should re-open for larger jumps).
    pub fn skip_to(&mut self, target: i64) -> bool {
        while self.position < target {
            if self.next().is_none() {
                return false;
            }
        }
        self.position == target
    }

    pub fn is_finished(&self) -> bool {
        self.finished
    }
}

impl Drop for VideoReader {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
