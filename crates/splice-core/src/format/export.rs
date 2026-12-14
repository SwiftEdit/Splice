//! Exported projects: one `.spliceproj2` file (a zip) holding the project
//! file, its library and, by default, its media, to move or archive a
//! project. Opening one unpacks it into a new project folder.
//!
//! Media inside the project folder is always included. Media linked from
//! elsewhere is included when asked for; it goes under `Media/` and the
//! packed library points there, so the unpacked project doesn't need the
//! original files.

use super::{document, free_folder, Error, LIBRARY_FILE, MEDIA_DIR, PROJECT_FILE, TIMELINES_DIR};
use crate::Project;
use std::collections::HashSet;
use std::fs::File;
use std::io::{BufWriter, Read, Write};
use std::path::{Path, PathBuf};
use zip::write::SimpleFileOptions;
use zip::{CompressionMethod, ZipArchive, ZipWriter};

/// File extension of exported projects.
pub const EXTENSION: &str = "spliceproj2";

/// What goes into an exported project besides the project file and library.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Options {
    /// Copy media linked from outside the project folder into the package.
    pub linked_media: bool,
}

impl Default for Options {
    fn default() -> Self {
        Self { linked_media: true }
    }
}

/// An export ready to be written (on any thread).
#[derive(Debug)]
pub struct Export {
    /// `project.ron`, `library.db` and `Timelines/…`: (path in the package, bytes).
    meta: Vec<(String, Vec<u8>)>,
    /// Files to pack: (source, path in the package).
    files: Vec<(PathBuf, String)>,
}

/// Media of `project` that lives outside its folder.
pub fn linked_count(project: &Project) -> usize {
    let Some(folder) = &project.path else { return project.media.len() };
    project.media.iter().filter(|m| !m.path.starts_with(folder)).count()
}

