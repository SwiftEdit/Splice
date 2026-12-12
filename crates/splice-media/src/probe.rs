use crate::ffmpeg::ffprobe;
use crate::{MediaError, Result};
use serde_json::Value;
use splice_core::{FrameRate, MediaId, MediaInfo, MediaKind};
use std::path::Path;

const IMAGE_FORMATS: &[&str] = &["image2", "png_pipe", "jpeg_pipe", "webp_pipe", "bmp_pipe", "tiff_pipe", "gif"];

/// Reads stream information of a file with `ffprobe`.
pub fn probe(path: &Path) -> Result<MediaInfo> {
    let out = ffprobe()?
        .args(["-print_format", "json", "-show_format", "-show_streams"])
        .arg(path)
        .output()?;
    if !out.status.success() {
        return Err(MediaError::Probe(String::from_utf8_lossy(&out.stderr).trim().to_string()));
    }
    let json: Value = serde_json::from_slice(&out.stdout).map_err(|e| MediaError::Probe(e.to_string()))?;
    parse(path, &json)
}

fn parse(path: &Path, json: &Value) -> Result<MediaInfo> {
    let streams = json["streams"].as_array().cloned().unwrap_or_default();
    let is_cover = |s: &Value| s["disposition"]["attached_pic"].as_i64() == Some(1);
    let video = streams.iter().find(|s| s["codec_type"] == "video" && !is_cover(s));
    let audio = streams.iter().find(|s| s["codec_type"] == "audio");
    if video.is_none() && audio.is_none() {
        return Err(MediaError::Probe("no audio or video stream".into()));
    }
    let format = json["format"]["format_name"].as_str().unwrap_or_default();
    let duration = json["format"]["duration"]
        .as_str()
        .and_then(|d| d.parse::<f64>().ok())
        .or_else(|| video.and_then(|v| v["duration"].as_str()?.parse().ok()))
        .unwrap_or(0.0);
    let is_image = video.is_some() && (IMAGE_FORMATS.iter().any(|f| format.starts_with(f)) || duration <= 0.0);
    let kind = match (video, is_image) {
        (Some(_), true) => MediaKind::Image,
        (Some(_), false) => MediaKind::Video,
        (None, _) => MediaKind::Audio,
    };
    let num = |v: Option<&Value>, k: &str| v.and_then(|s| s[k].as_u64()).unwrap_or(0) as u32;
    let text = |v: Option<&Value>, k: &str| v.and_then(|s| s[k].as_str()).unwrap_or_default().to_string();
    let fps = video.and_then(|v| parse_rate(v["avg_frame_rate"].as_str()).or_else(|| parse_rate(v["r_frame_rate"].as_str())));
    Ok(MediaInfo {
        id: MediaId::new(),
        path: path.to_path_buf(),
        name: path.file_name().map(|n| n.to_string_lossy().to_string()).unwrap_or_default(),
        kind,
        duration: if is_image { 0.0 } else { duration },
        width: num(video, "width"),
        height: num(video, "height"),
        fps,
        audio_channels: num(audio, "channels"),
        video_codec: text(video, "codec_name"),
        audio_codec: text(audio, "codec_name"),
        file_size: std::fs::metadata(path).map(|m| m.len()).unwrap_or(0),
        bin: "Master".into(),
    })
}

fn parse_rate(s: Option<&str>) -> Option<FrameRate> {
    let (n, d) = s?.split_once('/')?;
    let (n, d) = (n.parse::<u32>().ok()?, d.parse::<u32>().ok()?);
    (n > 0 && d > 0 && n / d < 1000).then(|| FrameRate::new(n, d))
}
