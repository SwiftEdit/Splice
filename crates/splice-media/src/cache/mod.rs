//! A project's `Cache/` folder: work that is slow to redo, kept between
//! sessions. Safe to delete; it is rebuilt when needed.
//!
//! ```text
//! Cache/
//! ├─ cache.db                     index: which source file each entry was made from
//! ├─ Filmstrips/<media>.splicestrip   timeline thumbnails (Splice binary format)
//! ├─ Thumbnails/<media>.png           poster frame (any image viewer)
//! └─ Waveforms/<media>.peaks          waveform peaks (Splice binary format)
//! ```
//!
//! An entry is used only while the source file has the size and change time
//! it had when the entry was made.

mod index;
pub mod peaks;
pub mod strip;

use crate::{Filmstrip, Waveform};
use std::path::{Path, PathBuf};

pub const INDEX_FILE: &str = "cache.db";
pub const FILMSTRIPS_DIR: &str = "Filmstrips";
pub const THUMBNAILS_DIR: &str = "Thumbnails";
pub const WAVEFORMS_DIR: &str = "Waveforms";

/// The `Cache/` folder of one project.
#[derive(Clone, Debug)]
pub struct Cache {
    dir: PathBuf,
}

/// What an entry is.
#[derive(Clone, Copy)]
enum Kind {
    Strip,
    Peaks,
}

impl Kind {
    fn name(self) -> &'static str {
        match self {
            Kind::Strip => "strip",
            Kind::Peaks => "peaks",
        }
    }
}

impl Cache {
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    fn file(&self, kind: Kind, media: u64) -> PathBuf {
        match kind {
            Kind::Strip => self.dir.join(FILMSTRIPS_DIR).join(format!("{media}.{}", strip::EXTENSION)),
            Kind::Peaks => self.dir.join(WAVEFORMS_DIR).join(format!("{media}.{}", peaks::EXTENSION)),
        }
    }

    fn fresh(&self, kind: Kind, media: u64, source: &Path) -> Option<PathBuf> {
        let file = self.file(kind, media);
        (file.is_file() && index::is_fresh(&self.dir, kind.name(), media, source)).then_some(file)
    }

    fn stored(&self, kind: Kind, media: u64, source: &Path, write: impl FnOnce(&Path) -> std::io::Result<()>) {
        let file = self.file(kind, media);
        let ok = file.parent().is_some_and(|d| std::fs::create_dir_all(d).is_ok()) && write(&file).is_ok();
        if ok {
            index::record(&self.dir, kind.name(), media, source);
        } else {
            log::warn!("could not cache {}", file.display());
        }
    }

    /// The filmstrip of `media`, if cached for this version of `source`.
    pub fn filmstrip(&self, media: u64, source: &Path) -> Option<Filmstrip> {
        strip::read(&self.fresh(Kind::Strip, media, source)?).ok()
    }

    /// Caches a filmstrip and writes its poster frame as PNG.
    pub fn store_filmstrip(&self, media: u64, source: &Path, s: &Filmstrip) {
        self.stored(Kind::Strip, media, source, |f| strip::write(f, s));
        if let Some(poster) = s.frames.get(s.frames.len() / 3) {
            let png = self.dir.join(THUMBNAILS_DIR).join(format!("{media}.png"));
            if let Err(e) = strip::write_png(&png, poster) {
                log::warn!("could not write {}: {e}", png.display());
            }
        }
    }

    /// The waveform of `media`, if cached for this version of `source`.
    pub fn waveform(&self, media: u64, source: &Path) -> Option<Waveform> {
        peaks::read(&self.fresh(Kind::Peaks, media, source)?).ok()
    }

    pub fn store_waveform(&self, media: u64, source: &Path, w: &Waveform) {
        self.stored(Kind::Peaks, media, source, |f| peaks::write(f, w));
    }
}

#[cfg(test)]
mod tests;
