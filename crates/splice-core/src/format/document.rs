//! `project.ron`, `Timelines/*.ron` and the library of format 2.

use super::library::{self, Library};
use super::marks;
use super::{ticks, write_atomic, Error, FORMAT_VERSION, PROJECT_FILE, TIMELINES_DIR};
use crate::ids::bump_ids;
use crate::{Project, Timeline};
use serde::{Deserialize, Serialize};
use std::path::Path;

/// `project.ron`: name, version and the timeline files. Recovery copies
/// (`Backups/`) use the same layout with the timeline inline.
#[derive(Serialize, Deserialize)]
struct ProjectFile {
    version: u32,
    /// Splice version that wrote the file (information only).
    #[serde(default)]
    app: String,
    name: String,
    /// Timeline files, relative to `Timelines/`; the first one is open.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    timelines: Vec<String>,
    /// The timeline itself (recovery copies and early format 2 folders).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    timeline: Option<Timeline>,
    /// Its markers as `.splicemarks` text (recovery copies).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    marks: Option<String>,
}

/// `Timelines/<id>.ron`. Times are ticks (`ticks::TICKS_PER_SECOND`).
#[derive(Serialize, Deserialize)]
struct TimelineFile {
    version: u32,
    timeline: Timeline,
}

/// Only the version, read first so newer files are refused cleanly.
#[derive(Deserialize)]
struct Version {
    version: u32,
}

fn pretty<T: Serialize>(value: &T) -> Result<String, Error> {
    crate::config_file::to_string(value).map_err(Error::Io)
}

/// The file of the (only) timeline.
const MAIN_TIMELINE: &str = "1.ron";

/// `1.ron` → `1.splicemarks`.
fn marks_file(timeline_file: &str) -> String {
    format!("{}.{}", timeline_file.trim_end_matches(".ron"), marks::EXTENSION)
}

/// Writes the whole project folder: library, timeline, then `project.ron`.
pub fn write(project: &Project, folder: &Path) -> Result<(), Error> {
    write_library(project, folder)?;
    std::fs::create_dir_all(folder.join(TIMELINES_DIR))?;
    let tl = TimelineFile { version: FORMAT_VERSION, timeline: ticks::to_ticks(&project.timeline) };
    write_atomic(&folder.join(TIMELINES_DIR).join(MAIN_TIMELINE), &pretty(&tl)?)?;
    let marks = folder.join(TIMELINES_DIR).join(marks_file(MAIN_TIMELINE));
    if project.timeline.markers.is_empty() {
        let _ = std::fs::remove_file(&marks);
    } else {
        write_atomic(&marks, &marks::encode(&project.timeline.markers, project.timeline.rate))?;
    }
    let doc = ProjectFile { version: FORMAT_VERSION, app: env!("CARGO_PKG_VERSION").into(), name: project.name.clone(), timelines: vec![MAIN_TIMELINE.into()], timeline: None, marks: None };
    write_atomic(&folder.join(PROJECT_FILE), &pretty(&doc)?)?;
    Ok(())
}

/// Writes only `library.db` (imports are kept even before a Save).
pub fn write_library(project: &Project, folder: &Path) -> Result<(), Error> {
    let stored = crate::package::to_stored(project, folder);
    library::write(folder, &Library { bins: stored.bins, media: stored.media })
}

/// A recovery copy: `project.ron` with the timeline inline.
pub fn snapshot(project: &Project) -> Result<String, Error> {
    pretty(&ProjectFile { version: FORMAT_VERSION, app: env!("CARGO_PKG_VERSION").into(), name: project.name.clone(), timelines: Vec::new(), timeline: Some(ticks::to_ticks(&project.timeline)), marks: Some(marks::encode(&project.timeline.markers, project.timeline.rate)) })
}

/// Reads the project folder `folder`.
pub fn read(folder: &Path) -> Result<Project, Error> {
    let text = std::fs::read_to_string(folder.join(PROJECT_FILE))?;
    decode(&text, folder)
}

/// Builds the project from `project.ron` text (or a recovery copy) and the
/// rest of `folder`.
pub fn decode(project: &str, folder: &Path) -> Result<Project, Error> {
    let damaged = |what: &str, e: ron::error::SpannedError| Error::Damaged(format!("{what}: {e}"));
    let v: Version = ron::from_str(project).map_err(|e| damaged(PROJECT_FILE, e))?;
    if v.version > FORMAT_VERSION {
        return Err(Error::TooNew(v.version));
    }
    // `timeline: (…)` without `Some`: early format 2 folders wrote it so.
    let opts = ron::Options::default().with_default_extension(ron::extensions::Extensions::IMPLICIT_SOME);
    let doc: ProjectFile = opts.from_str(project).map_err(|e| damaged(PROJECT_FILE, e))?;
    let mut marks_text = doc.marks;
    let timeline = match (doc.timeline, doc.timelines.first()) {
        (Some(t), _) => t,
        (None, Some(file)) => {
            let rel = format!("{TIMELINES_DIR}/{file}");
            let text = std::fs::read_to_string(folder.join(&rel))?;
            let v: Version = ron::from_str(&text).map_err(|e| damaged(&rel, e))?;
            if v.version > FORMAT_VERSION {
                return Err(Error::TooNew(v.version));
            }
            if marks_text.is_none() {
                marks_text = std::fs::read_to_string(folder.join(TIMELINES_DIR).join(marks_file(file))).ok();
            }
            ron::from_str::<TimelineFile>(&text).map_err(|e| damaged(&rel, e))?.timeline
        }
        (None, None) => return Err(Error::Damaged(format!("{PROJECT_FILE} names no timeline"))),
    };
    let mut timeline = timeline;
    if let Some(t) = marks_text {
        timeline.markers = marks::decode(&t).map_err(|e| Error::Damaged(format!("markers: {e}")))?;
    }
    let lib = library::read(folder)?;
    let mut p = Project { name: doc.name, timeline: ticks::to_frames(timeline), media: lib.media, bins: lib.bins, path: Some(folder.to_path_buf()) };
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
