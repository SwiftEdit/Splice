//! Fonts for GPUI: Instrument Sans for UI text, Red Hat Mono for timecodes,
//! Tabler icons as fallback in every family (icons mix into any label).

use gpui::{font, App, Font, FontFallbacks, FontWeight};
use std::borrow::Cow;

const UI_REGULAR: &[u8] = include_bytes!("../../../../assets/fonts/InstrumentSans-Regular.ttf");
const UI_SEMIBOLD: &[u8] = include_bytes!("../../../../assets/fonts/InstrumentSans-SemiBold.ttf");
const MONO: &[u8] = include_bytes!("../../../../assets/fonts/RedHatMono-Medium.ttf");
const ICONS: &[u8] = include_bytes!("../../../../assets/fonts/TablerIcons-Subset.ttf");

pub const UI: &str = "Instrument Sans";
pub const MONO_FAMILY: &str = "Red Hat Mono";
pub const ICON_FAMILY: &str = "tabler-icons";

/// Registers the bundled fonts. Call once at start-up.
pub fn install(cx: &mut App) {
    let fonts = [UI_REGULAR, UI_SEMIBOLD, MONO, ICONS].map(Cow::Borrowed).to_vec();
    if let Err(e) = cx.text_system().add_fonts(fonts) {
        log::warn!("could not load fonts: {e}");
    }
}

fn with_icons(mut f: Font) -> Font {
    f.fallbacks = Some(FontFallbacks::from_fonts(vec![ICON_FAMILY.to_string()]));
    f
}

/// A font and its size, like egui's `FontId`.
#[derive(Clone, Debug)]
pub struct FontId {
    pub font: Font,
    pub size: f32,
    /// Row height as a multiple of `size` (ascent − descent of the font, as egui lays out rows).
    pub row: f32,
}

impl FontId {
    /// Height of one row of text.
    pub fn row_height(&self) -> f32 {
        self.size * self.row
    }
}

pub fn regular(size: f32) -> FontId {
    FontId { font: with_icons(font(UI)), size, row: 1.22 }
}

pub fn semibold(size: f32) -> FontId {
    let mut f = with_icons(font(UI));
    f.weight = FontWeight::SEMIBOLD;
    FontId { font: f, size, row: 1.22 }
}

pub fn mono(size: f32) -> FontId {
    let mut f = with_icons(font(MONO_FAMILY));
    f.weight = FontWeight::MEDIUM;
    FontId { font: f, size, row: 1.323 }
}

/// Text styles of the egui theme (Small, Body, Button, Heading, Monospace).
pub fn small() -> FontId {
    regular(10.5)
}
pub fn body() -> FontId {
    regular(12.5)
}
pub fn heading() -> FontId {
    semibold(15.0)
}
pub fn monospace() -> FontId {
    mono(12.0)
}
