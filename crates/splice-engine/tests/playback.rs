//! End-to-end: decode real media, play, and edit while playing.
//! Skipped when FFmpeg is not installed.

use splice_core::*;
use splice_engine::{Engine, EngineSettings};
use std::path::PathBuf;
use std::sync::Arc;
use std::time::{Duration, Instant};

fn make_clip(dir: &std::path::Path, name: &str, src: &str) -> Option<PathBuf> {
    let path = dir.join(name);
    let ok = std::process::Command::new("ffmpeg")
        .args(["-hide_banner", "-loglevel", "error", "-y", "-f", "lavfi", "-i", src])
        .args(["-f", "lavfi", "-i", "sine=frequency=440:sample_rate=48000", "-t", "6"])
        .args(["-c:v", "libx264", "-preset", "ultrafast", "-pix_fmt", "yuv420p", "-c:a", "aac", "-ac", "2"])
        .arg(&path)
        .status()
        .ok()?
        .success();
    ok.then_some(path)
}

fn wait_until(timeout: Duration, mut f: impl FnMut() -> bool) -> bool {
    let start = Instant::now();
    while start.elapsed() < timeout {
        if f() {
            return true;
        }
        std::thread::sleep(Duration::from_millis(20));
    }
    false
}

#[test]
fn edits_during_playback_keep_cache_and_clock() {
    let dir = std::env::temp_dir().join("splice-engine-test");
    std::fs::create_dir_all(&dir).unwrap();
    let Some(a) = make_clip(&dir, "a.mp4", "testsrc2=s=640x360:r=25") else {
        eprintln!("ffmpeg not available – skipping");
        return;
    };
    let b = make_clip(&dir, "b.mp4", "smptehdbars=s=640x360:r=25").unwrap();

    let mut tl = Timeline::new("t", FrameRate::FPS_25, 1920, 1080, ChannelLayout::Surround51);
    let v1 = tl.tracks_of(TrackKind::Video).next().unwrap().id;
    let a1 = tl.tracks_of(TrackKind::Audio).next().unwrap().id;
    let ma = splice_media::probe(&a).unwrap();
    let mb = splice_media::probe(&b).unwrap();
    assert_eq!(ma.audio_channels, 2);
    let clip_a = tl.place_clip(Clip::new(ma.id, v1, "a", 0, 150));
    tl.place_clip(Clip::new(mb.id, v1, "b", 150, 150));
    tl.place_clip(Clip::new(ma.id, a1, "a-audio", 0, 150));

    let settings = EngineSettings { cache_bytes: 512 << 20, ..Default::default() };
    let engine = Engine::new(tl.clone(), settings);
    let audio = splice_media::decode_audio(&ma.path, 2).unwrap();
    assert!(audio.frames() > 48_000 * 5);
    engine.add_media(ma.clone(), Some(Arc::new(audio)));
    engine.add_media(mb.clone(), None);
    engine.set_timeline(Arc::new(tl.clone()));

    // Paused: frames around the playhead get decoded.
    assert!(wait_until(Duration::from_secs(10), || engine.ready_map(0..10).iter().all(|r| *r == Some(true))));

    engine.play();
    assert!(wait_until(Duration::from_secs(5), || engine.playhead() > 10), "clock runs");
    let ahead = |e: &Engine| {
        let p = e.playhead();
        let m = e.ready_map(p + 2..p + 40);
        m.iter().filter(|r| **r == Some(true)).count() as f32 / m.len() as f32
    };
    assert!(wait_until(Duration::from_secs(5), || ahead(&engine) > 0.9), "look-ahead filled");

    // Edit while playing: blade + move. Cache must survive, playback must go on.
    let before = engine.cache_stats().frames;
    let p0 = engine.playhead();
    let mut edited = tl.clone();
    edited.split_at(p0 + 50, &[clip_a]);
    edited.move_clips(&[clip_a], 0, &[]);
    engine.set_timeline(Arc::new(edited));
    let after = engine.cache_stats().frames;
    assert!(after >= before, "cache not flushed by edit ({before} -> {after})");
    assert!(engine.is_playing());
    assert!(wait_until(Duration::from_secs(2), || engine.playhead() > p0 + 10), "still advancing after edit");
    assert!(engine.video_frame(ma.id, engine.playhead()).is_some());
    assert!(!engine.take_meters().master.is_empty(), "mixer produced 5.1 meters");
}
