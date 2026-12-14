use super::*;
use crate::{Clip, ClipId, FrameRate, MediaId, MediaInfo, MediaKind, Timeline, TrackKind, Transition, TransitionKind};

fn scratch(name: &str) -> PathBuf {
    let d = std::env::temp_dir().join(format!("splice-format-{name}-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&d);
    std::fs::create_dir_all(&d).unwrap();
    d
}

fn sample(media_path: PathBuf) -> Project {
    let mut tl = Timeline::new("T", FrameRate::new(30000, 1001), 1920, 1080, crate::ChannelLayout::Stereo);
    let track = tl.tracks_of(TrackKind::Video).next().unwrap().id;
    let mut c = Clip::new(MediaId(7), track, "a", 31, 120);
    c.source_in = 13;
    c.fade_in = 5;
    c.transition = Some(Transition::new(TransitionKind::GROUPS[0].1[0], 15));
    c.set_param(crate::Param::Zoom, 10, 1.5);
    let _ = ClipId::new();
    tl.clips.push(c);
    let mut p = Project::new("Summer", tl);
    p.media.push(MediaInfo {
        id: MediaId(7),
        path: media_path,
        name: "a.wav".into(),
        kind: MediaKind::Audio,
        duration: 9.0,
        width: 0,
        height: 0,
        fps: None,
        audio_channels: 2,
        video_codec: String::new(),
        audio_codec: "pcm".into(),
        file_size: 4,
        bin: "Audio".into(),
    });
    p
}

fn same(a: &Project, b: &Project) {
    assert_eq!(serde_json::to_string(&a.timeline).unwrap(), serde_json::to_string(&b.timeline).unwrap());
    assert_eq!(a.media[0].path, b.media[0].path);
    assert_eq!(a.bins, b.bins);
}

#[test]
fn round_trip_in_ticks() {
    let dir = scratch("rt");
    let media = dir.join("Summer").join(MEDIA_DIR).join("a.wav");
    std::fs::create_dir_all(media.parent().unwrap()).unwrap();
    std::fs::write(&media, b"wave").unwrap();
    let mut p = sample(media);
    let folder = dir.join("Summer");
    p.save(&folder).unwrap();
    let text = std::fs::read_to_string(folder.join(PROJECT_FILE)).unwrap();
    assert!(text.starts_with("(\n  version: 2,"), "{text}");
    // 31 frames at 29.97 fps in ticks.
    assert!(text.contains(&ticks::frames_to_ticks(31, FrameRate::new(30000, 1001)).to_string()));
    assert!(std::fs::read_to_string(folder.join(LIBRARY_FILE)).unwrap().contains("\"Media/a.wav\""));
    same(&p, &Project::load(&folder).unwrap());
    same(&p, &Project::load(&folder.join(PROJECT_FILE)).unwrap());
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn format_1_upgrades_next_to_the_file() {
    let dir = scratch("v1");
    let media = dir.join("a.wav");
    std::fs::write(&media, b"wave").unwrap();
    let p = sample(media.clone());
    let mut old = p.clone();
    old.media[0].path = "a.wav".into();
    let file = dir.join("Summer.splice");
    std::fs::write(&file, serde_json::to_string_pretty(&old).unwrap()).unwrap();
    let opened = open(&file).unwrap();
    assert_eq!(opened.upgraded_from.as_deref(), Some(file.as_path()));
    assert_eq!(opened.project.path.as_deref(), Some(dir.join("Summer").as_path()));
    assert!(file.exists(), "the old file stays");
    same(&p, &opened.project);
    same(&p, &Project::load(&dir.join("Summer")).unwrap());
    // A second upgrade doesn't overwrite the first folder.
    assert_eq!(open(&file).unwrap().project.path.as_deref(), Some(dir.join("Summer 2").as_path()));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn newer_formats_are_refused() {
    let dir = scratch("new");
    std::fs::write(dir.join(PROJECT_FILE), "(version: 99, name: \"x\")").unwrap();
    assert!(matches!(load(&dir), Err(Error::TooNew(99))));
    let _ = std::fs::remove_dir_all(&dir);
}

#[test]
fn export_packs_linked_media_and_unpacks() {
    let dir = scratch("ex");
    let outside = dir.join("elsewhere.wav");
    std::fs::write(&outside, b"linked").unwrap();
    let mut p = sample(outside);
    let folder = dir.join("Summer");
    p.save(&folder).unwrap();
    assert_eq!(export::linked_count(&p), 1);
    let pkg = dir.join("Summer.spliceproj2");
    let missing = export::prepare(&p, export::Options::default()).unwrap().write(&pkg, &|_| {}, &|| false).unwrap();
    assert!(missing.is_empty());
    let back = dir.join("back");
    std::fs::create_dir_all(&back).unwrap();
    let out = export::unpack(&pkg, &back, &|_| {}).unwrap();
    assert_eq!(out, back.join("Summer"));
    let q = Project::load(&out).unwrap();
    assert_eq!(q.media[0].path, out.join(MEDIA_DIR).join("elsewhere.wav"));
    assert_eq!(std::fs::read(&q.media[0].path).unwrap(), b"linked");
    let _ = std::fs::remove_dir_all(&dir);
}
