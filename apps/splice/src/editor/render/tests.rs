//! Renders a short timeline with FFmpeg (skipped without FFmpeg).

use super::super::export_settings::ExportSettings;
use splice_core::{ChannelLayout, Clip, FrameRate, Project, Timeline, TrackKind};
use std::path::{Path, PathBuf};

fn ffprobe(file: &Path, what: &str) -> String {
    let out = std::process::Command::new("ffprobe").args(["-v", "error", "-show_entries", what, "-of", "default=nw=1:nk=1"]).arg(file).output().unwrap();
    String::from_utf8_lossy(&out.stdout).trim().to_string()
}

/// A project with 2 s of sound (and a video track with the same clip, as a
/// picture, when `video`).
fn project(dir: &Path) -> Option<Project> {
    let ffmpeg = splice_media::ffmpeg::ffmpeg_path()?;
    let src = dir.join("tone.mp4");
    let ok = std::process::Command::new(ffmpeg)
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", "testsrc2=s=320x180:r=25:d=2", "-f", "lavfi", "-i", "sine=f=440:d=2", "-ac", "2", "-shortest", "-c:v", "mpeg4", "-c:a", "pcm_s16le"])
        .arg(src.with_extension("mov"))
        .status()
        .ok()?
        .success();
    if !ok {
        return None;
    }
    let info = splice_media::probe(&src.with_extension("mov")).ok()?;
    let mut tl = Timeline::new("T", FrameRate::FPS_25, 320, 180, ChannelLayout::Stereo);
    let (v1, a1) = (tl.tracks_of(TrackKind::Video).next()?.id, tl.tracks_of(TrackKind::Audio).next()?.id);
    tl.place_clip(Clip::new(info.id, v1, "v", 0, 50));
    tl.place_clip(Clip::new(info.id, a1, "a", 0, 50));
    let mut p = Project::new("P", tl);
    p.media.push(info);
    Some(p)
}

fn render(p: &Project, s: &ExportSettings) -> PathBuf {
    let job = super::start(p, s).unwrap();
    while !job.finished() {
        std::thread::sleep(std::time::Duration::from_millis(50));
    }
    let (progress, status) = job.progress();
    assert_eq!(progress, 1.0, "{status}");
    s.output_path()
}

#[test]
fn sound_only_and_bitrates() {
    let dir = std::env::temp_dir().join(format!("splice-render-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&dir);
    std::fs::create_dir_all(&dir).unwrap();
    let Some(p) = project(&dir) else { return };
    let mut s = ExportSettings::for_project(&p);
    s.folder = dir.clone();
    for (preset, codec) in [(4, "pcm_s24le"), (5, "mp3"), (6, "aac"), (7, "flac")] {
        s.apply_preset(preset);
        s.file_name = format!("sound-{preset}");
        let out = render(&p, &s);
        assert_eq!(ffprobe(&out, "stream=codec_name"), codec, "{}", out.display());
        let secs: f64 = ffprobe(&out, "format=duration").parse().unwrap();
        assert!((secs - 2.0).abs() < 0.1, "{secs}");
    }
    // FLAC at 96 kHz; MP3 can't, so it uses 48 kHz.
    s.apply_preset(7);
    s.sample_rate = 96_000;
    s.file_name = "flac-96k".into();
    assert_eq!(ffprobe(&render(&p, &s), "stream=sample_rate"), "96000");
    s.apply_preset(5);
    s.file_name = "mp3-hz".into();
    assert_eq!(ffprobe(&render(&p, &s), "stream=sample_rate"), "48000");
    s.sample_rate = 44_100;
    s.file_name = "mp3-44k".into();
    assert_eq!(ffprobe(&render(&p, &s), "stream=sample_rate"), "44100");
    // MP3 at 128 kbit/s.
    s.apply_preset(5);
    s.audio_kbps = 128;
    s.file_name = "mp3-128".into();
    let out = render(&p, &s);
    let rate: f64 = ffprobe(&out, "format=bit_rate").parse().unwrap();
    assert!((rate / 1000.0 - 128.0).abs() < 10.0, "{rate}");
    // Video at a set bitrate, resized.
    s.apply_preset(0);
    s.set_resolution((160, 90));
    s.video_kbps = 1_000;
    s.file_name = "video".into();
    let out = render(&p, &s);
    assert_eq!(ffprobe(&out, "stream=width").lines().next(), Some("160"));
    let _ = std::fs::remove_dir_all(&dir);
}
