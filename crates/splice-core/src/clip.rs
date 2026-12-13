use crate::anim::{Animation, Param};
use crate::color::{ColorAdjust, Look};
use crate::ease::Ease;
use crate::fx_kind::Fx;
use crate::transition::Transition;
use crate::{ClipId, MediaId, SurroundPan, TrackId};
use serde::{Deserialize, Serialize};

/// Spatial transform of a video clip inside the timeline frame.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct Transform {
    pub zoom: f32,
    /// Offset in timeline pixels.
    pub x: f32,
    pub y: f32,
    /// Degrees, clockwise.
    pub rotation: f32,
    /// 0..=1
    pub opacity: f32,
    pub flip_h: bool,
    pub flip_v: bool,
}

impl Default for Transform {
    fn default() -> Self {
        Self { zoom: 1.0, x: 0.0, y: 0.0, rotation: 0.0, opacity: 1.0, flip_h: false, flip_v: false }
    }
}

/// Per-clip audio settings.
#[derive(Clone, Copy, Debug, PartialEq, Serialize, Deserialize)]
pub struct ClipAudio {
    pub gain_db: f32,
    pub pan: SurroundPan,
    pub muted: bool,
}

impl Default for ClipAudio {
    fn default() -> Self {
        Self { gain_db: 0.0, pan: SurroundPan::default(), muted: false }
    }
}

/// A piece of media placed on a track. All positions are timeline frames.
#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Clip {
    pub id: ClipId,
    pub media: MediaId,
    pub track: TrackId,
    pub name: String,
    pub start: i64,
    pub duration: i64,
    /// Offset into the source media, in timeline frames.
    pub source_in: i64,
    /// Clips with the same link id (e.g. video + its audio) move together.
    pub link: Option<u64>,
    pub transform: Transform,
    pub audio: ClipAudio,
    pub fade_in: i64,
    pub fade_out: i64,
    /// Curves of the fades (how they start and stop).
    #[serde(default)]
    pub fade_in_ease: Ease,
    #[serde(default)]
    pub fade_out_ease: Ease,
    pub enabled: bool,
    #[serde(default, skip_serializing_if = "Animation::is_empty")]
    pub anim: Animation,
    /// Transition from the clip before this one.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub transition: Option<Transition>,
    /// Colour correction and look (filter).
    #[serde(default, skip_serializing_if = "ColorAdjust::is_neutral")]
    pub color: ColorAdjust,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub look: Option<Look>,
    /// Video effects, applied in order after the colour.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub fx: Vec<Fx>,
    /// Audio: only these source channels play (bit i = channel i).
    /// Set when a file is split onto speaker tracks.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub channels: Option<u32>,
}

impl Clip {
    pub fn new(media: MediaId, track: TrackId, name: impl Into<String>, start: i64, duration: i64) -> Self {
        Self {
            id: ClipId::new(),
            media,
            track,
            name: name.into(),
            start,
            duration: duration.max(1),
            source_in: 0,
            link: None,
            transform: Transform::default(),
            audio: ClipAudio::default(),
            fade_in: 0,
            fade_out: 0,
            fade_in_ease: Ease::InOut,
            fade_out_ease: Ease::InOut,
            enabled: true,
            anim: Animation::default(),
            transition: None,
            color: ColorAdjust::default(),
            look: None,
            fx: Vec::new(),
            channels: None,
        }
    }

    pub fn end(&self) -> i64 {
        self.start + self.duration
    }

    pub fn contains(&self, frame: i64) -> bool {
        frame >= self.start && frame < self.end()
    }

    pub fn overlaps(&self, start: i64, end: i64) -> bool {
        self.start < end && start < self.end()
    }

    /// Position inside the source (timeline frames) for a timeline frame.
    pub fn source_frame(&self, frame: i64) -> i64 {
        self.source_in + (frame - self.start)
    }

    /// Fade envelope (0..=1) at a timeline frame, used for video and audio.
    pub fn fade_gain(&self, frame: f64) -> f32 {
        let local = frame - self.start as f64;
        let mut g = 1.0f32;
        if self.fade_in > 0 {
            g = g.min(self.fade_in_ease.apply((local / self.fade_in as f64) as f32).clamp(0.0, 1.0));
        }
        if self.fade_out > 0 {
            g = g.min(self.fade_out_ease.apply(((self.end() as f64 - frame) / self.fade_out as f64) as f32).clamp(0.0, 1.0));
        }
        g
    }

    /// Transform at a (fractional) clip-local frame, keyframes applied.
    pub fn transform_at(&self, local: f64) -> Transform {
        let (a, t) = (&self.anim, &self.transform);
        if a.is_empty() {
            return *t;
        }
        Transform {
            x: a.value(Param::X, local, t.x),
            y: a.value(Param::Y, local, t.y),
            zoom: a.value(Param::Zoom, local, t.zoom).max(0.0),
            rotation: a.value(Param::Rotation, local, t.rotation),
            opacity: a.value(Param::Opacity, local, t.opacity).clamp(0.0, 1.0),
            ..*t
        }
    }

    /// Largest zoom the clip reaches (for render quality).
    pub fn max_zoom(&self) -> f32 {
        self.anim.keys(Param::Zoom).iter().map(|k| k.value).fold(self.transform.zoom, f32::max)
    }

    /// Clip volume in dB at a clip-local frame (keyframes applied).
    pub fn gain_db_at(&self, local: f64) -> f32 {
        self.anim.value(Param::Volume, local, self.audio.gain_db)
    }

    /// Sets a property: as a keyframe at `local` when it is animated,
    /// otherwise as its fixed value.
    pub fn set_param(&mut self, p: Param, local: i64, v: f32) {
        if self.anim.is_animated(p) {
            self.anim.set_key(p, local, v);
            return;
        }
        match p {
            Param::X => self.transform.x = v,
            Param::Y => self.transform.y = v,
            Param::Zoom => self.transform.zoom = v,
            Param::Rotation => self.transform.rotation = v,
            Param::Opacity => self.transform.opacity = v,
            Param::Volume => self.audio.gain_db = v,
        }
    }

    /// Current value of an animatable property (base value or keyframes).
    pub fn param_value(&self, p: Param, local: f64) -> f32 {
        match p {
            Param::Volume => self.gain_db_at(local),
            _ => {
                let t = self.transform_at(local);
                match p {
                    Param::X => t.x,
                    Param::Y => t.y,
                    Param::Zoom => t.zoom,
                    Param::Rotation => t.rotation,
                    _ => t.opacity,
                }
            }
        }
    }
}
