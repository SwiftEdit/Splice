//! Editing operations. All edits are "overwrite" style: whatever is underneath
//! the edited region gets trimmed, split or removed, exactly like a NLE.

use crate::ids::next_id;
use crate::{ChannelLayout, Clip, ClipId, Timeline, Track, TrackId, TrackKind};

impl Timeline {
    pub fn add_track(&mut self, kind: TrackKind, layout: ChannelLayout) -> TrackId {
        let n = self.tracks_of(kind).count() + 1;
        let name = match kind {
            TrackKind::Video => format!("Video {n}"),
            TrackKind::Audio => format!("Audio {n}"),
        };
        let track = Track::new(kind, name, layout);
        let id = track.id;
        self.tracks.push(track);
        id
    }

    /// One mono track per speaker of `layout`, each routed to its speaker.
    pub fn add_speaker_tracks(&mut self, layout: ChannelLayout) -> Vec<TrackId> {
        layout
            .speakers()
            .into_iter()
            .map(|sp| {
                let mut track = Track::new(TrackKind::Audio, sp.name, ChannelLayout::Mono);
                track.speaker = Some(sp.bit);
                let id = track.id;
                self.tracks.push(track);
                id
            })
            .collect()
    }

    pub fn remove_track(&mut self, id: TrackId) {
        self.tracks.retain(|t| t.id != id);
        self.clips.retain(|c| c.track != id);
    }

    /// Clears `[start, end)` on a track, keeping clips listed in `keep`.
    pub fn clear_range(&mut self, track: TrackId, start: i64, end: i64, keep: &[ClipId]) {
        let mut added = Vec::new();
        self.clips.retain_mut(|c| {
            if c.track != track || keep.contains(&c.id) || !c.overlaps(start, end) {
                return true;
            }
            if c.start >= start && c.end() <= end {
                return false; // fully covered
            }
            if c.start < start && c.end() > end {
                let mut tail = c.clone();
                tail.id = ClipId::new();
                tail.source_in += end - c.start;
                tail.duration = c.end() - end;
                tail.start = end;
                tail.fade_in = 0;
                tail.anim.shift(-(end - c.start));
                tail.transition = None;
                added.push(tail);
                c.duration = start - c.start;
                c.fade_out = 0;
            } else if c.start < start {
                c.duration = start - c.start;
            } else {
                let cut = end - c.start;
                c.anim.shift(-cut);
                c.source_in += cut;
                c.duration -= cut;
                c.start = end;
            }
            true
        });
        self.clips.extend(added);
    }

    /// Places a clip, overwriting what is underneath.
    pub fn place_clip(&mut self, clip: Clip) -> ClipId {
        self.clear_range(clip.track, clip.start, clip.end(), &[]);
        let id = clip.id;
        self.clips.push(clip);
        id
    }

    /// Moves clips (and everything linked to them) by `delta` frames and
    /// optionally to other tracks (`track_map` = old → new).
    pub fn move_clips(&mut self, ids: &[ClipId], delta: i64, track_map: &[(TrackId, TrackId)]) {
        let group = self.with_links(ids);
        let min_start = group.iter().filter_map(|id| self.clip(*id)).map(|c| c.start).min().unwrap_or(0);
        let delta = delta.max(-min_start);
        for id in &group {
            if let Some(c) = self.clip_mut(*id) {
                c.start += delta;
                if let Some((_, to)) = track_map.iter().find(|(from, _)| *from == c.track) {
                    c.track = *to;
                }
            }
        }
        let moved: Vec<(TrackId, i64, i64)> =
            group.iter().filter_map(|id| self.clip(*id)).map(|c| (c.track, c.start, c.end())).collect();
        for (track, s, e) in moved {
            self.clear_range(track, s, e, &group);
        }
    }

    /// Moves the in-point of a clip (cannot reach before the source start).
    pub fn trim_start(&mut self, id: ClipId, new_start: i64) {
        let Some(c) = self.clip(id).cloned() else { return };
        let s = new_start.clamp((c.start - c.source_in).max(0), c.end() - 1);
        let delta = s - c.start;
        if delta < 0 {
            self.clear_range(c.track, s, c.start, &[id]);
        }
        if let Some(c) = self.clip_mut(id) {
            c.start = s;
            c.anim.shift(-delta);
            c.source_in += delta;
            c.duration -= delta;
        }
    }

    /// Moves the out-point of a clip.
    pub fn trim_end(&mut self, id: ClipId, new_end: i64, max_source: Option<i64>) {
        let Some(c) = self.clip(id).cloned() else { return };
        let mut e = new_end.max(c.start + 1);
        if let Some(max) = max_source {
            e = e.min(c.start + (max - c.source_in));
        }
        if e > c.end() {
            self.clear_range(c.track, c.end(), e, &[id]);
        }
        if let Some(c) = self.clip_mut(id) {
            c.duration = e - c.start;
        }
    }

    /// Blade: splits clips at `frame`. Only `ids` (or all clips on unlocked tracks
    /// when empty). Linked partners are split too and stay linked pairwise.
    pub fn split_at(&mut self, frame: i64, ids: &[ClipId]) -> Vec<ClipId> {
        let targets: Vec<ClipId> = if ids.is_empty() {
            self.clips.iter().filter(|c| c.contains(frame) && !self.is_track_locked(c.track)).map(|c| c.id).collect()
        } else {
            self.with_links(ids)
        };
        let mut new_links = std::collections::HashMap::new();
        let mut created = Vec::new();
        for id in targets {
            let Some(c) = self.clip(id).cloned() else { continue };
            if !c.contains(frame) || frame == c.start {
                continue;
            }
            let mut right = c.clone();
            right.id = ClipId::new();
            right.start = frame;
            right.source_in += frame - c.start;
            right.duration = c.end() - frame;
            right.fade_in = 0;
            right.anim.shift(-(frame - c.start));
            right.transition = None;
            right.link = c.link.map(|l| *new_links.entry(l).or_insert_with(next_id));
            if let Some(left) = self.clip_mut(id) {
                left.duration = frame - left.start;
                left.fade_out = 0;
            }
            created.push(right.id);
            self.clips.push(right);
        }
        created
    }

    /// Removes clips; with `ripple` the gap is closed on the affected tracks.
    pub fn delete_clips(&mut self, ids: &[ClipId], ripple: bool) {
        let gone: Vec<Clip> = self.clips.iter().filter(|c| ids.contains(&c.id)).cloned().collect();
        self.clips.retain(|c| !ids.contains(&c.id));
        if !ripple {
            return;
        }
        for g in gone {
            for c in self.clips.iter_mut().filter(|c| c.track == g.track && c.start >= g.end()) {
                c.start -= g.duration;
            }
        }
    }
}
