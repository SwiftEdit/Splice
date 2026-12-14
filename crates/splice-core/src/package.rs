//! Media paths on disk: relative paths for media inside the project folder
//! (so a project folder can be moved to another computer) and the copy plan
//! for "Save Project with Media".

use crate::Project;
use std::collections::HashSet;
use std::path::{Path, PathBuf};

/// Folder inside a packaged project that holds the copied media.
pub const MEDIA_DIR: &str = "Media";

/// Media paths as stored in the file: relative when inside `dir`.
pub fn to_stored(project: &Project, dir: &Path) -> Project {
    let mut p = project.clone();
    for m in &mut p.media {
        if let Ok(rel) = m.path.strip_prefix(dir) {
            // `/` on every system, so the folder can move between them.
            m.path = rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/").into();
        }
    }
    p
}

/// Resolves stored paths after loading: relative paths against `dir`, and
/// missing files against `dir/Media/<file name>` (project moved without
/// keeping the original absolute paths).
pub fn resolve_loaded(project: &mut Project, dir: &Path) {
    for m in &mut project.media {
        if m.path.is_relative() {
            m.path = dir.join(&m.path);
        }
        if !m.path.exists() {
            if let Some(name) = m.path.file_name() {
                let local = dir.join(MEDIA_DIR).join(name);
                if local.exists() {
                    m.path = local;
                }
            }
        }
    }
}

/// One file to copy.
#[derive(Clone, Debug)]
pub struct CopyItem {
    pub from: PathBuf,
    pub to: PathBuf,
    pub bytes: u64,
}

/// Copy plan for packaging `project` into `folder` (the new project folder).
/// Files with the same name get a numeric suffix. Missing files are skipped
/// and returned separately.
pub fn plan(project: &Project, folder: &Path) -> (Vec<CopyItem>, Vec<PathBuf>) {
    let media_dir = folder.join(MEDIA_DIR);
    let mut used = HashSet::new();
    let mut items = Vec::new();
    let mut missing = Vec::new();
    let mut seen = HashSet::new();
    for m in &project.media {
        if !seen.insert(m.path.clone()) {
            continue;
        }
        let Ok(meta) = std::fs::metadata(&m.path) else {
            missing.push(m.path.clone());
            continue;
        };
        let name = unique_name(&m.path, &mut used);
        items.push(CopyItem { from: m.path.clone(), to: media_dir.join(name), bytes: meta.len() });
    }
    (items, missing)
}

fn unique_name(path: &Path, used: &mut HashSet<String>) -> String {
    let stem = path.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_else(|| "media".into());
    let ext = path.extension().map(|e| format!(".{}", e.to_string_lossy())).unwrap_or_default();
    let mut name = format!("{stem}{ext}");
    let mut n = 2;
    while !used.insert(name.to_lowercase()) {
        name = format!("{stem} {n}{ext}");
        n += 1;
    }
    name
}

/// Picks a project folder name inside `parent` that does not exist yet.
pub fn new_folder(parent: &Path, name: &str) -> PathBuf {
    let clean: String = name.chars().map(|c| if r#"\/:*?"<>|"#.contains(c) { '_' } else { c }).collect();
    let clean = if clean.trim().is_empty() { "Project".to_string() } else { clean.trim().to_string() };
    let mut dir = parent.join(&clean);
    let mut n = 2;
    while dir.exists() {
        dir = parent.join(format!("{clean} {n}"));
        n += 1;
    }
    dir
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::{FrameRate, Timeline};

    #[test]
    fn relative_paths_round_trip() {
        let tmp = std::env::temp_dir().join(format!("splice-pkg-{}", std::process::id()));
        std::fs::create_dir_all(tmp.join(MEDIA_DIR)).unwrap();
        let clip = tmp.join(MEDIA_DIR).join("a.wav");
        std::fs::write(&clip, b"x").unwrap();
        let mut p = Project::new("P", Timeline::new("T", FrameRate::FPS_25, 1920, 1080, crate::ChannelLayout::Stereo));
        p.media.push(crate::MediaInfo {
            id: crate::MediaId(1),
            path: clip.clone(),
            name: "a".into(),
            kind: crate::MediaKind::Audio,
            duration: 1.0,
            width: 0,
            height: 0,
            fps: None,
            audio_channels: 2,
            video_codec: String::new(),
            audio_codec: "pcm".into(),
            file_size: 1,
            bin: "Master".into(),
        });
        p.save(&tmp).unwrap();
        assert!(std::fs::read_to_string(tmp.join(crate::format::LIBRARY_FILE)).unwrap().contains("\"Media"));
        let loaded = Project::load(&tmp).unwrap();
        assert_eq!(loaded.media[0].path, clip);
        let (items, missing) = plan(&loaded, &tmp.join("copy"));
        assert_eq!(items.len(), 1);
        assert!(missing.is_empty());
        assert!(items[0].to.ends_with("Media/a.wav"));
        std::fs::remove_dir_all(&tmp).ok();
    }
}
