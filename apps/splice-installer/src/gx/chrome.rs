//! Window chrome (GPUI version of `crate::chrome`): brand sidebar, step
//! list, custom title bar (drag, minimise, close) and the Back / Next bar.

use super::InstallerView;
use crate::app::Installer;
use gpui::{div, prelude::*, px, AnyElement, Context, Div, Stateful, Window};
use splice_ui::gp::paint::paint_canvas;
use splice_ui::gp::widgets::FontExt;
use splice_ui::gp::{brand, fonts, theme, vec2, window as win, Align2, Pos2, Rect, Vec2};
use splice_ui::icons;

const SIDE_W: f32 = 250.0;
const TITLE_H: f32 = 40.0;
const BAR_H: f32 = 68.0;

pub fn show(v: &mut InstallerView, window: &mut Window, cx: &mut Context<InstallerView>) -> AnyElement {
    let [w, h] = crate::SIZE;
    let content = Rect::from_min_max(Pos2::new(SIDE_W + 40.0, TITLE_H + 6.0), Pos2::new(w - 40.0, h - BAR_H - 16.0));
    let bar = Rect::from_min_max(Pos2::new(SIDE_W, h - BAR_H), Pos2::new(w, h)).shrink2(Vec2::new(40.0, 16.0));
    let (current, steps) = (v.app.index(), v.app.steps());
    div()
        .size_full()
        .relative()
        .font_id(&fonts::body())
        .text_color(theme::TEXT)
        .child(
            paint_canvas(move |p, full| {
                p.rect_filled(full, 0.0, theme::BG_PANEL);
                let y = full.bottom() - BAR_H;
                p.line_segment([Pos2::new(full.left() + SIDE_W, y), Pos2::new(full.right(), y)], 1.0, theme::LINE);
                let title = Pos2::new(full.left() + SIDE_W + 40.0, full.top() + TITLE_H * 0.5 + 4.0);
                p.text(title, Align2::LEFT_CENTER, "Splice Setup", &fonts::regular(12.0), theme::TEXT_FAINT);
                sidebar(p, Rect::from_min_size(full.min, Vec2::new(SIDE_W, full.height())), current, steps);
            })
            .absolute()
            .size_full(),
        )
        .child(win::drag_area(div().id("drag").absolute().top_0().left(px(SIDE_W)).w(px(w - SIDE_W)).h(px(TITLE_H)), false))
        .child(div().absolute().top_0().right_0().child(win::buttons(window, 34.0, false)))
        .child(place(content).flex().flex_col().child(super::steps::content(v, cx)))
        .child(place(bar).flex().justify_end().items_center().gap(px(6.0)).children(buttons(&v.app, cx)))
        .into_any_element()
}

/// Absolutely placed box covering `r`.
fn place(r: Rect) -> Div {
    div().absolute().left(px(r.left())).top(px(r.top())).w(px(r.width())).h(px(r.height()))
}

