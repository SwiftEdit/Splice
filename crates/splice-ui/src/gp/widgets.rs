//! Small reusable widgets in the Splice style (GPUI versions of
//! `crate::widgets` plus the egui theme's buttons, checkboxes, labels).

use super::fonts::{self, FontId};
use super::paint::Painter;
use super::theme;
use egui::emath::{Pos2, Rect};
use gpui::{
    div, prelude::*, px, AnyView, App, Context, Div, ElementId, Hsla, IntoElement, Rgba, SharedString, Stateful, Styled, Window,
};

/// Sets font family, weight, size and egui's row height on any element.
pub trait FontExt: Styled + Sized {
    fn font_id(self, f: &FontId) -> Self {
        self.font(f.font.clone()).text_size(px(f.size)).line_height(px(f.row_height()))
    }
}

impl<T: Styled> FontExt for T {}

/// One line of text in `font` and `color`, never wrapping.
pub fn label(text: impl Into<SharedString>, font: &FontId, color: impl Into<Hsla>) -> Div {
    div().font_id(font).text_color(color.into()).whitespace_nowrap().child(text.into())
}

/// Like [`label`], cut with "…" when there is not enough room.
pub fn label_fit(text: impl Into<SharedString>, font: &FontId, color: impl Into<Hsla>) -> Div {
    label(text, font, color).overflow_hidden().text_ellipsis().min_w_0()
}

/// Tooltip popup (egui `Frame::popup` look).
pub struct Tooltip(SharedString);

impl Render for Tooltip {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .bg(theme::BG_HEADER)
            .border_1()
            .border_color(theme::LINE_SOFT)
            .rounded(px(6.0))
            .px(px(8.0))
            .py(px(5.0))
            .shadow_md()
            .font_id(&fonts::body())
            .text_color(theme::TEXT)
            .child(self.0.clone())
    }
}

/// Tooltip builder for `.tooltip(...)`.
pub fn tooltip(text: impl Into<SharedString>) -> impl Fn(&mut Window, &mut App) -> AnyView + 'static {
    let text: SharedString = text.into();
    move |_window, cx| cx.new(|_| Tooltip(text.clone())).into()
}

/// Adds a tooltip unless `tip` is empty.
pub fn with_tooltip(el: Stateful<Div>, tip: &str) -> Stateful<Div> {
    if tip.is_empty() {
        el
    } else {
        el.tooltip(tooltip(tip.to_string()))
    }
}

/// Square icon button. `active` draws it highlighted (toggle state).
pub fn icon_button(id: impl Into<ElementId>, icon: &'static str, tip: &str, active: bool) -> Stateful<Div> {
    icon_button_sized(id, icon, tip, active, 22.0, 14.0)
}

pub fn icon_button_sized(id: impl Into<ElementId>, icon: &'static str, tip: &str, active: bool, size: f32, glyph: f32) -> Stateful<Div> {
    let el = div()
        .id(id)
        .size(px(size))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(4.0))
        .font_id(&fonts::regular(glyph))
        .child(icon);
    let el = if active {
        el.bg(theme::alpha(theme::ACCENT, 0.22)).text_color(theme::ACCENT)
    } else {
        el.text_color(theme::TEXT_DIM).hover(|s| s.bg(theme::BG_HOVER).text_color(theme::TEXT))
    };
    with_tooltip(el, tip)
}

/// Toolbar toggle with icon + label (e.g. "Media Pool" in the top bar).
pub fn tab_toggle(id: impl Into<ElementId>, icon: &'static str, text: &str, active: bool) -> Stateful<Div> {
    let el = div()
        .id(id)
        .px(px(8.0))
        .py(px(4.0))
        .rounded(px(4.0))
        .font_id(&fonts::regular(12.0))
        .whitespace_nowrap()
        .child(format!("{icon}  {text}"));
    if active {
        el.bg(theme::BG_WIDGET).text_color(theme::TEXT)
    } else {
        el.text_color(theme::TEXT_DIM).hover(|s| s.bg(theme::BG_HOVER))
    }
}

/// Small rounded tag like `5.1` or `2.0`.
pub fn badge(text: impl Into<SharedString>, color: Rgba) -> Div {
    div()
        .px(px(4.0))
        .py(px(1.0))
        .rounded(px(3.0))
        .border_1()
        .border_color(theme::alpha(color, 0.6))
        .font_id(&fonts::mono(9.5))
        .text_color(color)
        .whitespace_nowrap()
        .child(text.into())
}

/// Tiny square toggle with a letter (M / S / R on track headers).
pub fn letter_toggle(id: impl Into<ElementId>, letter: &'static str, on: bool, on_color: Rgba, tip: &str) -> Stateful<Div> {
    let el = div()
        .id(id)
        .w(px(18.0))
        .h(px(16.0))
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .font_id(&fonts::semibold(10.0))
        .child(letter);
    let el = if on {
        el.bg(on_color).text_color(gpui::black())
    } else {
        el.bg(theme::BG_WIDGET).text_color(theme::TEXT_DIM).hover(|s| s.bg(theme::BG_HOVER))
    };
    with_tooltip(el, tip)
}

