//! # d89_formats (pak only)
//!
//! The `.d89pak` archive format from gmrze's Divided '89
//! (`crates/d89_formats`), used for Splice's built-in assets. `pak.rs`,
//! `bin.rs` and `path.rs` are copied from there; the only change is
//! [`pak::PakReader::from_bytes`] (a pak held in memory, used by the
//! installer). Keep the files in step with the original.

#[cfg(feature = "dynamic")]
use splice_deps as _;

pub mod bin;
pub mod pak;
pub mod path;

/// Errors produced by the format readers and writers.
#[derive(Debug, thiserror::Error)]
pub enum FormatError {
    #[error("i/o error: {0}")]
    Io(#[from] std::io::Error),
    #[error("bad magic in {what}: expected {expected:?}")]
    BadMagic { what: &'static str, expected: &'static [u8] },
    #[error("unsupported {what} version {found} (max supported {supported})")]
    UnsupportedVersion { what: &'static str, found: u32, supported: u32 },
    #[error("corrupt data in {what}: {detail}")]
    Corrupt { what: &'static str, detail: String },
}

impl FormatError {
    pub(crate) fn corrupt(what: &'static str, detail: impl Into<String>) -> Self {
        Self::Corrupt { what, detail: detail.into() }
    }
}

impl From<FormatError> for std::io::Error {
    fn from(e: FormatError) -> Self {
        match e {
            FormatError::Io(io) => io,
            other => std::io::Error::new(std::io::ErrorKind::InvalidData, other.to_string()),
        }
    }
}

pub type Result<T, E = FormatError> = std::result::Result<T, E>;