fn sidebar(p: &mut splice_ui::gp::paint::Painter, r: Rect, current: usize, steps: &[(crate::app::Step, &str)]) {
    p.rect_filled(r, 0.0, theme::BG_DEEP);
    p.line_segment([r.right_top(), r.right_bottom()], 1.0, theme::LINE);
    let lr = Rect::from_min_size(r.min + vec2(30.0, 36.0), Vec2::splat(58.0));
    p.image(&brand::logo(), lr, 0.0);
    brand::paint_wordmark(p, Pos2::new(lr.right() + 14.0, lr.center().y + 6.0), 28.0);
    p.text(r.left_top() + vec2(30.0, 118.0), Align2::LEFT_TOP, "SETUP", &fonts::semibold(10.5), theme::TEXT_FAINT);
    for (i, (_, label)) in steps.iter().enumerate() {
        let y = r.top() + 152.0 + i as f32 * 42.0;
        let c = Pos2::new(r.left() + 42.0, y);
        let (fill, text, glyph) = if i < current {
            (theme::ACCENT, gpui::black(), icons::CHECK.to_string())
        } else if i == current {
            (theme::ACCENT, gpui::black(), (i + 1).to_string())
        } else {
            (theme::BG_WIDGET, theme::TEXT_FAINT.into(), (i + 1).to_string())
        };
        if i + 1 < steps.len() {
            let col = if i < current { theme::ACCENT } else { theme::LINE_SOFT };
            p.line_segment([c + vec2(0.0, 13.0), c + vec2(0.0, 29.0)], 2.0, col);
        }
        p.circle_filled(c, 12.0, fill);
        p.text(c, Align2::CENTER_CENTER, glyph, &fonts::semibold(11.0), text);
        let lc = if i == current { theme::TEXT } else if i < current { theme::TEXT_DIM } else { theme::TEXT_FAINT };
        p.text(c + vec2(26.0, 0.0), Align2::LEFT_CENTER, *label, &fonts::regular(13.5), lc);
    }
    let foot = r.bottom() - 28.0;
    p.text(Pos2::new(r.left() + 30.0, foot - 16.0), Align2::LEFT_CENTER, format!("Version {}", brand::version_label()), &fonts::regular(11.0), theme::TEXT_FAINT);
    p.text(Pos2::new(r.left() + 30.0, foot), Align2::LEFT_CENTER, "© 2026 SwiftEdit", &fonts::regular(11.0), theme::TEXT_FAINT);
}

/// Cancel, Back and the main button, left to right (egui lays them out
/// right to left with the main button at the edge).
fn buttons(app: &Installer, cx: &mut Context<InstallerView>) -> Vec<AnyElement> {
    let mut out = Vec::new();
    if app.cancel_shown() {
        let cancel = div().id("cancel").h(px(20.0)).flex().items_center().font_id(&fonts::body()).text_color(theme::TEXT).child("Cancel");
        out.push(enable(cancel, app.cancel_enabled(), cx, |_, window, _| window.remove_window()));
    }
    let back = frame_button("back", "Back".into(), 96.0, &fonts::body(), app.back_enabled(), [theme::BG_WIDGET, theme::BG_HOVER], theme::TEXT.into());
    out.push(enable(back, app.back_enabled(), cx, |this, _, cx| {
        this.app.back();
        cx.notify();
    }));
    let on = app.primary_enabled();
    // An explicit fill stays the same when hovered (egui `Button::fill`).
    let (fill, text) = if on { ([theme::ACCENT; 2], gpui::black()) } else { ([theme::BG_WIDGET; 2], theme::TEXT_FAINT.into()) };
    let primary = frame_button("primary", app.primary_label(), 132.0, &fonts::semibold(13.0), on, fill, text);
    out.push(enable(primary, on, cx, |this, window, cx| {
        if this.app.primary() {
            window.remove_window();
        }
        cx.notify();
    }));
    out
}

/// egui `Button` of at least `min_w` × 36; `fill` = [normal, hovered].
fn frame_button(id: &'static str, text: String, min_w: f32, font: &fonts::FontId, enabled: bool, fill: [gpui::Rgba; 2], color: gpui::Hsla) -> Stateful<Div> {
    let el = div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .min_w(px(min_w))
        .h(px(36.0))
        .px(px(8.0))
        .rounded(px(4.0))
        .bg(fill[0])
        .border_1()
        .border_color(gpui::transparent_black())
        .font_id(font)
        .text_color(color)
        .whitespace_nowrap()
        .child(text);
    if enabled { el.hover(move |s| s.bg(fill[1]).border_color(theme::LINE_SOFT)).active(|s| s.border_color(theme::ACCENT)) } else { el }
}

/// Adds the click handler, or greys `el` out like a disabled egui widget.
fn enable(
    el: Stateful<Div>,
    enabled: bool,
    cx: &mut Context<InstallerView>,
    f: impl Fn(&mut InstallerView, &mut Window, &mut Context<InstallerView>) + 'static,
) -> AnyElement {
    if enabled { el.on_click(cx.listener(move |this, _, window, cx| f(this, window, cx))).into_any_element() } else { el.opacity(0.5).into_any_element() }
}
