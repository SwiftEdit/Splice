//! Splice Setup: custom installer for Splice by SwiftEdit.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autopilot;
mod chrome;
mod components;
mod existing;
mod install;
mod payload;
mod shell;
mod steps;
mod uninstall;
mod walk;

pub const SIZE: [f32; 2] = [880.0, 560.0];

fn main() -> eframe::Result {
    if std::env::args().any(|a| a == "--uninstall") {
        uninstall::run();
        return Ok(());
    }
    let viewport = egui::ViewportBuilder::default()
        .with_title("Splice Setup")
        .with_app_id("splice-setup")
        .with_inner_size(SIZE)
        .with_resizable(false)
        .with_decorations(false)
        .with_icon(std::sync::Arc::new(splice_ui::brand::window_icon()));
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    eframe::run_native("Splice Setup", options, Box::new(|cc| Ok(Box::new(app::Installer::new(cc)))))
}
