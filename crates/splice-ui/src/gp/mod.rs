//! The Splice look for GPUI: same palette, fonts, widgets and window chrome
//! as the egui modules of this crate.

pub mod brand;
pub mod fonts;
pub mod paint;
pub mod theme;
pub mod widgets;
pub mod window;

pub use egui::emath::{pos2, vec2, Align2, Pos2, Rect, Vec2};

/// Installs fonts. Call once at start-up.
pub fn setup(cx: &mut gpui::App) {
    fonts::install(cx);
}
