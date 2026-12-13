#![cfg_attr(not(debug_assertions), windows_subsystem = "windows")]

mod app;
mod autopilot;
mod editor;
mod layouts;
mod new_project;
mod prefs;
mod settings;
mod splash;
mod welcome;

fn main() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let viewport = egui::ViewportBuilder::default()
        .with_title("Splice")
        .with_app_id("splice")
        .with_inner_size(splash::SIZE)
        .with_resizable(false)
        .with_decorations(false)
        .with_icon(std::sync::Arc::new(splice_ui::brand::window_icon()));
    let options = eframe::NativeOptions { viewport, centered: true, ..Default::default() };
    eframe::run_native("Splice", options, Box::new(|cc| Ok(Box::new(app::SpliceApp::new(cc)))))
}
