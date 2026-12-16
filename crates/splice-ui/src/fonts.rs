use egui::{FontData, FontDefinitions, FontFamily, FontId, TextStyle};
use std::sync::Arc;

use splice_assets::{require, ICONS, MONO, UI_REGULAR, UI_SEMIBOLD};

/// Name of the semibold family (`FontFamily::Name`).
pub const SEMIBOLD: &str = "semibold";

pub fn semibold(size: f32) -> FontId {
    FontId::new(size, FontFamily::Name(SEMIBOLD.into()))
}

pub fn regular(size: f32) -> FontId {
    FontId::proportional(size)
}

pub fn mono(size: f32) -> FontId {
    FontId::monospace(size)
}

/// Instrument Sans for UI text, Red Hat Mono for timecodes, Tabler icons as
/// fallback glyphs in every family (so icons can be mixed into any label).
pub fn install(ctx: &egui::Context) {
    let mut defs = FontDefinitions::default();
    let mut add = |name: &str, bytes: &'static [u8]| {
        defs.font_data.insert(name.into(), Arc::new(FontData::from_static(bytes)));
    };
    add("instrument", require(UI_REGULAR));
    add("instrument-semibold", require(UI_SEMIBOLD));
    add("redhat-mono", require(MONO));
    add("tabler", require(ICONS));

    let fallbacks: Vec<String> = defs.families.get(&FontFamily::Proportional).cloned().unwrap_or_default();
    let family = |first: &str| {
        let mut v = vec![first.to_string(), "tabler".to_string()];
        v.extend(fallbacks.iter().cloned());
        v
    };
    defs.families.insert(FontFamily::Proportional, family("instrument"));
    defs.families.insert(FontFamily::Monospace, family("redhat-mono"));
    defs.families.insert(FontFamily::Name(SEMIBOLD.into()), family("instrument-semibold"));
    ctx.set_fonts(defs);

    ctx.global_style_mut(|style| {
        style.text_styles = [
            (TextStyle::Small, regular(10.5)),
            (TextStyle::Body, regular(12.5)),
            (TextStyle::Button, regular(12.5)),
            (TextStyle::Heading, semibold(15.0)),
            (TextStyle::Monospace, mono(12.0)),
        ]
        .into();
    });
}