/// Snapshots `project` (as it is in memory) for export.
pub fn prepare(project: &Project, options: Options) -> Result<Export, Error> {
    // Never saved: no folder, every file is linked.
    let folder = project.path.clone();
    let inside = |path: &Path| folder.as_deref().and_then(|f| path.strip_prefix(f).ok()).map(Path::to_path_buf);
    let mut p = project.clone();
    let mut files = Vec::new();
    let mut taken = HashSet::new();
    for m in &mut p.media {
        if let Some(rel) = inside(&m.path) {
            let name = zip_name(&rel);
            taken.insert(name.clone());
            files.push((m.path.clone(), name));
        } else if options.linked_media {
            let file_name = m.path.file_name().map_or_else(|| "media".into(), |n| n.to_string_lossy().into_owned());
            let name = free_name(&format!("{MEDIA_DIR}/{file_name}"), &mut taken);
            files.push((m.path.clone(), name.clone()));
            m.path = PathBuf::from(name);
        }
    }
    // Encode through a scratch folder so paths become relative to it.
    let scratch = std::env::temp_dir().join(format!("splice-export-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&scratch);
    std::fs::create_dir_all(&scratch)?;
    for m in &mut p.media {
        if let Some(rel) = inside(&m.path) {
            m.path = scratch.join(rel);
        } else if m.path.is_relative() {
            // Packed linked media (`Media/…`).
            m.path = scratch.join(&m.path);
        }
    }
    document::write(&p, &scratch)?;
    let mut meta = vec![(PROJECT_FILE.to_string(), std::fs::read(scratch.join(PROJECT_FILE))?), (LIBRARY_FILE.to_string(), std::fs::read(scratch.join(LIBRARY_FILE))?)];
    for e in std::fs::read_dir(scratch.join(TIMELINES_DIR))?.filter_map(Result::ok) {
        meta.push((format!("{TIMELINES_DIR}/{}", e.file_name().to_string_lossy()), std::fs::read(e.path())?));
    }
    let _ = std::fs::remove_dir_all(&scratch);
    Ok(Export { meta, files })
}

/// `wanted`, or `wanted` with " 2", " 3", … before the extension.
fn free_name(wanted: &str, taken: &mut HashSet<String>) -> String {
    let (stem, ext) = match wanted.rfind('.') {
        Some(dot) if dot > wanted.rfind('/').map_or(0, |s| s + 1) => wanted.split_at(dot),
        _ => (wanted, ""),
    };
    let name = (1..=10_000).map(|n| if n == 1 { wanted.to_owned() } else { format!("{stem} {n}{ext}") }).find(|n| !taken.contains(n)).unwrap_or_else(|| wanted.to_owned());
    taken.insert(name.clone());
    name
}

/// A relative path with `/` separators, as zip entries use.
fn zip_name(rel: &Path) -> String {
    rel.components().map(|c| c.as_os_str().to_string_lossy()).collect::<Vec<_>>().join("/")
}

impl Export {
    /// Total size of the media to pack, in bytes.
    pub fn size(&self) -> u64 {
        self.files.iter().filter_map(|(src, _)| std::fs::metadata(src).ok()).map(|m| m.len()).sum()
    }

    /// Writes the package to `dest`, reporting 0.0–1.0. Files that have gone
    /// missing are left out and returned. `cancel` stops it (nothing written).
    pub fn write(self, dest: &Path, progress: &dyn Fn(f32), cancel: &dyn Fn() -> bool) -> Result<Vec<PathBuf>, Error> {
        let part = dest.with_extension(format!("{EXTENSION}.part"));
        match self.write_to(&part, progress, cancel) {
            Ok(missing) => {
                std::fs::rename(&part, dest)?;
                Ok(missing)
            }
            Err(e) => {
                let _ = std::fs::remove_file(&part);
                Err(e)
            }
        }
    }

    fn write_to(&self, path: &Path, progress: &dyn Fn(f32), cancel: &dyn Fn() -> bool) -> Result<Vec<PathBuf>, Error> {
        let err = |e: zip::result::ZipError| Error::Io(std::io::Error::other(e));
        let mut zip = ZipWriter::new(BufWriter::new(File::create(path)?));
        let small = SimpleFileOptions::default().compression_method(CompressionMethod::Deflated);
        // Media is already compressed; storing it is faster and as small.
        let media = SimpleFileOptions::default().compression_method(CompressionMethod::Stored).large_file(true);
        for (name, bytes) in &self.meta {
            zip.start_file(name.as_str(), small).map_err(err)?;
            zip.write_all(bytes)?;
        }
        let total = self.size().max(1);
        let (mut done, mut missing) = (0u64, Vec::new());
        let mut buf = vec![0u8; 1 << 20];
        for (src, name) in &self.files {
            let Ok(mut file) = File::open(src) else {
                missing.push(src.clone());
                continue;
            };
            zip.start_file(name.as_str(), media).map_err(err)?;
            loop {
                if cancel() {
                    return Err(Error::Io(std::io::Error::new(std::io::ErrorKind::Interrupted, "cancelled")));
                }
                let n = file.read(&mut buf)?;
                if n == 0 {
                    break;
                }
                zip.write_all(&buf[..n])?;
                done += n as u64;
                progress((done as f32 / total as f32).min(0.99));
            }
        }
        zip.finish().map_err(err)?.flush()?;
        progress(1.0);
        Ok(missing)
    }
}

/// Unpacks an exported project into a new folder in `parent`, named after
/// the file (" 2", … if taken), and returns that folder.
pub fn unpack(file: &Path, parent: &Path, progress: &dyn Fn(f32)) -> Result<PathBuf, Error> {
    let mut zip = ZipArchive::new(File::open(file)?).map_err(|e| Error::Damaged(e.to_string()))?;
    if zip.by_name(PROJECT_FILE).is_err() {
        return Err(Error::NotAProject);
    }
    let stem = file.file_stem().map_or_else(|| "Project".to_owned(), |s| s.to_string_lossy().into_owned());
    let root = free_folder(parent, &stem);
    let n = zip.len();
    let result = (|| -> Result<(), Error> {
        for i in 0..n {
            let mut entry = zip.by_index(i).map_err(|e| Error::Damaged(e.to_string()))?;
            // Never write outside the new folder.
            let Some(rel) = entry.enclosed_name() else { continue };
            let out = root.join(rel);
            if entry.is_dir() {
                std::fs::create_dir_all(&out)?;
                continue;
            }
            if let Some(dir) = out.parent() {
                std::fs::create_dir_all(dir)?;
            }
            std::io::copy(&mut entry, &mut File::create(&out)?)?;
            progress((i + 1) as f32 / n.max(1) as f32);
        }
        Ok(())
    })();
    if let Err(e) = result {
        let _ = std::fs::remove_dir_all(&root);
        return Err(e);
    }
    Ok(root)
}
