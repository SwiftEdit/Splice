//! Look & feel shared by the Splice editor and the Splice installer.

#[cfg(feature = "dynamic")]
use splice_deps as _;
#[cfg(feature = "dynamic")]
use splice_deps_egui as _;
#[cfg(feature = "dynamic")]
use splice_deps_gpui as _;

pub mod brand;
pub mod fonts;
pub mod gp;
pub mod icons;
pub mod theme;
pub mod tunnel;
pub mod widgets;
pub mod window;

/// Installs fonts and the dark theme. Call once at start-up.
pub fn setup(ctx: &egui::Context) {
    fonts::install(ctx);
    theme::apply(ctx);
}
