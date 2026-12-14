//! Settings window (GPUI version of `crate::editor::prefs`): categories in
//! a sidebar on the left, the selected page on the right. Opened from the
//! editor and from the start window; both host it (`SettingsHost`) and
//! apply and save the preferences it edits.

use super::settings_pages;
use crate::editor::prefs::{keys, pages, CATEGORIES};
use crate::prefs::Prefs;
use gpui::{div, prelude::*, px, AnyElement, App, Context, Entity, Window};
use splice_ui::gp::controls::modal;
use splice_ui::gp::widgets::{button, label, label_fit, tooltip, FontExt};
use splice_ui::gp::{fonts, theme};

const SIZE: (f32, f32) = (820.0, 560.0);
const SIDEBAR_W: f32 = 190.0;
const LABEL_W: f32 = 230.0;

/// A view that shows the Settings window.
pub trait SettingsHost: 'static {
    fn prefs(&self) -> &Prefs;
    fn prefs_mut(&mut self) -> &mut Prefs;
    fn settings_page(&mut self) -> &mut usize;
    fn close_settings(&mut self);
    /// The playback engine while a project is open (memory and audio info).
    fn engine(&self) -> Option<&splice_engine::Engine>;
}

/// The Settings window (the host shows it while it is open).
pub fn show<H: SettingsHost>(v: &mut H, cx: &mut Context<H>) -> AnyElement {
    let view = cx.entity();
    let page = (*v.settings_page()).min(CATEGORIES.len() - 1);
    let close = {
        let view = view.clone();
        move |_: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                this.close_settings();
                cx.notify();
            })
        }
    };
    let reset = {
        let view = view.clone();
        move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
            view.update(cx, |this, cx| {
                pages::reset(this.prefs_mut(), page);
                cx.notify();
            })
        }
    };
    let close_btn = close.clone();
    let header = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(label(CATEGORIES[page].1, &fonts::semibold(18.0), theme::TEXT))
        .child(div().flex_1())
        .child(button("settings-reset", "Reset Page").tooltip(tooltip("Set this page back to the defaults")).on_click(reset))
        .child(button("settings-close", "Close").on_click(move |_, w, cx| close_btn(w, cx)));
    let content = if page == 6 { keyboard().into_any_element() } else { settings_pages::show(v, &view, page).into_any_element() };
    let body = div()
        .flex_1()
        .min_w_0()
        .h_full()
        .px(px(28.0))
        .py(px(22.0))
        .flex()
        .flex_col()
        .child(header)
        .child(div().h(px(19.0)).flex_none())
        .child(div().id("settings-scroll").flex_1().min_h_0().overflow_y_scroll().child(content));
    let window_box = div()
        .w(px(SIZE.0))
        .h(px(SIZE.1))
        .flex()
        .bg(theme::BG_PANEL)
        .rounded(px(8.0))
        .font_id(&fonts::body())
        .text_color(theme::TEXT)
        .child(sidebar(page, &view))
        .child(body);
    modal("settings-modal", window_box, close)
}

