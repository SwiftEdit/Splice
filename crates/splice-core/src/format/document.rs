//! `project.ron` and `library.ron` of format 2.

use super::{ticks, write_atomic, Error, FORMAT_VERSION, LIBRARY_FILE, PROJECT_FILE};
use crate::ids::bump_ids;
use crate::{MediaInfo, Project, Timeline};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// `project.ron`. Times in the timeline are ticks (`ticks::TICKS_PER_SECOND`).
#[derive(Serialize, Deserialize)]
struct ProjectFile {
    version: u32,
    /// Splice version that wrote the file (information only).
    #[serde(default)]
    app: String,
    name: String,
    timeline: Timeline,
}

/// `library.ron`: media paths are relative when inside the project folder.
#[derive(Serialize, Deserialize, Default)]
struct LibraryFile {
    #[serde(default)]
    bins: Vec<String>,
    #[serde(default)]
    media: Vec<MediaInfo>,
}

/// Only the version, read first so newer files are refused cleanly.
#[derive(Deserialize)]
struct Version {
    version: u32,
}

fn pretty<T: Serialize>(value: &T) -> Result<String, Error> {
    crate::config_file::to_string(value).map_err(Error::Io)
}

pub fn write(project: &Project, folder: &Path) -> Result<(), Error> {
    let stored = crate::package::to_stored(project, folder);
    let doc = ProjectFile { version: FORMAT_VERSION, app: env!("CARGO_PKG_VERSION").into(), name: project.name.clone(), timeline: ticks::to_ticks(&project.timeline) };
    let lib = LibraryFile { bins: stored.bins, media: stored.media };
    write_atomic(&folder.join(LIBRARY_FILE), &pretty(&lib)?)?;
    write_atomic(&folder.join(PROJECT_FILE), &pretty(&doc)?)?;
    Ok(())
}

/// Reads the project folder `folder`.
pub fn read(folder: &Path) -> Result<Project, Error> {
    let text = std::fs::read_to_string(folder.join(PROJECT_FILE))?;
    decode(&text, std::fs::read_to_string(folder.join(LIBRARY_FILE)).ok().as_deref(), folder)
}

/// Builds the project from the two files' text (`library` missing: empty).
pub fn decode(project: &str, library: Option<&str>, folder: &Path) -> Result<Project, Error> {
    let damaged = |e: ron::error::SpannedError| Error::Damaged(e.to_string());
    let v: Version = ron::from_str(project).map_err(damaged)?;
    if v.version > FORMAT_VERSION {
        return Err(Error::TooNew(v.version));
    }
    let doc: ProjectFile = ron::from_str(project).map_err(damaged)?;
    let lib: LibraryFile = match library {
        Some(t) => ron::from_str(t).map_err(damaged)?,
        None => LibraryFile::default(),
    };
    let mut p = Project { name: doc.name, timeline: ticks::to_frames(doc.timeline), media: lib.media, bins: lib.bins, path: Some(folder.to_path_buf()) };
    if p.bins.is_empty() {
        p.bins = Project::new("", Timeline::new("", crate::FrameRate::FPS_25, 1, 1, crate::ChannelLayout::Stereo)).bins;
    }
    crate::package::resolve_loaded(&mut p, folder);
    bump_ids(max_id(&p));
    Ok(p)
}

pub(super) fn max_id(p: &Project) -> u64 {
    p.media
        .iter()
        .map(|m| m.id.0)
        .chain(p.timeline.clips.iter().flat_map(|c| [c.id.0, c.link.unwrap_or(0)]))
        .chain(p.timeline.tracks.iter().map(|t| t.id.0))
        .max()
        .unwrap_or(0)
}
