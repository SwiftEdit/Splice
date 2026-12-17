//! The Splice editor as a library (`splice_app`): in release builds its
//! own dynamic library next to the `splice` executable, which only calls
//! [`run`].

#[cfg(feature = "dynamic")]
use splice_deps as _;
#[cfg(feature = "dynamic")]
use splice_deps_egui as _;
#[cfg(feature = "dynamic")]
use splice_deps_gpui as _;

mod app;
mod autopilot;
mod editor;
mod gx;
mod layouts;
mod new_project;
mod prefs;
mod ram;
mod recent;
mod rollout;
mod settings;
mod splash;
mod splash_egui;
mod welcome;

/// Starts Splice: splash, start window, editor.
pub fn run() -> eframe::Result {
    env_logger::Builder::from_env(env_logger::Env::default().default_filter_or("warn")).init();
    let mut settings = settings::AppSettings::load();
    // Created on first start, so rollout buckets are fixed from then on.
    let _ = rollout::id(&mut settings);
    if prefs::Graphics::from_env().unwrap_or(settings.prefs.graphics) == prefs::Graphics::Gpui {
        gx::run(settings);
        return Ok(());
    }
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
