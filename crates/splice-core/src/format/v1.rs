//! Format 1: the whole project in one `.splice` JSON file, times in timeline
//! frames, media paths relative to the file's folder when inside it.

use super::Error;
use crate::ids::bump_ids;
use crate::Project;
use std::path::Path;

pub fn read(path: &Path) -> Result<Project, Error> {
    let text = std::fs::read_to_string(path)?;
    let mut p: Project = serde_json::from_str(&text).map_err(|e| Error::Damaged(e.to_string()))?;
    // Absolute paths from here on; saving as format 2 makes them relative
    // to the new folder where they are inside it.
    crate::package::resolve_loaded(&mut p, path.parent().unwrap_or(Path::new(".")));
    p.path = None;
    bump_ids(super::document::max_id(&p));
    Ok(p)
}
