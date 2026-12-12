//! Installer payload: either appended to the setup executable itself
//! (single-file installer made by `splice-pack`) or a `payload/` folder
//! next to it.
//!
//! Appended layout: `[file bytes…][index JSON][index_len u64][MAGIC 16 B]`.

use serde::{Deserialize, Serialize};
use std::fs::File;
use std::io::{Read, Seek, SeekFrom};
use std::path::PathBuf;

pub const MAGIC: &[u8; 16] = b"SPLICE-PAYLOAD-1";

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct Entry {
    /// Path relative to the install folder, `/`-separated.
    pub rel: String,
    pub size: u64,
    /// Byte offset inside the setup executable (embedded payloads only).
    pub offset: u64,
    pub exec: bool,
}

pub enum Source {
    Embedded(PathBuf),
    Folder(PathBuf),
}

pub struct Payload {
    pub source: Source,
    pub entries: Vec<Entry>,
}

impl Payload {
    /// Finds the payload: embedded first, then `payload/` beside the exe
    /// (or `SPLICE_PAYLOAD_DIR`).
    pub fn locate() -> Option<Self> {
        let exe = std::env::current_exe().ok()?;
        if let Some(entries) = read_embedded(&exe) {
            return Some(Self { source: Source::Embedded(exe), entries });
        }
        let dir = std::env::var_os("SPLICE_PAYLOAD_DIR").map(PathBuf::from).unwrap_or_else(|| exe.with_file_name("payload"));
        let entries = crate::walk::files(&dir)?;
        Some(Self { source: Source::Folder(dir), entries })
    }

    pub fn open(&self, e: &Entry) -> std::io::Result<Box<dyn Read>> {
        match &self.source {
            Source::Embedded(exe) => {
                let mut f = File::open(exe)?;
                f.seek(SeekFrom::Start(e.offset))?;
                Ok(Box::new(f.take(e.size)))
            }
            Source::Folder(dir) => Ok(Box::new(File::open(dir.join(&e.rel))?)),
        }
    }

    pub fn size_of(&self, filter: impl Fn(&Entry) -> bool) -> u64 {
        self.entries.iter().filter(|e| filter(e)).map(|e| e.size).sum()
    }

    pub fn has(&self, prefix: &str) -> bool {
        self.entries.iter().any(|e| e.rel.starts_with(prefix))
    }
}

fn read_embedded(exe: &std::path::Path) -> Option<Vec<Entry>> {
    let mut f = File::open(exe).ok()?;
    let len = f.metadata().ok()?.len();
    if len < 24 {
        return None;
    }
    f.seek(SeekFrom::End(-24)).ok()?;
    let mut tail = [0u8; 24];
    f.read_exact(&mut tail).ok()?;
    if &tail[8..] != MAGIC {
        return None;
    }
    let index_len = u64::from_le_bytes(tail[..8].try_into().ok()?);
    f.seek(SeekFrom::End(-24 - index_len as i64)).ok()?;
    let mut json = vec![0u8; index_len as usize];
    f.read_exact(&mut json).ok()?;
    serde_json::from_slice(&json).ok()
}
