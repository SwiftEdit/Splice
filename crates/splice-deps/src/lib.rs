//! Dynamic builds only (`--features splice/dynamic`, see
//! `scripts/build-dynamic.sh`): links every third-party crate the Splice
//! libraries use into this one library. Rust dylibs cannot share a crate
//! that each of them links statically, so every Splice library depends on
//! this one and takes its third-party code from here. SQLite is left out on
//! purpose: it lives in `splice_db` alone; zstd/xxhash in `d89_formats`.

pub use arc_swap;
pub use cpal;
pub use dirs;
pub use eframe;
pub use egui;
pub use env_logger;
pub use gpui;
pub use gpui_platform;
pub use image;
pub use log;
pub use parking_lot;
pub use png;
pub use resvg;
pub use rfd;
pub use ron;
pub use serde;
pub use serde_json;
pub use sysinfo;
pub use unicode_segmentation;
pub use uuid;
pub use zip;