/// Inspector-style section header with the coloured "enabled" dot.
/// The caller toggles its open state in `on_click`.
pub fn section_header(id: impl Into<ElementId>, title: &str, open: bool, enabled: bool) -> Stateful<Div> {
    let dot = if enabled { theme::ACCENT } else { theme::TEXT_FAINT };
    let chev = if open { crate::icons::CHEVRON_DOWN } else { crate::icons::CHEVRON_RIGHT };
    div()
        .id(id)
        .w_full()
        .h(px(24.0))
        .flex_none()
        .flex()
        .items_center()
        .bg(theme::BG_HEADER)
        .hover(|s| s.bg(theme::BG_HOVER))
        .child(div().ml(px(6.5)).size(px(7.0)).rounded_full().bg(dot))
        .child(label(title.to_string(), &fonts::semibold(12.0), theme::TEXT).ml(px(6.5)))
        .child(div().flex_1())
        .child(label(chev, &fonts::regular(12.0), theme::TEXT_DIM).mr(px(10.0)))
}

/// Vertical peak meter (linear level 0..=1, drawn on a dB scale).
pub fn paint_meter(p: &mut Painter, rect: Rect, level: f32) {
    p.rect_filled(rect, 1.0, theme::BG_DEEP);
    let db = if level <= 1e-5 { -60.0 } else { 20.0 * level.log10() };
    let norm = ((db + 60.0) / 60.0).clamp(0.0, 1.0);
    let segs = ((rect.height() / 3.0) as usize).max(1);
    let lit = (norm * segs as f32).round() as usize;
    for i in 0..lit {
        let y1 = rect.bottom() - i as f32 * 3.0;
        let seg = Rect::from_min_max(Pos2::new(rect.left(), y1 - 2.0), Pos2::new(rect.right(), y1));
        let frac = i as f32 / segs as f32;
        let c = if frac > 0.9 { theme::METER_HIGH } else if frac > 0.7 { theme::METER_MID } else { theme::METER_LOW };
        p.rect_filled(seg, 0.0, c);
    }
}

/// Label + value row used throughout the inspector.
pub fn prop_row(text: &str, value: impl IntoElement) -> Div {
    div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(20.0))
        .child(div().w(px(104.0)).flex_none().pl(px(12.0)).pr(px(6.0)).child(label_fit(text.to_string(), &fonts::regular(11.5), theme::TEXT_DIM)))
        .child(value)
}

/// egui `Button`: widget fill, hover fill + soft outline, 8×3 padding.
pub fn button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_styled(id, text, theme::BG_WIDGET, theme::TEXT, theme::BG_HOVER, theme::LINE_SOFT)
}

/// Filled accent button (primary action).
pub fn primary_button(id: impl Into<ElementId>, text: impl Into<SharedString>) -> Stateful<Div> {
    button_styled(id, text, theme::ACCENT, gpui::black().into(), theme::ACCENT_SOFT, theme::ACCENT)
}

/// Button with its own colours. GPUI allows one hover style per element, so
/// variants pass theirs here instead of chaining a second `.hover()`.
pub fn button_styled(id: impl Into<ElementId>, text: impl Into<SharedString>, fill: Rgba, color: Rgba, hover_fill: Rgba, hover_line: Rgba) -> Stateful<Div> {
    div()
        .id(id)
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(20.0))
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(4.0))
        .bg(fill)
        .border_1()
        .border_color(gpui::transparent_black())
        .font_id(&fonts::body())
        .text_color(color)
        .whitespace_nowrap()
        .hover(move |s| s.bg(hover_fill).border_color(hover_line))
        .active(|s| s.border_color(theme::ACCENT))
        .child(text.into())
}

/// egui `selectable_label`: plain text, accent fill when selected.
pub fn selectable(id: impl Into<ElementId>, text: impl Into<SharedString>, selected: bool) -> Stateful<Div> {
    let el = div()
        .id(id)
        .flex()
        .items_center()
        .min_h(px(20.0))
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(4.0))
        .font_id(&fonts::body())
        .whitespace_nowrap()
        .child(text.into());
    if selected {
        el.bg(theme::alpha(theme::ACCENT, 0.55)).text_color(theme::TEXT)
    } else {
        el.text_color(theme::TEXT).hover(|s| s.bg(theme::BG_HOVER))
    }
}

/// egui `checkbox` with an optional text right of the box.
pub fn checkbox(id: impl Into<ElementId>, checked: bool, text: &str) -> Stateful<Div> {
    let mark = div()
        .size(px(14.0))
        .flex_none()
        .flex()
        .items_center()
        .justify_center()
        .rounded(px(3.0))
        .bg(theme::BG_WIDGET)
        .font_id(&fonts::regular(11.0))
        .text_color(theme::TEXT)
        .when(checked, |d| d.child(crate::icons::CHECK));
    div()
        .id(id)
        .flex()
        .items_center()
        .gap(px(6.0))
        .h(px(20.0))
        .group("checkbox")
        .child(mark)
        .when(!text.is_empty(), |d| d.child(label(text.to_string(), &fonts::body(), theme::TEXT)))
}

/// 1 px horizontal rule (egui `separator`), with egui's spacing.
pub fn separator() -> Div {
    div().w_full().my(px(3.0)).h(px(1.0)).flex_none().bg(theme::LINE_SOFT)
}

/// 1 px vertical rule.
pub fn separator_v() -> Div {
    div().h_full().mx(px(3.0)).w(px(1.0)).flex_none().bg(theme::LINE_SOFT)
}

/// Small uppercase group title (e.g. "BINS", "PROJECT NAME").
pub fn group_title(text: &str) -> Div {
    label(text.to_string(), &fonts::semibold(10.5), theme::TEXT_FAINT)
}
