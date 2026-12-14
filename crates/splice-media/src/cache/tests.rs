use super::*;
use crate::VideoFrame;
use std::sync::Arc;

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("splice-cache-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

#[test]
fn entries_round_trip_and_go_stale() {
    let dir = scratch("rt");
    let source = dir.join("clip.mp4");
    std::fs::write(&source, b"video").unwrap();
    let cache = Cache::new(dir.join("Cache"));
    let tile = |v: u8| VideoFrame { width: 4, height: 2, rgba: Arc::new(vec![v; 32]) };
    let s = Filmstrip { interval: 1.5, frames: vec![tile(1), tile(2), tile(3)] };
    let w = Waveform { bucket: 240, channels: vec![vec![0.0, 0.5, 1.0], vec![0.25, 0.0, 0.01]] };
    assert!(cache.filmstrip(7, &source).is_none());
    cache.store_filmstrip(7, &source, &s);
    cache.store_waveform(7, &source, &w);
    let back = cache.filmstrip(7, &source).unwrap();
    assert_eq!(back.interval, 1.5);
    assert_eq!(back.frames.len(), 3);
    assert_eq!(*back.frames[2].rgba, vec![3; 32]);
    assert!(dir.join("Cache").join(THUMBNAILS_DIR).join("7.png").is_file());
    let peaks = cache.waveform(7, &source).unwrap();
    assert_eq!(peaks.bucket, 240);
    assert!((peaks.channels[0][1] - 0.5).abs() < 0.01);
    // Quiet peaks stay visible.
    assert!(peaks.channels[1][2] > 0.0);
    // The source changed: the entries no longer count.
    std::fs::write(&source, b"another video").unwrap();
    assert!(cache.filmstrip(7, &source).is_none());
    assert!(cache.waveform(7, &source).is_none());
    let _ = std::fs::remove_dir_all(&dir);
}
