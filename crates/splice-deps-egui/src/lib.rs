//! Dynamic builds only: egui and eframe and the crates only they use, in their
//! own library, so `splice_deps` stays well under Windows' limit of 65,535
//! exported symbols per DLL. Crates shared with the other UI library come
//! from `splice_deps`.

use splice_deps as _;

pub use egui;
pub use eframe;