fn sidebar<H: SettingsHost>(page: usize, view: &Entity<H>) -> impl IntoElement {
    let title = fonts::semibold(15.0);
    let mut side = div()
        .w(px(SIDEBAR_W))
        .h_full()
        .flex_none()
        .relative()
        .bg(theme::BG_HEADER)
        .rounded_tl(px(8.0))
        .rounded_bl(px(8.0))
        .child(label("Settings", &title, theme::TEXT).absolute().left(px(20.0)).top(px(28.0 - title.row_height() * 0.5)));
    for (i, (icon, name)) in CATEGORIES.iter().enumerate() {
        let active = page == i;
        let c = if active { theme::TEXT } else { theme::TEXT_DIM };
        let view = view.clone();
        let item = div()
            .id(("settings-cat", i))
            .absolute()
            .left(px(10.0))
            .top(px(56.0 + i as f32 * 34.0))
            .w(px(SIDEBAR_W - 20.0))
            .h(px(30.0))
            .rounded(px(5.0))
            .cursor_pointer()
            .when(active, |d| d.bg(theme::BG_WIDGET))
            .when(!active, |d| d.hover(|s| s.bg(theme::alpha(theme::BG_HOVER, 0.5))))
            .on_click(move |_, _, cx| {
                view.update(cx, |this, cx| {
                    *this.settings_page() = i;
                    cx.notify();
                })
            })
            .when(active, |d| d.child(div().absolute().left_0().top(px(7.0)).w(px(3.0)).h(px(16.0)).rounded(px(1.0)).bg(theme::ACCENT)))
            .child(
                div()
                    .absolute()
                    .left(px(14.0))
                    .top_0()
                    .h_full()
                    .flex()
                    .items_center()
                    .child(label(*icon, &fonts::regular(14.0), if active { theme::ACCENT } else { c })),
            )
            .child(div().absolute().left(px(38.0)).top_0().h_full().flex().items_center().child(label(*name, &fonts::regular(13.0), c)));
        side = side.child(item);
    }
    side
}

// ------------------------------------------------- building blocks of pages

/// egui `add_space(x)` in a column whose items are 5 px apart.
pub fn space(x: f32) -> gpui::Div {
    div().h(px((x - 5.0).max(0.0))).flex_none()
}

/// Column with egui's vertical item spacing.
pub fn column() -> gpui::Div {
    div().flex().flex_col().gap(px(5.0))
}

/// Group title with a separator under it.
pub fn group(col: gpui::Div, title: &str) -> gpui::Div {
    col.child(space(6.0))
        .child(label(title.to_string(), &fonts::semibold(10.5), theme::TEXT_FAINT))
        .child(div().h(px(6.0)).flex_none().flex().items_center().child(div().w_full().h(px(1.0)).bg(theme::LINE_SOFT)))
        .child(space(2.0))
}

/// Label (230 px) + control, the hint under it.
pub fn row(col: gpui::Div, text: &str, hint: &str, control: impl IntoElement) -> gpui::Div {
    let line = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(div().w(px(LABEL_W)).h(px(22.0)).flex_none().flex().items_center().child(label_fit(text.to_string(), &fonts::regular(12.5), theme::TEXT)))
        .child(control);
    let col = col.child(line);
    let col = if hint.is_empty() { col } else { col.child(label(hint.to_string(), &fonts::regular(11.0), theme::TEXT_DIM)) };
    col.child(space(8.0))
}

/// Handler that changes the preferences and redraws.
pub fn set_prefs<H: SettingsHost>(view: &Entity<H>, f: impl Fn(&mut Prefs) + 'static) -> impl Fn(&mut Window, &mut App) + 'static {
    let view = view.clone();
    move |_, cx| {
        view.update(cx, |this, cx| {
            f(this.prefs_mut());
            cx.notify();
        })
    }
}

/// The Keyboard page: every shortcut (`crate::editor::prefs::keys`).
fn keyboard() -> impl IntoElement {
    let mut col = column();
    for (title, keys) in keys::groups() {
        col = col
            .child(space(6.0))
            .child(label(title, &fonts::semibold(10.5), theme::TEXT_FAINT))
            .child(div().h(px(6.0)).flex_none().flex().items_center().child(div().w_full().h(px(1.0)).bg(theme::LINE_SOFT)));
        let mut grid = div().flex().flex_col().gap(px(7.0));
        for (key, what) in keys {
            grid = grid.child(
                div()
                    .flex()
                    .items_center()
                    .gap(px(24.0))
                    .child(div().min_w(px(170.0)).flex_none().child(label(key, &fonts::mono(11.5), theme::ACCENT)))
                    .child(label(what, &fonts::regular(12.0), theme::TEXT)),
            );
        }
        col = col.child(grid).child(space(8.0));
    }
    col
}
