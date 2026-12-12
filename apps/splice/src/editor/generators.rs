//! Generated media (titles, solids, bars) rendered to PNG by FFmpeg and
//! imported like any other file.

use std::path::PathBuf;
use std::process::Command;

const FONT: &[u8] = include_bytes!("../../../../assets/fonts/InstrumentSans-SemiBold.ttf");

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Generator {
    Title,
    LowerThird,
    SolidColor,
    Bars,
}

impl Generator {
    pub fn name(self) -> &'static str {
        match self {
            Self::Title => "Title",
            Self::LowerThird => "Lower Third",
            Self::SolidColor => "Solid Color",
            Self::Bars => "SMPTE Color Bars",
        }
    }
}

fn out_dir() -> PathBuf {
    let d = crate::settings::documents_dir().join("Generated");
    let _ = std::fs::create_dir_all(&d);
    d
}

/// drawtext is picky about special characters; keep titles safe.
fn escape(text: &str) -> String {
    text.replace('\\', "/").replace('\'', "\u{2019}").replace(':', " \u{2013}").replace('%', " pct")
}

/// Renders a generator to a PNG with alpha and returns its path.
pub fn render(kind: Generator, text: &str, width: u32, height: u32) -> Option<PathBuf> {
    let ffmpeg = splice_media::ffmpeg::ffmpeg_path()?;
    let dir = out_dir();
    let font = dir.join("InstrumentSans-SemiBold.ttf");
    if !font.exists() {
        std::fs::write(&font, FONT).ok()?;
    }
    let stamp = std::time::SystemTime::now().duration_since(std::time::UNIX_EPOCH).ok()?.as_millis();
    let out = dir.join(format!("Splice_{}_{stamp}.png", kind.name().replace(' ', "_")));
    let size = format!("{width}x{height}");
    // Run inside the font folder so the font path needs no escaping (Windows drive letters).
    let fontfile = "InstrumentSans-SemiBold.ttf";
    let t = escape(text);
    let (src, vf) = match kind {
        Generator::Title => (
            format!("color=c=black@0.0:s={size},format=rgba"),
            format!("drawtext=fontfile='{fontfile}':text='{t}':fontcolor=white:fontsize=h/9:x=(w-text_w)/2:y=(h-text_h)/2:shadowcolor=black@0.55:shadowx=3:shadowy=3"),
        ),
        Generator::LowerThird => (
            format!("color=c=black@0.0:s={size},format=rgba"),
            format!(
                "drawbox=x=iw*0.06:y=ih*0.74:w=iw*0.006:h=ih*0.11:color=0xff6a2b@1:t=fill,drawbox=x=iw*0.066:y=ih*0.74:w=iw*0.36:h=ih*0.11:color=0x111114@0.72:t=fill,\
                 drawtext=fontfile='{fontfile}':text='{t}':fontcolor=white:fontsize=h/22:x=w*0.085:y=h*0.765"
            ),
        ),
        Generator::SolidColor => (format!("color=c=0x1f3a5f:s={size}"), "format=rgba".into()),
        Generator::Bars => (format!("smptehdbars=s={size}"), "format=rgba".into()),
    };
    let status = Command::new(ffmpeg)
        .current_dir(&dir)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", &src, "-vf", &vf, "-frames:v", "1", "-pix_fmt", "rgba"])
        .arg(&out)
        .status()
        .ok()?;
    status.success().then_some(out)
}
