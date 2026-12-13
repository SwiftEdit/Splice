//! The GPUI installer: the same window as the egui one (`crate::app`,
//! `crate::chrome`, `crate::steps`), drawn with GPUI. The default;
//! `SPLICE_GRAPHICS=egui` picks the egui version.
//!
//! The installer autopilot (`SPLICE_INSTALLER_AUTOPILOT`) only drives the
//! egui version.

mod chrome;
mod scroll;
mod steps;

use crate::app::{Installer, Step};
use gpui::{
    point, px, size, App, AppContext, Bounds, Context, Entity, IntoElement, Render, Task, TitlebarOptions, Window, WindowBackgroundAppearance,
    WindowBounds, WindowDecorations, WindowKind, WindowOptions,
};
use gpui_platform::application;
use splice_ui::gp::input::{InputEvent, TextInput};
use std::time::Duration;

pub struct InstallerView {
    pub app: Installer,
    /// Path field of the Location page.
    pub dir_input: Entity<TextInput>,
    /// License text scroll area.
    pub license: scroll::ScrollBar,
    /// Timer that re-checks once a second whether Splice is running.
    poll: Option<Task<()>>,
}

pub fn run() {
    application().run(|cx: &mut App| {
        splice_ui::gp::setup(cx);
        cx.on_window_closed(|cx, _| {
            if cx.windows().is_empty() {
                cx.quit();
            }
        })
        .detach();
        cx.open_window(window_options(cx), |_, cx| cx.new(InstallerView::new)).detach();
    });
}

/// 880 × 560, borderless, centred, not resizable.
fn window_options(cx: &App) -> WindowOptions {
    let sz = size(px(crate::SIZE[0]), px(crate::SIZE[1]));
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(Bounds::centered(None, sz, cx))),
        titlebar: Some(TitlebarOptions { title: Some("Splice Setup".into()), appears_transparent: true, traffic_light_position: Some(point(px(-100.0), px(-100.0))) }),
        focus: true,
        show: true,
        kind: WindowKind::Normal,
        is_movable: true,
        app_owns_titlebar_drag: true,
        is_resizable: false,
        is_minimizable: true,
        window_background: WindowBackgroundAppearance::Opaque,
        app_id: Some("splice-setup".into()),
        window_min_size: Some(sz),
        window_decorations: Some(WindowDecorations::Client),
        icon: Some(splice_ui::gp::brand::window_icon()),
        ..Default::default()
    }
}

impl InstallerView {
    fn new(cx: &mut Context<Self>) -> Self {
        let app = Installer::load();
        let dir_input = cx.new(|cx| TextInput::new(cx, app.dir.display().to_string()));
        cx.subscribe(&dir_input, |this, _, ev: &InputEvent, cx| {
            if let InputEvent::Changed(t) = ev {
                this.app.dir = t.into();
                cx.notify();
            }
        })
        .detach();
        Self { app, dir_input, license: scroll::ScrollBar::new(), poll: None }
    }

    /// Redraws in a second, to notice when Splice was closed.
    fn schedule_poll(&mut self, cx: &mut Context<Self>) {
        if self.poll.is_some() {
            return;
        }
        self.poll = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(Duration::from_millis(1000)).await;
            let _ = this.update(cx, |this, cx| {
                this.poll = None;
                cx.notify();
            });
        }));
    }
}

impl Render for InstallerView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if self.app.poll_running() {
            self.schedule_poll(cx);
        }
        let copying = self.app.step == Step::Installing && self.app.job.as_ref().is_some_and(|j| !j.lock().unwrap().finished);
        if copying {
            window.request_animation_frame();
        }
        chrome::show(self, window, cx)
    }
}
