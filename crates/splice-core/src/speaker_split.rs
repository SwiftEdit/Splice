//! Speaker tracks: one mono track per speaker of the master format. A file
//! placed on them is split by channel, so every channel lands on the track
//! of its speaker (folded to the nearest speaker when the master has none).

use crate::{ChannelLayout, Clip, ClipId, Speaker, Timeline, Track, TrackId, TrackKind};

/// The speaker of `master` that source speaker `s` plays on.
pub fn fold(s: Speaker, master: ChannelLayout) -> Option<Speaker> {
    let speakers = master.speakers();
    if speakers.contains(&s) {
        return Some(s);
    }
    let Some(az) = s.azimuth else {
        // LFE2 goes to the first subwoofer; no subwoofer: dropped.
        return speakers.iter().copied().find(|t| t.is_lfe());
    };
    // Nearest angle, height speakers to height speakers first.
    let dist = |t: &Speaker| {
        let d = (t.azimuth.unwrap_or(0.0) - az).rem_euclid(360.0);
        d.min(360.0 - d) + if t.top != s.top { 1000.0 } else { 0.0 }
    };
    speakers.into_iter().filter(|t| !t.is_lfe()).min_by(|a, b| dist(a).total_cmp(&dist(b)))
}

/// Source channels grouped by the speaker they play on: (speaker, mask of
/// source channel indices). A mono file plays on the centre, or on L and R
/// when there is no centre.
pub fn split(src: ChannelLayout, master: ChannelLayout) -> Vec<(Speaker, u32)> {
    let mut out: Vec<(Speaker, u32)> = Vec::new();
    let speakers = src.speakers();
    if speakers.len() == 1 && !speakers[0].is_lfe() && !master.speakers().contains(&speakers[0]) {
        return master.speakers().into_iter().filter(|s| s.bit <= 1).map(|s| (s, 1)).collect();
    }
    for (i, s) in speakers.into_iter().enumerate() {
        let Some(t) = fold(s, master) else { continue };
        match out.iter_mut().find(|o| o.0 == t) {
            Some(o) => o.1 |= 1 << i,
            None => out.push((t, 1 << i)),
        }
    }
    out.sort_by_key(|o| master.speakers().iter().position(|s| *s == o.0));
    out
}

impl Timeline {
    /// The first track that plays only on `speaker`.
    pub fn speaker_track(&self, speaker: Speaker) -> Option<TrackId> {
        self.tracks.iter().find(|t| t.kind == TrackKind::Audio && t.speaker == Some(speaker.bit)).map(|t| t.id)
    }

    pub fn uses_speaker_tracks(&self) -> bool {
        self.tracks.iter().any(|t| t.kind == TrackKind::Audio && t.routed(self.master_layout).is_some())
    }

    /// The track for `speaker`, added after the other speaker tracks if missing.
    pub fn ensure_speaker_track(&mut self, speaker: Speaker) -> TrackId {
        if let Some(id) = self.speaker_track(speaker) {
            return id;
        }
        let mut track = Track::new(TrackKind::Audio, speaker.name, ChannelLayout::Mono);
        track.speaker = Some(speaker.bit);
        let id = track.id;
        let order = |t: &Track| t.speaker.and_then(|b| self.master_layout.speakers().iter().position(|s| s.bit == b));
        let mine = self.master_layout.speakers().iter().position(|s| *s == speaker);
        let at = self.tracks.iter().position(|t| t.kind == TrackKind::Audio && order(t).is_some_and(|o| Some(o) > mine));
        let last_speaker = self.tracks.iter().rposition(|t| t.speaker.is_some()).map(|i| i + 1);
        self.tracks.insert(at.or(last_speaker).unwrap_or(self.tracks.len()), track);
        id
    }

    /// Places `clip` (audio of a `src` file) on the speaker tracks: one clip
    /// per speaker, each playing only its channels, all linked together.
    pub fn place_on_speakers(&mut self, clip: Clip, src: ChannelLayout) -> Vec<ClipId> {
        let parts = split(src, self.master_layout);
        let link = clip.link.or_else(|| (parts.len() > 1).then(crate::ids::next_id));
        parts
            .into_iter()
            .map(|(sp, mask)| {
                let mut c = clip.clone();
                c.id = ClipId::new();
                c.track = self.ensure_speaker_track(sp);
                c.link = link;
                let all = (1u32 << src.channels().min(31)) - 1;
                c.channels = Some(mask).filter(|m| *m != all);
                self.place_clip(c)
            })
            .collect()
    }

    /// After a change of the master format: a track for every new speaker;
    /// empty tracks of speakers the format no longer has are removed.
    pub fn sync_speaker_tracks(&mut self) {
        let master = self.master_layout;
        let gone: Vec<TrackId> = self
            .tracks
            .iter()
            .filter(|t| t.speaker.is_some() && t.routed(master).is_none() && !self.clips.iter().any(|c| c.track == t.id))
            .map(|t| t.id)
            .collect();
        self.tracks.retain(|t| !gone.contains(&t.id));
        for sp in master.speakers() {
            self.ensure_speaker_track(sp);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn labels(v: &[(Speaker, u32)]) -> Vec<(&'static str, u32)> {
        v.iter().map(|(s, m)| (s.label, *m)).collect()
    }

    #[test]
    fn files_split_onto_speakers() {
        #[allow(non_upper_case_globals)]
        const Mono: ChannelLayout = ChannelLayout::Mono;
        assert_eq!(labels(&split(ChannelLayout::Stereo, ChannelLayout::Surround71)), vec![("L", 1), ("R", 2)]);
        assert_eq!(labels(&split(Mono, ChannelLayout::Surround71)), vec![("C", 1)]);
        assert_eq!(labels(&split(Mono, ChannelLayout::Stereo)), vec![("L", 1), ("R", 1)]);
        assert_eq!(split(ChannelLayout::Surround71, ChannelLayout::Surround71).len(), 8);
        // 7.1.4 into 5.1: heights and backs fold onto the nearest speakers.
        let s = split(ChannelLayout::Surround714, ChannelLayout::Surround51);
        assert_eq!(s.len(), 6);
        assert_eq!(s.iter().map(|o| o.1.count_ones()).sum::<u32>(), 12);
    }

    #[test]
    fn master_change_adds_missing_speaker_tracks() {
        let mut tl = Timeline::new("t", crate::FrameRate::FPS_25, 1920, 1080, ChannelLayout::Surround51);
        tl.tracks.retain(|t| t.kind == TrackKind::Video);
        tl.add_speaker_tracks(ChannelLayout::Surround51);
        tl.master_layout = ChannelLayout::Surround71;
        tl.sync_speaker_tracks();
        let names: Vec<_> = tl.tracks_of(TrackKind::Audio).map(|t| t.name.as_str()).collect();
        assert_eq!(names.len(), 8);
        let clip = Clip::new(crate::MediaId::new(), tl.tracks[0].id, "a", 0, 10);
        let ids = tl.place_on_speakers(clip, ChannelLayout::Surround51);
        assert_eq!(ids.len(), 6);
        assert!(ids.iter().all(|id| tl.clip(*id).unwrap().link.is_some()));
        tl.master_layout = ChannelLayout::Stereo;
        tl.sync_speaker_tracks();
        // Tracks with clips stay; the empty back speakers go.
        assert_eq!(tl.tracks_of(TrackKind::Audio).count(), 6);
    }
}
