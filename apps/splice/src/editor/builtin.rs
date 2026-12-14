//! The built-in library (as in FADE): solid colours, test patterns,
//! reference tone, countdown leader, transparent and gradients. FFmpeg
//! renders each once per frame size into a cache folder; opening the
//! "Built-in" bin imports them into the project like any other file.

use super::Editor;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::thread::JoinHandle;

/// The media pool bin the built-ins go into (not one of the project's own
/// bins; Master leaves it out).
pub const BIN: &str = "Built-in";

const FONT: &[u8] = include_bytes!("../../../../assets/fonts/InstrumentSans-SemiBold.ttf");

/// What gets generated: file name, FFmpeg source, filters, output options.
struct Entry {
    file: &'static str,
    source: fn(&str) -> String,
    filters: Option<&'static str>,
    /// Output options (still image when empty).
    output: &'static [&'static str],
}

const STILL: &[&str] = &["-frames:v", "1"];

const ENTRIES: &[Entry] = &[
    Entry { file: "Black.png", source: |s| format!("color=c=black:s={s}"), filters: None, output: STILL },
    Entry { file: "White.png", source: |s| format!("color=c=white:s={s}"), filters: None, output: STILL },
    Entry { file: "Chroma Green.png", source: |s| format!("color=c=0x00B140:s={s}"), filters: None, output: STILL },
    Entry { file: "Chroma Blue.png", source: |s| format!("color=c=0x0047BB:s={s}"), filters: None, output: STILL },
    Entry { file: "SMPTE Bars.png", source: |s| format!("smptehdbars=s={s}"), filters: None, output: STILL },
    Entry { file: "EBU Bars.png", source: |s| format!("pal75bars=s={s}"), filters: None, output: STILL },
    Entry { file: "Gray Ramp.png", source: |s| format!("color=c=black:s={s},format=rgb24"), filters: Some("geq=r='255*X/W':g='255*X/W':b='255*X/W'"), output: STILL },
    Entry { file: "Transparent.png", source: |s| format!("color=c=black@0.0:s={s},format=rgba"), filters: None, output: STILL },
    Entry {
        file: "Gradient Dark.png",
        source: |s| format!("gradients=s={s}:c0=0x141414:c1=0x464646:x0=0:y0=0:x1=0:y1=10000:speed=0"),
        filters: None,
        output: STILL,
    },
    Entry {
        file: "Gradient Warm.png",
        source: |s| format!("gradients=s={s}:c0=0xFFE11A:c1=0xF2555A:x0=0:y0=0:x1=10000:y1=10000:speed=0"),
        filters: None,
        output: STILL,
    },
    // 1 kHz at -20 dBFS, stereo, 10 s.
    Entry {
        file: "Tone 1 kHz.wav",
        source: |_| "aevalsrc=0.1*sin(2*PI*1000*t)|0.1*sin(2*PI*1000*t):s=48000:d=10".into(),
        filters: None,
        output: &["-c:a", "pcm_s16le"],
    },
    // 5-second leader: the seconds count down in the middle.
    Entry {
        file: "Countdown.mp4",
        source: |s| format!("color=c=0x1a1a1c:s={s}:r=25:d=5"),
        filters: Some(
            "drawtext=fontfile=InstrumentSans-SemiBold.ttf:text='%{eif\\:ceil(5-t)\\:d}':fontcolor=white:fontsize=h/3:x=(w-text_w)/2:y=(h-text_h)/2,\
             drawbox=x=iw/2-1:y=0:w=2:h=ih:color=white@0.25:t=fill,drawbox=x=0:y=ih/2-1:w=iw:h=2:color=white@0.25:t=fill",
        ),
        output: &["-c:v", "mpeg4", "-q:v", "2", "-pix_fmt", "yuv420p"],
    },
];

/// Number of built-in items.
pub fn count() -> usize {
    ENTRIES.len()
}

/// Cache folder for one frame size.
fn cache_dir(width: u32, height: u32) -> PathBuf {
    crate::settings::config_dir().join("Built-in").join(format!("{width}x{height}"))
}

/// Renders every entry that is not in `dir` yet; returns all files.
fn render_all(dir: &Path, width: u32, height: u32) -> Vec<PathBuf> {
    let Some(ffmpeg) = splice_media::ffmpeg::ffmpeg_path() else { return Vec::new() };
    if std::fs::create_dir_all(dir).is_err() {
        return Vec::new();
    }
    let font = dir.join("InstrumentSans-SemiBold.ttf");
    if !font.exists() {
        let _ = std::fs::write(&font, FONT);
    }
    let size = format!("{width}x{height}");
    let mut out = Vec::new();
    for e in ENTRIES {
        let path = dir.join(e.file);
        if !path.exists() {
            let tmp = dir.join(format!("partial-{}", e.file));
            let mut cmd = Command::new(&ffmpeg);
            // Run in the folder so the font path needs no escaping.
            cmd.current_dir(dir).args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", &(e.source)(&size)]);
            if let Some(f) = e.filters {
                cmd.args(["-vf", f]);
            }
            cmd.args(e.output).arg(&tmp);
            let ok = cmd.status().is_ok_and(|s| s.success()) && std::fs::rename(&tmp, &path).is_ok();
            if !ok {
                log::warn!("could not render the built-in {}", e.file);
                let _ = std::fs::remove_file(&tmp);
                continue;
            }
        }
        out.push(path);
    }
    out
}

/// Rendering running in the background.
pub struct BuiltinJob(JoinHandle<Vec<PathBuf>>);

impl Editor {
    /// Opens the Built-in bin; the first time, renders the built-ins at the
    /// timeline's frame size (in the background) and imports them.
    pub fn open_builtin_bin(&mut self) {
        self.pool.smart = None;
        self.pool.bin = BIN.into();
        if self.builtin_job.is_some() || self.project.media.iter().any(|m| m.bin == BIN) {
            return;
        }
        let (w, h) = (self.project.timeline.width, self.project.timeline.height);
        self.builtin_job = Some(BuiltinJob(std::thread::spawn(move || render_all(&cache_dir(w, h), w, h))));
    }

    /// Imports the built-ins once they are rendered (from `tick`).
    pub(super) fn poll_builtins(&mut self) {
        if !self.builtin_job.as_ref().is_some_and(|j| j.0.is_finished()) {
            return;
        }
        let files = self.builtin_job.take().and_then(|j| j.0.join().ok()).unwrap_or_default();
        if files.is_empty() {
            self.toast("Could not create the built-in media (is FFmpeg installed?)");
        }
        for f in files {
            self.assets.import_file(f, BIN);
        }
    }

    /// The built-ins are still being rendered.
    pub fn builtins_pending(&self) -> bool {
        self.builtin_job.is_some()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// Every built-in renders (skipped without FFmpeg).
    #[test]
    fn all_render() {
        if splice_media::ffmpeg::ffmpeg_path().is_none() {
            return;
        }
        let dir = std::env::temp_dir().join(format!("splice-builtin-{}", std::process::id()));
        let files = render_all(&dir, 320, 180);
        let _ = std::fs::remove_dir_all(&dir);
        assert_eq!(files.len(), ENTRIES.len(), "{files:?}");
    }
}
