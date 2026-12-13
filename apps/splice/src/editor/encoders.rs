//! Picks a video encoder the installed FFmpeg actually has. The LGPL FFmpeg
//! shipped for Windows has no x264/x265, so H.264/H.265 fall back to the
//! system encoders (Media Foundation on Windows, VideoToolbox on macOS).

use splice_media::ffmpeg::encoders;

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
