//! Dynamic builds only (`--features splice/dynamic`, see
//! `scripts/build-dynamic.sh`): the third-party crates the Splice libraries
//! share, in one library. Rust dylibs cannot share a crate that each of them
//! links statically, so every Splice library depends on this one and takes
//! its third-party code from here.
//!
//! egui and GPUI have their own libraries (`splice_deps_egui`,
//! `splice_deps_gpui`) so no single DLL comes near Windows' limit of 65,535
//! exported symbols. Crates that both of them use are linked here instead.
//! SQLite is left out on purpose: it lives in `splice_db` alone; zstd/xxhash
//! in `d89_formats`.

pub use arc_swap;
pub use cpal;
pub use dirs;
pub use env_logger;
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

// Shared by egui and GPUI (see Cargo.toml).
pub use accesskit;
pub use euclid;
pub use profiling;
pub use thiserror;
pub use pin_project_lite;
pub use rustc_hash;
pub use web_time;

#[cfg(target_os = "linux")]
pub use {polling, slab, tracing, tracing_core};

#[cfg(windows)]
pub use {static_assertions, windows_targets};

#[cfg(all(windows, target_env = "msvc", target_arch = "x86_64"))]
pub use windows_x86_64_msvc;

#[cfg(target_os = "macos")]
pub use {
    block2, core_foundation_sys, dispatch, foreign_types, foreign_types_shared, objc_sys, objc2, objc2_app_kit,
    objc2_core_data, objc2_core_image, objc2_foundation, objc2_metal, objc2_quartz_core,
};
