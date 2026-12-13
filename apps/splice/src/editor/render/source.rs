//! Reads the frames of one clip from FFmpeg (raw RGBA through a pipe) in
//! the order the render needs them. Each clip gets its own decoder process,
//! so several clips decode in parallel.

use splice_core::{MediaInfo, MediaKind};
use std::io::Read;
use std::process::{Child, Stdio};
use std::sync::mpsc::{sync_channel, Receiver};
use std::sync::Arc;

pub struct ClipSource {
    pub w: usize,
    pub h: usize,
    /// Source position (timeline frames) of the first decoded frame.
    first: i64,
    rx: Receiver<Vec<u8>>,
    current: Option<Arc<Vec<u8>>>,
    index: i64,
    child: Child,
}

impl ClipSource {
    /// Decodes `count` frames starting at source position `from` (timeline
    /// frames, may be negative: the first frame is then held), scaled to `size`.
    pub fn open(info: &MediaInfo, from: i64, count: i64, fps: f64, size: (usize, usize)) -> Result<Self, String> {
        let first = from.max(0);
        let still = info.kind == MediaKind::Image;
        let mut cmd = splice_media::ffmpeg::ffmpeg().map_err(|e| e.to_string())?;
        cmd.args(["-hide_banner", "-loglevel", "error", "-nostdin"]);
        if !still && first > 0 {
            cmd.args(["-ss", &format!("{:.6}", first as f64 / fps)]);
        }
        cmd.arg("-i").arg(&info.path);
        let frames = if still { 1 } else { count.max(1) };
        let vf = format!("fps={fps},scale={}:{}:flags=bicubic,format=rgba", size.0, size.1);
        cmd.args(["-an", "-frames:v", &frames.to_string(), "-vf", &vf, "-f", "rawvideo", "-pix_fmt", "rgba", "-"]);
        let mut child = cmd.stdout(Stdio::piped()).stderr(Stdio::null()).spawn().map_err(|e| e.to_string())?;
        let mut out = child.stdout.take().ok_or("no decoder output")?;
        let (tx, rx) = sync_channel(4);
        let bytes = size.0 * size.1 * 4;
        std::thread::Builder::new()
            .name("splice-render-decode".into())
            .spawn(move || loop {
                let mut buf = vec![0u8; bytes];
                if out.read_exact(&mut buf).is_err() || tx.send(buf).is_err() {
                    break;
                }
            })
            .map_err(|e| e.to_string())?;
        Ok(Self { w: size.0, h: size.1, first: if still { i64::MIN / 2 } else { first }, rx, current: None, index: -1, child })
    }

    /// Frame at source position `pos`; holds the first/last frame outside
    /// the decoded range. `None` only if the file gave no frame at all.
    pub fn frame(&mut self, pos: i64) -> Option<Arc<Vec<u8>>> {
        let want = (pos - self.first).max(0);
        while self.index < want {
            match self.rx.recv() {
                Ok(buf) => {
                    self.current = Some(Arc::new(buf));
                    self.index += 1;
                }
                Err(_) => break,
            }
            if self.first < 0 {
                break; // still image: one frame for the whole clip
            }
        }
        self.current.clone()
    }
}

impl Drop for ClipSource {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}
