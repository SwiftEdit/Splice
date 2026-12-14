//! "New Project" dialog: frame format (16:9, 9:16 …), resolution, frame
//! rate, audio master bus and starting tracks: everything a project needs.

pub(crate) mod formats;
mod view;

pub use formats::ratio_label;
use crate::layouts::LayoutDesigner;
use splice_core::{ChannelLayout, FrameRate};

pub struct NewProjectSpec {
    pub name: String,
    pub width: u32,
    pub height: u32,
    pub rate: FrameRate,
    pub master: ChannelLayout,
    pub video_tracks: usize,
    pub audio_tracks: usize,
    pub audio_layout: ChannelLayout,
    /// One mono track per speaker of the master instead of `audio_tracks`.
    pub speaker_tracks: bool,
}

pub struct NewProjectDialog {
    pub open: bool,
    pub(crate) name: String,
    pub(crate) aspect: usize,
    /// Index into the aspect's sizes; `None` = custom size.
    pub(crate) size: Option<usize>,
    pub(crate) custom: (u32, u32),
    pub(crate) rate: usize,
    pub(crate) master: ChannelLayout,
    pub(crate) video_tracks: usize,
    pub(crate) audio_tracks: usize,
    pub(crate) audio_layout: ChannelLayout,
    pub(crate) speaker_tracks: bool,
    pub(crate) designer: LayoutDesigner,
}

impl Default for NewProjectDialog {
    fn default() -> Self {
        Self {
            open: false,
            name: "Untitled Project".into(),
            aspect: 0,
            size: Some(1),
            custom: (1920, 1080),
            rate: 2,
            master: ChannelLayout::Stereo,
            video_tracks: 2,
            audio_tracks: 2,
            audio_layout: ChannelLayout::Stereo,
            speaker_tracks: false,
            designer: LayoutDesigner::default(),
        }
    }
}

impl NewProjectDialog {
    /// Preset used by the screenshot autopilot: UHD 16:9, 25 fps, 7.1.4.
    pub fn showcase(&mut self) {
        self.open = true;
        self.name = "Summer Coast".into();
        self.size = Some(3);
        self.set_master(ChannelLayout::Surround714);
    }

    /// Surround masters start with one track per speaker.
    pub(crate) fn set_master(&mut self, l: ChannelLayout) {
        self.master = l;
        self.speaker_tracks = l.is_surround();
    }

    pub(crate) fn frame_size(&self) -> (u32, u32) {
        match self.size {
            Some(i) => {
                let (_, w, h) = formats::ASPECTS[self.aspect].sizes[i];
                (w, h)
            }
            None => self.custom,
        }
    }

    pub(crate) fn spec(&self) -> NewProjectSpec {
        let (width, height) = self.frame_size();
        let (_, n, d) = formats::RATES[self.rate];
        let name = self.name.trim();
        NewProjectSpec {
            name: if name.is_empty() { "Untitled Project".into() } else { name.into() },
            width,
            height,
            rate: FrameRate::new(n, d),
            master: self.master,
            video_tracks: self.video_tracks,
            audio_tracks: self.audio_tracks,
            audio_layout: self.audio_layout,
            speaker_tracks: self.speaker_tracks,
        }
    }
}
