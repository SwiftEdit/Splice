use crate::{ChannelLayout, Clip, ClipId, FrameRate, Track, TrackId, TrackKind};
use serde::{Deserialize, Serialize};

/// A sequence: tracks plus the clips placed on them.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Timeline {
    pub name: String,
    pub rate: FrameRate,
    pub width: u32,
    pub height: u32,
    pub master_layout: ChannelLayout,
    pub master_gain_db: f32,
    /// Ordered bottom-up per kind: the first video track is V1 (lowest layer).
    pub tracks: Vec<Track>,
    pub clips: Vec<Clip>,
    /// Kept in the timeline's `.splicemarks` file, not in its RON file.
    #[serde(skip)]
    pub markers: Vec<crate::marker::Marker>,
}

impl Timeline {
    pub fn new(name: impl Into<String>, rate: FrameRate, width: u32, height: u32, master: ChannelLayout) -> Self {
        let mut tl = Self {
            name: name.into(),
            rate,
            width,
            height,
            master_layout: master,
            master_gain_db: 0.0,
            tracks: Vec::new(),
            clips: Vec::new(),
            markers: Vec::new(),
        };
        tl.add_track(TrackKind::Video, ChannelLayout::Stereo);
        tl.add_track(TrackKind::Video, ChannelLayout::Stereo);
        tl.add_track(TrackKind::Audio, ChannelLayout::Stereo);
        tl.add_track(TrackKind::Audio, ChannelLayout::Stereo);
        tl
    }

    pub fn tracks_of(&self, kind: TrackKind) -> impl Iterator<Item = &Track> {
        self.tracks.iter().filter(move |t| t.kind == kind)
    }

    pub fn track(&self, id: TrackId) -> Option<&Track> {
        self.tracks.iter().find(|t| t.id == id)
    }

    pub fn track_mut(&mut self, id: TrackId) -> Option<&mut Track> {
        self.tracks.iter_mut().find(|t| t.id == id)
    }

    /// `V1`, `A3`… label of a track.
    pub fn track_label(&self, id: TrackId) -> String {
        let Some(track) = self.track(id) else { return "?".into() };
        let n = self.tracks_of(track.kind).position(|t| t.id == id).unwrap_or(0) + 1;
        match track.kind {
            TrackKind::Video => format!("V{n}"),
            TrackKind::Audio => format!("A{n}"),
        }
    }

    pub fn clip(&self, id: ClipId) -> Option<&Clip> {
        self.clips.iter().find(|c| c.id == id)
    }

    pub fn clip_mut(&mut self, id: ClipId) -> Option<&mut Clip> {
        self.clips.iter_mut().find(|c| c.id == id)
    }

    /// Mutable access to the clips with the given ids.
    pub fn clips_mut<'a>(&'a mut self, ids: &'a [ClipId]) -> impl Iterator<Item = &'a mut Clip> + 'a {
        self.clips.iter_mut().filter(move |c| ids.contains(&c.id))
    }

    pub fn clips_on(&self, track: TrackId) -> impl Iterator<Item = &Clip> {
        self.clips.iter().filter(move |c| c.track == track)
    }

    /// The clip visible/audible on `track` at `frame`.
    pub fn clip_at(&self, track: TrackId, frame: i64) -> Option<&Clip> {
        self.clips_on(track).find(|c| c.contains(frame))
    }

    /// Last frame that contains media.
    pub fn duration(&self) -> i64 {
        self.clips.iter().map(Clip::end).max().unwrap_or(0)
    }

    pub fn is_track_locked(&self, id: TrackId) -> bool {
        self.track(id).is_some_and(|t| t.locked)
    }

    /// Whether any audio track is soloed (then only soloed tracks play).
    pub fn any_solo(&self) -> bool {
        self.tracks.iter().any(|t| t.solo)
    }

    /// Edit points used for snapping.
    pub fn snap_points(&self, exclude: &[ClipId]) -> Vec<i64> {
        let mut pts = vec![0];
        for c in self.clips.iter().filter(|c| !exclude.contains(&c.id)) {
            pts.push(c.start);
            pts.push(c.end());
        }
        pts.sort_unstable();
        pts.dedup();
        pts
    }

    /// Expands a selection to all clips linked with it.
    pub fn with_links(&self, ids: &[ClipId]) -> Vec<ClipId> {
        let links: Vec<u64> = ids.iter().filter_map(|id| self.clip(*id)?.link).collect();
        let mut out: Vec<ClipId> = self
            .clips
            .iter()
            .filter(|c| ids.contains(&c.id) || c.link.is_some_and(|l| links.contains(&l)))
            .map(|c| c.id)
            .collect();
        out.dedup();
        out
    }
}
