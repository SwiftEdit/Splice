//! Splice Setup: custom installer for Splice by SwiftEdit.
//!
//! Drawn with GPUI (`gx`); `SPLICE_GRAPHICS=egui` (or the screenshot
//! autopilot) uses the egui version.
#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod actions;
mod app;
mod autopilot;
mod chrome;
mod components;
mod existing;
mod gx;
mod install;
mod payload;
mod shell;
mod steps;
mod uninstall;
mod walk;

pub const SIZE: [f32; 2] = [880.0, 560.0];

/// The installer is one file: its fonts and logo come from the
/// `base.d89pak` inside its own payload (installed copies find it next to
/// the executable instead).
fn mount_assets() {
    use std::io::Read;
    let Some(payload) = payload::Payload::locate() else { return };
    let Some(e) = payload.entries.iter().find(|e| e.rel == splice_assets::PAK_NAME) else { return };
    let mut data = Vec::with_capacity(e.size as usize);
    match payload.open(e).and_then(|mut r| r.read_to_end(&mut data)) {
        Ok(_) => {
            if let Err(err) = splice_assets::mount_bytes(data) {
                eprintln!("{}: {err}", splice_assets::PAK_NAME);
            }
        }
        Err(err) => eprintln!("{}: {err}", splice_assets::PAK_NAME),
    }
}

fn main() -> eframe::Result {
    mount_assets();
    if std::env::args().any(|a| a == "--uninstall") {
        uninstall::run();
        return Ok(());
    }
    // The screenshot autopilot only drives the egui version.
    let egui = std::env::var("SPLICE_GRAPHICS").is_ok_and(|v| v.trim().eq_ignore_ascii_case("egui"));
    if egui || std::env::var_os("SPLICE_INSTALLER_AUTOPILOT").is_some() {
        return run_egui();
    }
    gx::run();
    Ok(())
}

fn run_egui() -> eframe::Result {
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
