//! Compact layout chooser for popups and context menus.

use super::store::user_layouts;
use splice_core::{ChannelLayout, PRESETS};
use splice_ui::icons;

pub enum Pick {
    Layout(ChannelLayout),
    /// Open the speaker layout designer.
    Custom,
}

/// Quick presets, all presets, the user's own layouts and "Custom…".
pub fn menu(ui: &mut egui::Ui, current: Option<ChannelLayout>) -> Option<Pick> {
    let mut pick = None;
    let mut item = |ui: &mut egui::Ui, l: ChannelLayout, name: &str| {
        if ui.radio(current == Some(l), format!("{name}  ·  {}", l.badge())).clicked() {
            pick = Some(Pick::Layout(l));
            ui.close();
        }
    };
    for (name, l) in PRESETS.iter().filter(|p| ChannelLayout::ALL.contains(&p.1)) {
        item(ui, *l, name);
    }
    ui.menu_button(format!("{}  More presets", icons::SPEAKERPHONE), |ui| {
        for (name, l) in PRESETS.iter().filter(|p| !ChannelLayout::ALL.contains(&p.1)) {
            item(ui, *l, name);
        }
    });
    let own = user_layouts();
    if !own.is_empty() {
        ui.separator();
        ui.label(egui::RichText::new("MY LAYOUTS").small().color(splice_ui::theme::TEXT_FAINT));
        for u in own {
            item(ui, u.layout, &u.name);
        }
    }
    ui.separator();
    if ui.button(format!("{}  Custom speaker layout…", icons::ADJUSTMENTS)).clicked() {
        pick = Some(Pick::Custom);
        ui.close();
    }
    pick
}
