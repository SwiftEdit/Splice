//! Built-in assets (fonts, logo) from `base.d89pak`, the `.d89pak` archive
//! next to the executable. Logical paths are the paths below `assets/`,
//! e.g. `fonts/InstrumentSans-Regular.ttf`.
//!
//! Lookup, first hit wins:
//! 1. a pak mounted with [`mount_bytes`] (the installer, from its payload);
//! 2. `SPLICE_ASSETS` (path to a `.d89pak`), else `<exe dir>/base.d89pak`;
//! 3. the loose `assets/` folder of the source tree (`cargo run`).
//!
//! Cook the pak with `cargo run -p splice-assets --bin splice-cook`.

#[cfg(feature = "dynamic")]
use splice_deps as _;

use d89_formats::pak::PakReader;
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::{Mutex, OnceLock};

/// File name of the pak next to the executable.
pub const PAK_NAME: &str = "base.d89pak";

pub const UI_REGULAR: &str = "fonts/InstrumentSans-Regular.ttf";
pub const UI_SEMIBOLD: &str = "fonts/InstrumentSans-SemiBold.ttf";
pub const MONO: &str = "fonts/RedHatMono-Medium.ttf";
pub const ICONS: &str = "fonts/TablerIcons-Subset.ttf";
pub const LOGO_SVG: &str = "brand/splice-logo.svg";

/// The `assets/` folder of the source tree (dev builds, cooking).
pub fn source_dir() -> PathBuf {
    PathBuf::from(concat!(env!("CARGO_MANIFEST_DIR"), "/../../assets"))
}

static MOUNTED: OnceLock<PakReader> = OnceLock::new();

/// Uses a pak held in memory (single layout). Call before the first [`get`].
pub fn mount_bytes(data: Vec<u8>) -> Result<(), String> {
    let pak = PakReader::from_bytes(PAK_NAME, data).map_err(|e| e.to_string())?;
    MOUNTED.set(pak).map_err(|_| "assets already mounted".to_string())
}

fn disk_pak() -> Option<&'static PakReader> {
    static PAK: OnceLock<Option<PakReader>> = OnceLock::new();
    PAK.get_or_init(|| {
        let path = std::env::var_os("SPLICE_ASSETS")
            .map(PathBuf::from)
            .or_else(|| Some(std::env::current_exe().ok()?.with_file_name(PAK_NAME)))?;
        if !path.is_file() {
            return None;
        }
        PakReader::open(&path).map_err(|e| log::error!("{}: {e}", path.display())).ok()
    })
    .as_ref()
}

fn load(path: &str) -> Option<Vec<u8>> {
    if let Some(pak) = MOUNTED.get().or_else(disk_pak) {
        return pak.read(path).map_err(|e| log::error!("{PAK_NAME}: {e}")).ok();
    }
    std::fs::read(source_dir().join(path)).ok()
}

/// The bytes of a built-in asset, loaded once and kept for the whole run.
pub fn get(path: &str) -> Option<&'static [u8]> {
    static CACHE: OnceLock<Mutex<HashMap<String, &'static [u8]>>> = OnceLock::new();
    let mut cache = CACHE.get_or_init(Default::default).lock().unwrap_or_else(|e| e.into_inner());
    if let Some(b) = cache.get(path) {
        return Some(b);
    }
    let bytes: &'static [u8] = Box::leak(load(path)?.into_boxed_slice());
    cache.insert(path.to_string(), bytes);
    Some(bytes)
}

/// Like [`get`], but a missing asset is a broken install: stop with a clear message.
pub fn require(path: &str) -> &'static [u8] {
    get(path).unwrap_or_else(|| panic!("built-in asset {path} missing: {PAK_NAME} not found next to the executable or damaged"))
}

#[cfg(test)]
mod tests {
    #[test]
    fn loose_assets_in_dev() {
        assert!(super::require(super::LOGO_SVG).starts_with(b"<svg") || super::require(super::LOGO_SVG).starts_with(b"<?xml"));
        assert!(super::get("nope/missing.bin").is_none());
    }
}
