//! The GPUI frontend: the same windows as the egui one (splash → start
//! window → editor), drawn with GPUI. Chosen in Settings > Interface.
//!
//! Every stage is its own borderless window; switching stages opens the next
//! window and closes the previous one.

pub(crate) mod autopilot;
mod designer;
pub(crate) mod editor;
pub(crate) mod new_project;
pub(crate) mod settings;
mod settings_pages;
mod splash;
pub(crate) mod welcome;

use crate::settings::AppSettings;
use crate::splash::BootReport;
use gpui::{px, size, App, Bounds, Global, Size, WindowBackgroundAppearance, WindowBounds, WindowDecorations, WindowKind, WindowOptions};
use gpui_platform::application;
use splice_core::Project;
use std::path::PathBuf;

/// App-wide state shared by all windows.
pub struct Shell {
    pub settings: AppSettings,
    pub boot: BootReport,
    /// Open windows, for the screenshot autopilot.
    pub handles: autopilot::Handles,
    /// Shown by the next editor window that opens ("Upgraded to …").
    pub pending_toast: Option<String>,
}

impl Global for Shell {}

pub fn run(settings: AppSettings) {
    application().with_quit_mode(gpui::QuitMode::Explicit).run(move |cx: &mut App| {
        splice_ui::gp::setup(cx);
        cx.set_global(Shell { settings, boot: BootReport::default(), handles: Default::default(), pending_toast: None });
        // Quit once the last window is gone.
        // Quit once the last window is gone. Stage switches close one window
        // while the next is still opening (`open_window` is a task), so look
        // again a moment later.
        cx.on_window_closed(|cx, _| {
            cx.spawn(async |cx| {
                cx.background_executor().timer(std::time::Duration::from_millis(800)).await;
                let _ = cx.update(|cx| {
                    if cx.windows().is_empty() {
                        cx.quit();
                    }
                });
            })
            .detach();
        })
        .detach();
        splash::open(cx);
        autopilot::start(cx);
    });
}

/// Options for a borderless, centred window of `size` (logical px).
pub fn window_options(cx: &App, size_px: (f32, f32), resizable: bool) -> WindowOptions {
    let mut sz: Size<gpui::Pixels> = size(px(size_px.0), px(size_px.1));
    let mut maximize = false;
    if let Some(display) = cx.primary_display() {
        let screen = display.bounds().size;
        let fits = sz.width <= screen.width * 0.95 && sz.height <= screen.height * 0.92;
        sz = size(sz.width.min(screen.width * 0.92), sz.height.min(screen.height * 0.92));
        maximize = resizable && !fits;
    }
    let bounds = Bounds::centered(None, sz, cx);
    let min = if resizable { size(px(1000.0), px(620.0)) } else { sz };
    WindowOptions {
        window_bounds: Some(if maximize { WindowBounds::Maximized(bounds) } else { WindowBounds::Windowed(bounds) }),
        titlebar: splice_ui::gp::window::titlebar(),
        focus: true,
        show: true,
        kind: WindowKind::Normal,
        is_movable: true,
        app_owns_titlebar_drag: true,
        is_resizable: resizable,
        is_minimizable: true,
        window_background: WindowBackgroundAppearance::Opaque,
        app_id: Some("splice".into()),
        window_min_size: Some(min),
        window_decorations: Some(WindowDecorations::Client),
        icon: Some(splice_ui::gp::brand::window_icon()),
        ..Default::default()
    }
}

/// Opens the start window (after the splash, or when a project closes).
pub fn open_welcome(cx: &mut App) {
    welcome::open(cx);
}

/// The GPUI editor window exists (false until it is ported).
pub fn editor_available() -> bool {
    true
}

/// Opens a project in a new editor window.
pub fn open_editor(cx: &mut App, project: Project, demo: Option<PathBuf>) {
    let shell = cx.global_mut::<Shell>();
    if let Some(path) = &project.path {
        shell.settings.touch_recent(&project.name, path.clone());
    }
    editor::open(cx, project, demo);
}

/// Opens a project file, or tells why it could not be read.
pub fn open_path(cx: &mut App, path: PathBuf) -> bool {
    match crate::app::load_project(&path, &mut cx.global_mut::<Shell>().settings) {
        Some((p, note)) => {
            cx.global_mut::<Shell>().pending_toast = note;
            open_editor(cx, p, None);
            true
        }
        None => false,
    }
}
