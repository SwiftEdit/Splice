//! Keyboard page: every shortcut Splice understands (see `shortcuts.rs`).

use egui::{RichText, Ui};
use splice_ui::{fonts, theme};

const CMD: &str = if cfg!(target_os = "macos") { "Cmd" } else { "Ctrl" };

pub fn groups() -> Vec<(&'static str, Vec<(String, &'static str)>)> {
    let c = |k: &str| format!("{CMD}+{k}");
    vec![
        (
            "PLAYBACK",
            vec![
                ("Space".into(), "Play / pause"),
                ("J / K / L".into(), "Play backwards / stop / play forwards (press again for faster)"),
                ("Left / Right".into(), "One frame back / forward"),
                ("Shift+Left / Right".into(), "One second back / forward"),
                ("Up / Down".into(), "Previous / next cut"),
                ("Home / End".into(), "Start / end of the timeline"),
            ],
        ),
        (
            "EDITING",
            vec![
                ("A".into(), "Select tool"),
                ("B".into(), "Blade tool"),
                ("N".into(), "Snapping on / off"),
                ("M".into(), "Add or remove a marker at the playhead"),
                (c("B"), "Split at the playhead"),
                ("Delete".into(), "Delete selected clips"),
                ("Shift+Delete".into(), "Ripple delete (close the gap)"),
                (c("A"), "Select all clips"),
                ("Esc".into(), "Clear the selection"),
                (c("Z"), "Undo"),
                (format!("{CMD}+Shift+Z"), "Redo"),
            ],
        ),
        (
            "SOURCE VIEWER",
            vec![("I / O".into(), "Mark in / out"), ("F9".into(), "Insert at the playhead"), ("F12 or Shift+E".into(), "Append to the end")],
        ),
        (
            "PROJECT",
            vec![(c("S"), "Save"), (format!("{CMD}+Shift+S"), "Save As"), (c("I"), "Import media"), (c("+ / -"), "Zoom the timeline")],
        ),
    ]
}

pub fn show(ui: &mut Ui) {
    for (title, keys) in groups() {
        ui.add_space(6.0);
        ui.label(RichText::new(title).font(fonts::semibold(10.5)).color(theme::TEXT_FAINT));
        ui.separator();
        egui::Grid::new(title).num_columns(2).spacing([24.0, 7.0]).min_col_width(170.0).show(ui, |ui| {
            for (key, what) in keys {
                ui.label(RichText::new(key).font(fonts::mono(11.5)).color(theme::ACCENT));
                ui.label(RichText::new(what).font(fonts::regular(12.0)).color(theme::TEXT));
                ui.end_row();
            }
        });
        ui.add_space(8.0);
    }
}
