//! Start-up splash screen (GPUI). Same drawing as `crate::splash`; the boot
//! work itself is shared.

use super::Shell;
use crate::splash::{Splash, SIZE};
use gpui::{div, prelude::*, App, Context, Window};
use splice_ui::gp::paint::{paint_canvas, Painter};
use splice_ui::gp::{brand, fonts, theme, vec2, Align2, Pos2, Rect, Vec2};

pub struct SplashView {
    splash: Splash,
    done: bool,
}

pub fn open(cx: &mut App) {
    let opts = super::window_options(cx, (SIZE[0], SIZE[1]), false);
    cx.global_mut::<Shell>().handles.splash = true;
    cx.open_window(opts, |_, cx| cx.new(|_| SplashView { splash: Splash::new(), done: false })).detach_and_log_err(cx);
}

impl Render for SplashView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.done {
            if let Some(report) = self.splash.finished() {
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
        let (shown, label) = self.splash.shown();
        div().size_full().bg(theme::BG_DEEP).child(paint_canvas(move |p, rect| paint(p, rect, shown, &label)).size_full())
    }
}

fn paint(p: &mut Painter, rect: Rect, shown: f32, label: &str) {
    paint_background(p, rect);
    // Logo + wordmark
    let logo_rect = Rect::from_min_size(rect.min + vec2(56.0, 92.0), Vec2::splat(112.0));
    p.image(&brand::logo(), logo_rect, 0.0);
    let text_x = logo_rect.right() + 28.0;
    p.text(Pos2::new(text_x, logo_rect.center().y + 8.0), Align2::LEFT_BOTTOM, "Splice", &fonts::semibold(64.0), theme::TEXT);
    p.text(Pos2::new(text_x + 3.0, logo_rect.center().y + 14.0), Align2::LEFT_TOP, "by SwiftEdit", &fonts::regular(17.0), theme::TEXT_DIM);
    p.text(Pos2::new(text_x + 3.0, logo_rect.center().y + 40.0), Align2::LEFT_TOP, "Professional Video Editor", &fonts::regular(13.0), theme::TEXT_FAINT);
    // Progress
    let bar = Rect::from_min_size(Pos2::new(rect.left() + 56.0, rect.bottom() - 74.0), Vec2::new(rect.width() - 112.0, 3.0));
    p.rect_filled(bar, 2.0, theme::BG_WIDGET);
    let mut fill = bar;
    fill.set_width(bar.width() * shown.max(0.02));
    brand::paint_gradient_bar(p, fill);
    p.text(bar.left_top() - vec2(0.0, 10.0), Align2::LEFT_BOTTOM, label.to_string(), &fonts::regular(12.0), theme::TEXT_DIM);
    p.text(bar.right_top() - vec2(0.0, 10.0), Align2::RIGHT_BOTTOM, format!("{:.0}%", shown * 100.0), &fonts::mono(11.5), theme::TEXT_DIM);
    let foot = rect.bottom() - 30.0;
    p.text(Pos2::new(rect.left() + 56.0, foot), Align2::LEFT_CENTER, format!("Version {}", brand::version_label()), &fonts::regular(11.0), theme::TEXT_FAINT);
    p.text(Pos2::new(rect.right() - 56.0, foot), Align2::RIGHT_CENTER, "© 2026 SwiftEdit. All rights reserved.", &fonts::regular(11.0), theme::TEXT_FAINT);
    p.rect_stroke(rect, 0.0, 1.0, theme::LINE_SOFT);
}

fn paint_background(p: &mut Painter, rect: Rect) {
    // Soft accent glow in the top right corner.
    for i in 0..18 {
        let r = 340.0 - i as f32 * 17.0;
        let c = theme::alpha(theme::ACCENT_HOT, 0.012 + i as f32 * 0.0035);
        p.clip(rect, |p| p.circle_filled(rect.right_top() + vec2(-60.0, 40.0), r, c));
    }
    // Abstract timeline: rows of clips fading in from the right.
    let rows = [(0.0, theme::CLIP_VIDEO), (1.0, theme::CLIP_VIDEO), (2.0, theme::CLIP_AUDIO), (3.0, theme::CLIP_AUDIO)];
    let widths = [[70.0, 120.0, 54.0, 96.0], [110.0, 44.0, 140.0, 60.0], [160.0, 90.0, 120.0, 40.0], [60.0, 200.0, 80.0, 90.0]];
    for (row, (k, color)) in rows.iter().enumerate() {
        let y = rect.top() + 34.0 + k * 15.0;
        let mut x = rect.center().x + 30.0 + row as f32 * 18.0;
        for w in widths[row] {
            let alpha = ((x - rect.center().x) / (rect.width() * 0.5)).clamp(0.0, 1.0) * 0.35;
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 10.0));
            p.rect_filled(r.intersect(rect), 2.0, theme::alpha(*color, alpha));
            x += w + 4.0;
        }
    }
    let ph = rect.center().x + 230.0;
    p.line_segment([Pos2::new(ph, rect.top() + 26.0), Pos2::new(ph, rect.top() + 100.0)], 1.5, theme::alpha(theme::PLAYHEAD, 0.6));
}
