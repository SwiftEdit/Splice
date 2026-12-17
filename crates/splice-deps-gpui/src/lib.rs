//! Dynamic builds only: GPUI (gpui, gpui_platform) and the crates only they use, in their
//! own library, so `splice_deps` stays well under Windows' limit of 65,535
//! exported symbols per DLL. Crates shared with the other UI library come
//! from `splice_deps`.

use splice_deps as _;

pub use gpui;
pub use gpui_platform;
