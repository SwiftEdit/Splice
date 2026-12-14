use crate::{MediaId, MediaInfo, Timeline};
use serde::{Deserialize, Serialize};
use std::path::{Path, PathBuf};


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

    /// Saves as a project folder (Splice Project Format v2) at `folder`.
    pub fn save(&mut self, folder: &Path) -> Result<(), crate::format::Error> {
        crate::format::save(self, folder)
    }

    /// Reads a project folder, its `project.ron` or a format 1 `.splice`
    /// file, without changing anything on disk.
    pub fn load(path: &Path) -> Result<Self, crate::format::Error> {
        crate::format::load(path)
    }
}
