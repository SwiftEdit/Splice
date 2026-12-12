use splice_core::*;

fn setup() -> (Timeline, TrackId) {
    let tl = Timeline::new("t", FrameRate::FPS_25, 1920, 1080, ChannelLayout::Stereo);
    let v1 = tl.tracks_of(TrackKind::Video).next().unwrap().id;
    (tl, v1)
}

#[test]
fn overwrite_splits_underlying_clip() {
    let (mut tl, v1) = setup();
    let a = tl.place_clip(Clip::new(MediaId(1), v1, "a", 0, 100));
    tl.place_clip(Clip::new(MediaId(2), v1, "b", 40, 20));
    assert_eq!(tl.clips.len(), 3);
    assert_eq!(tl.clip(a).unwrap().duration, 40);
    let tail = tl.clips.iter().find(|c| c.start == 60).unwrap();
    assert_eq!(tail.source_in, 60);
    assert_eq!(tail.duration, 40);
}

#[test]
fn split_keeps_links_pairwise() {
    let (mut tl, v1) = setup();
    let a1 = tl.tracks_of(TrackKind::Audio).next().unwrap().id;
    let mut v = Clip::new(MediaId(1), v1, "v", 0, 100);
    let mut a = Clip::new(MediaId(1), a1, "a", 0, 100);
    v.link = Some(77);
    a.link = Some(77);
    let vid = tl.place_clip(v);
    tl.place_clip(a);
    let created = tl.split_at(50, &[vid]);
    assert_eq!(created.len(), 2);
    let links: Vec<_> = created.iter().map(|id| tl.clip(*id).unwrap().link).collect();
    assert_eq!(links[0], links[1]);
    assert_ne!(links[0], Some(77));
}

#[test]
fn move_overwrites_and_clamps_at_zero() {
    let (mut tl, v1) = setup();
    let a = tl.place_clip(Clip::new(MediaId(1), v1, "a", 0, 50));
    let b = tl.place_clip(Clip::new(MediaId(2), v1, "b", 60, 50));
    tl.move_clips(&[b], -30, &[]);
    assert_eq!(tl.clip(b).unwrap().start, 30);
    assert_eq!(tl.clip(a).unwrap().duration, 30);
    tl.move_clips(&[b], -1000, &[]);
    assert_eq!(tl.clip(b).unwrap().start, 0);
}

#[test]
fn trims_respect_source_bounds() {
    let (mut tl, v1) = setup();
    let a = tl.place_clip(Clip::new(MediaId(1), v1, "a", 10, 50));
    tl.trim_start(a, 0);
    assert_eq!(tl.clip(a).unwrap().start, 10, "no media before source start");
    tl.trim_end(a, 500, Some(80));
    assert_eq!(tl.clip(a).unwrap().end(), 90);
}

#[test]
fn ripple_delete_closes_gap() {
    let (mut tl, v1) = setup();
    let a = tl.place_clip(Clip::new(MediaId(1), v1, "a", 0, 50));
    let b = tl.place_clip(Clip::new(MediaId(2), v1, "b", 50, 50));
    tl.delete_clips(&[a], true);
    assert_eq!(tl.clip(b).unwrap().start, 0);
}
