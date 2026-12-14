//! Start-up splash (GPUI). Same picture as `crate::splash_egui`; the state
//! and the boot work are shared (`crate::splash`). The tunnel is rendered
//! on a worker thread (`splash_raster`) and shown as one image.

#[path = "splash_raster.rs"]
mod splash_raster;

use super::Shell;
use crate::splash::{layout, Splash, SIZE, UNIT};
use gpui::{div, prelude::*, App, Context, MouseButton, RenderImage, Window};
use splice_ui::gp::paint::{paint_canvas, Painter};
use splice_ui::gp::{brand, fonts, theme, vec2, Align2, Rect};
use std::sync::Arc;

pub struct SplashView {
    splash: Splash,
    raster: splash_raster::Raster,
    /// The newest rendered frame.
    frame: Option<Arc<RenderImage>>,
    done: bool,
}

pub fn open(cx: &mut App) {
    let opts = super::window_options(cx, (SIZE[0], SIZE[1]), false);
    cx.global_mut::<Shell>().handles.splash = true;
    cx.open_window(opts, |_, cx| {
        cx.new(|_| {
            let splash = Splash::new();
            let raster = splash_raster::Raster::new(splash.atmosphere.clone());
            SplashView { splash, raster, frame: None, done: false }
        })
    })
    .detach_and_log_err(cx);
}

impl Render for SplashView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.done {
            if let Some(report) = self.splash.tick() {
                self.done = true;
                cx.defer_in(window, move |_, window, cx| {
                    cx.global_mut::<Shell>().boot = report;
                    cx.global_mut::<Shell>().handles.splash = false;
                    super::open_welcome(cx);
                    if let Some(path) = crate::app::cli_project() {
                        super::open_path(cx, path);
                    }
                    window.remove_window();
                });
            }
            window.request_animation_frame();
        }
        // Physical pixels, so the frame is sharp on high-DPI screens.
        let (size, scale) = (window.viewport_size(), window.scale_factor());
        let (w, h) = ((f32::from(size.width) * scale).round() as u32, (f32::from(size.height) * scale).round() as u32);
        self.raster.request(self.splash.shapes(), w, h);
        if let Some((w, h, px)) = self.raster.take() {
            if let Some(old) = self.frame.replace(brand::render_image(w, h, &px)) {
                window.drop_image(old).ok();
            }
        }
        let frame = self.frame.clone();
        let (status, tc, shown) = (self.splash.status(), self.splash.timecode(), self.splash.shown());
        div()
            .size_full()
            .bg(theme::BG_DEEP)
            // Drag the borderless window from anywhere.
            .on_mouse_down(MouseButton::Left, |_, window, _| window.start_window_move())
            .child(
                paint_canvas(move |p, rect| {
                    if let Some(frame) = &frame {
                        p.image(frame, rect, 0.0);
                    }
                    overlay(p, rect, &status, &tc, shown);
                })
                .size_full(),
            )
    }
}

fn overlay(p: &mut Painter, rect: Rect, status: &str, tc: &str, shown: f32) {
    let l = layout(rect.width(), rect.height());
    let at = |x: f32, y: f32| rect.min + vec2(x, y);
    let mark = Rect::from_min_size(at(l.mark[0], l.mark[1]), vec2(l.mark[2], l.mark[3]));
    p.image(&brand::logo(), mark, 0.0);
    p.text(at(l.name_x, l.top_y), Align2::LEFT_CENTER, "Splice", &fonts::semibold(16.0 * UNIT), theme::TEXT);
    p.text(at(l.right_x, l.top_y), Align2::RIGHT_CENTER, tc.to_string(), &fonts::mono(12.0 * UNIT), theme::TEXT_DIM);
    let small = fonts::regular(12.0 * UNIT);
    p.text(at(l.bar[0], l.status_y), Align2::LEFT_CENTER, status.to_string(), &small, theme::TEXT_DIM);
    p.text(at(l.right_x, l.status_y), Align2::RIGHT_CENTER, format!("v{}", brand::VERSION), &small, theme::TEXT_FAINT);
    let bar = Rect::from_min_size(at(l.bar[0], l.bar[1]), vec2(l.bar[2], l.bar[3]));
    p.rect_filled(bar, 0.0, theme::alpha(theme::TEXT, 0.08));
    let mut fill = bar;
    fill.set_width(bar.width() * shown.clamp(0.0, 1.0));
    p.rect_filled(fill, 0.0, theme::ACCENT);
}
