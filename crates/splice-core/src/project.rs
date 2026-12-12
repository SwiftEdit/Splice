use crate::ids::bump_ids;
use crate::{MediaId, MediaInfo, Timeline};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};


pub const PROJECT_EXTENSION: &str = "splice";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Project {
    pub name: String,
    pub timeline: Timeline,
    pub media: Vec<MediaInfo>,
    #[serde(default)]
    pub bins: Vec<String>,
    #[serde(skip)]
    pub path: Option<PathBuf>,
}

impl Project {
    pub fn new(name: impl Into<String>, timeline: Timeline) -> Self {
        let bins = ["Master", "Footage", "Audio", "Graphics"].map(String::from).to_vec();
        Self { name: name.into(), timeline, media: Vec::new(), bins, path: None }
    }

    pub fn media(&self, id: MediaId) -> Option<&MediaInfo> {
        self.media.iter().find(|m| m.id == id)
    }

    pub fn save(&self, path: &Path) -> std::io::Result<()> {
        let dir = path.parent().unwrap_or(Path::new("."));
        let json = serde_json::to_string_pretty(&crate::package::to_stored(self, dir))?;
        std::fs::write(path, json)
    }

    pub fn load(path: &Path) -> std::io::Result<Self> {
        let text = std::fs::read_to_string(path)?;
        let mut p: Project = serde_json::from_str(&text)?;
        p.path = Some(path.to_path_buf());
        crate::package::resolve_loaded(&mut p, path.parent().unwrap_or(Path::new(".")));
        let max = p
            .media
            .iter()
            .map(|m| m.id.0)
            .chain(p.timeline.clips.iter().flat_map(|c| [c.id.0, c.link.unwrap_or(0)]))
            .chain(p.timeline.tracks.iter().map(|t| t.id.0))
            .max()
            .unwrap_or(0);
        bump_ids(max);
        Ok(p)
    }
}
