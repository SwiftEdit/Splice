//! Splice core data model.
//!
//! Everything in here is plain data: cheap to clone, `Send + Sync`, and
//! serialisable. The playback engine works on immutable `Arc<Timeline>`
//! snapshots, so an edit never has to pause or lock the player.

#[cfg(feature = "dynamic")]
use splice_deps as _;

pub mod config_file;
pub mod format;
pub mod anim;
pub mod clip;
pub mod ease;
pub mod edit;
pub mod history;
pub mod ids;
pub mod layout;
pub mod layout_info;
pub mod layout_matrix;
pub mod marker;
pub mod media;
pub mod package;
pub mod pan;
pub mod project;
pub mod speaker;
pub mod speaker_split;
pub mod time;
pub mod timeline;
pub mod track;
pub mod transition;
pub mod transition_kind;
pub mod shapes;
pub mod geom;
pub mod color;
pub mod fx_kind;
pub mod transition_fx;
pub mod shapes_more;
pub mod shapes_3d;

pub use clip::{Clip, ClipAudio, Transform};
pub use ids::{ClipId, MediaId, TrackId};
pub use layout::ChannelLayout;
pub use layout_info::PRESETS;
pub use pan::SurroundPan;
pub use speaker::{Speaker, SPEAKERS};
pub use layout_matrix::PanMatrix;
pub use media::{MediaInfo, MediaKind};
pub use project::Project;
pub use time::{FrameRate, Timecode, SAMPLE_RATE};
pub use timeline::Timeline;
pub use track::{Track, TrackKind};
pub use anim::{Animation, Key, Param};
pub use ease::{Bezier, Ease};
pub use transition::{Layer, Transition, TransitionKind};
pub use color::{ColorAdjust, Look, LookKind, Toning};
pub use fx_kind::{Fx, FxKind, FxParam};
