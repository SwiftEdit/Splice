use crate::cache::FrameKey;
use crate::media_store::{media_frame_index, MediaMap};
use splice_core::{Layer, MediaId, Timeline, TrackKind};
use std::collections::HashSet;

/// Frames the viewer will need soon, most urgent first.
#[derive(Default)]
pub struct Plan {
    pub keys: Vec<FrameKey>,
    pub set: HashSet<FrameKey>,
}

impl Plan {
    fn push(&mut self, key: FrameKey) {
        if self.set.insert(key) {
            self.keys.push(key);
        }
    }
}

pub struct PlanInput<'a> {
    pub timeline: &'a Timeline,
    pub media: &'a MediaMap,
    pub playhead: i64,
    pub playing: bool,
    pub speed: i32,
    /// Look-ahead in timeline frames.
    pub lookahead: i64,
    /// Source viewer: media + media frame index.
    pub source: Option<(MediaId, i64)>,
}

/// Keys for all visible video layers at a timeline frame.
/// During transitions both clips are needed.
pub fn keys_at(tl: &Timeline, media: &MediaMap, frame: i64) -> Vec<FrameKey> {
    let mut out = Vec::new();
    for t in tl.tracks_of(TrackKind::Video).filter(|t| t.enabled) {
        let clips = match tl.layer_at(t.id, frame as f64) {
            Some(Layer::Clip(c)) => [Some(c), None],
            Some(Layer::Mix { a, b, .. }) => [Some(b), a],
            None => continue,
        };
        for c in clips.into_iter().flatten() {
            if let Some(m) = media.get(&c.media).filter(|m| m.info.has_video()) {
                out.push((c.media, media_frame_index(&m.info, c.source_frame(frame), tl.rate)));
            }
        }
    }
    out
}

pub fn plan(input: &PlanInput) -> Plan {
    let mut p = Plan::default();
    let PlanInput { timeline: tl, media, playhead, .. } = *input;
    let add_frame = |p: &mut Plan, f: i64| {
        if f >= 0 {
            keys_at(tl, media, f).into_iter().for_each(|k| p.push(k));
        }
    };
    if input.playing {
        let step = input.speed.signum().max(-1) as i64 * input.speed.unsigned_abs().max(1) as i64;
        let dir = step.signum();
        // Never plan the current frame: that one is already late.
        for k in 1..=input.lookahead {
            add_frame(&mut p, playhead + k * step.abs() * dir);
        }
        for k in 1..=8 {
            add_frame(&mut p, playhead - k * dir);
        }
    } else {
        add_frame(&mut p, playhead);
        for k in 1..=12 {
            add_frame(&mut p, playhead + k);
            add_frame(&mut p, playhead - k);
        }
        for k in 13..=input.lookahead / 2 {
            add_frame(&mut p, playhead + k);
        }
    }
    if let Some((m, f)) = input.source {
        if media.get(&m).is_some_and(|e| e.info.has_video()) {
            let still = media.get(&m).is_some_and(|e| e.is_still());
            for k in 0..if still { 1 } else { 24 } {
                p.push((m, f + k));
            }
        }
    }
    p
}
