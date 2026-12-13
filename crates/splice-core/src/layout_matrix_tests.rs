use super::*;
use crate::ChannelLayout as L;

#[test]
fn identity_for_matching_layouts() {
    let m = PanMatrix::build(L::Surround51, L::Surround51, &SurroundPan::default());
    assert_eq!(m.get(3, 3), 1.0);
    assert_eq!(m.get(0, 1), 0.0);
}

#[test]
fn stereo_into_surround_keeps_front_pair() {
    let m = PanMatrix::build(L::Stereo, L::Surround51, &SurroundPan::default());
    assert_eq!(m.get(0, 0), 1.0);
    assert_eq!(m.get(1, 1), 1.0);
    assert_eq!(m.get(2, 0), 0.0);
}

#[test]
fn mono_panned_to_rear_left_hits_ls() {
    let pan = SurroundPan { x: -0.94, y: -0.34, ..Default::default() };
    let m = PanMatrix::build(L::Mono, L::Surround51, &pan);
    let loudest = (0..6).max_by(|a, b| m.get(*a, 0).total_cmp(&m.get(*b, 0))).unwrap();
    assert_eq!(loudest, 4);
}

#[test]
fn surround_folds_to_stereo() {
    let m = PanMatrix::build(L::Surround51, L::Stereo, &SurroundPan::default());
    assert!(m.get(0, 2) > 0.7 && m.get(0, 3) == 0.0);
}

#[test]
fn height_pan_reaches_top_speakers() {
    let pan = SurroundPan { x: -0.6, y: 0.6, z: 1.0, ..Default::default() };
    let m = PanMatrix::build(L::Mono, L::Surround714, &pan);
    let loudest = (0..12).max_by(|a, b| m.get(*a, 0).total_cmp(&m.get(*b, 0))).unwrap();
    assert_eq!(L::Surround714.labels()[loudest], "Ltf");
}

#[test]
fn custom_layout_with_two_subs() {
    let custom = L::of(&["FL", "FR", "LFE", "LFE2", "TSL", "TSR"]);
    assert_eq!(custom.badge(), "2.2.2");
    let pan = SurroundPan { lfe: 1.0, ..Default::default() };
    let m = PanMatrix::build(L::Mono, custom, &pan);
    assert!(m.get(2, 0) > 0.4 && m.get(3, 0) > 0.4);
    // 7.1.4 folds into it: heights stay on heights, LFE on the first sub.
    let fold = PanMatrix::build(L::Surround714, custom, &SurroundPan::default());
    assert_eq!(fold.get(2, 3), 1.0);
}

#[test]
fn badges_and_ffmpeg_names() {
    assert_eq!(L::Surround714.badge(), "7.1.4");
    assert_eq!(L::Surround51.ff_name(), "FL+FR+FC+LFE+SL+SR");
    assert_eq!(L::Mono.labels(), vec!["M"]);
    assert_eq!(L::from_channels(12), L::Surround714);
}

#[test]
fn speaker_tracks_feed_only_their_speaker() {
    let mut tl = crate::Timeline::new("t", crate::FrameRate::FPS_25, 1920, 1080, ChannelLayout::Surround51);
    let ids = tl.add_speaker_tracks(ChannelLayout::Surround51);
    assert_eq!(ids.len(), 6);
    let lfe = tl.track(ids[3]).unwrap().clone();
    assert_eq!(lfe.routed(ChannelLayout::Surround51).unwrap().ff, "LFE");
    let bus = lfe.bus(ChannelLayout::Surround51);
    let m = lfe.clip_matrix(ChannelLayout::Stereo, bus, &SurroundPan::default(), None);
    for d in 0..6 {
        let sum: f32 = (0..2).map(|s| m.get(d, s)).sum();
        assert_eq!(sum > 0.0, d == 3, "only the LFE channel gets signal");
    }
}
