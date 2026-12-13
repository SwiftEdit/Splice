//! Picks a video encoder the installed FFmpeg actually has. The LGPL FFmpeg
//! shipped for Windows has no x264/x265, so H.264/H.265 fall back to the
//! system encoders (Media Foundation on Windows, VideoToolbox on macOS).

use splice_media::ffmpeg::encoders;
use std::collections::HashMap;
use std::sync::OnceLock;

/// Encoder per preset codec, found by a short test encode (see `warm_up`).
static TESTED: OnceLock<HashMap<&'static str, String>> = OnceLock::new();

/// Test-encodes a few frames with each candidate in the background, so the
/// render uses an encoder that really works on this computer (hardware
/// encoders are listed even without the hardware; HEVC via Media Foundation
/// needs an extra Windows extension).
pub fn warm_up() {
    if TESTED.get().is_some() {
        return;
    }
    std::thread::spawn(|| {
        let mut map = HashMap::new();
        for codec in ["libx264", "libx265"] {
            let have = encoders();
            if let Some(e) = candidates(codec).iter().find(|c| have.contains(**c) && works(c)) {
                map.insert(codec, e.to_string());
            }
        }
        let _ = TESTED.set(map);
    });
}

fn works(encoder: &str) -> bool {
    let Ok(mut cmd) = splice_media::ffmpeg::ffmpeg() else { return false };
    let pix = if encoder.ends_with("_mf") { "nv12" } else { "yuv420p" };
    cmd.args(["-hide_banner", "-loglevel", "error", "-f", "lavfi", "-i", "color=c=black:s=320x180:r=25:d=0.2", "-c:v", encoder, "-pix_fmt", pix, "-f", "null", "-"]);
    cmd.status().is_ok_and(|s| s.success())
}

/// Encoders to try for a preset codec, best first.
fn candidates(codec: &str) -> &'static [&'static str] {
    match codec {
        "libx264" => &["libx264", "h264_videotoolbox", "h264_mf", "libopenh264", "h264_nvenc", "h264_qsv", "h264_amf"],
        "libx265" => &["libx265", "hevc_videotoolbox", "hevc_mf", "hevc_nvenc", "hevc_qsv", "hevc_amf"],
        _ => &[],
    }
}

/// The encoder used for `codec` (the codec itself if FFmpeg can't be asked).
pub fn effective(codec: &str) -> String {
    if let Some(e) = TESTED.get().and_then(|m| m.get(codec)) {
        return e.clone();
    }
    let have = encoders();
    if have.is_empty() || have.contains(codec) {
        return codec.to_string();
    }
    candidates(codec).iter().find(|c| have.contains(**c)).map(|c| c.to_string()).unwrap_or_else(|| codec.to_string())
}

/// Quality arguments: CRF for x264/x265, a bitrate for the other encoders
/// (derived from the CRF and the picture size).
pub fn quality_args(encoder: &str, crf: u32, width: u32, height: u32, fps: f64) -> Vec<String> {
    if encoder.starts_with("libx26") {
        return ["-crf", &crf.to_string(), "-preset", "medium", "-pix_fmt", "yuv420p"].map(String::from).to_vec();
    }
    // 0.25 bits per pixel at CRF 18, halving every 6 CRF steps.
    let bpp = 0.25 * 2f64.powf((18.0 - crf as f64) / 6.0);
    let kbps = (width as f64 * height as f64 * fps * bpp / 1000.0).clamp(2_000.0, 150_000.0) as u64;
    let pix = if encoder.ends_with("_mf") { "nv12" } else { "yuv420p" };
    vec![
        "-b:v".into(),
        format!("{kbps}k"),
        "-maxrate".into(),
        format!("{}k", kbps * 3 / 2),
        "-bufsize".into(),
        format!("{}k", kbps * 2),
        "-pix_fmt".into(),
        pix.into(),
    ]
}
