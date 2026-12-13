//! Page content of each installer step (GPUI version of `crate::steps`).

mod components;
mod finish;
mod license;
mod location;
mod progress;
mod welcome;

use super::InstallerView;
use crate::app::Step;
use crate::steps::{shows_running_banner, RUNNING_TEXT, RUNNING_TITLE};
use gpui::{div, prelude::*, px, AnyElement, Context, Div, Hsla, SharedString};
use splice_ui::gp::fonts::{self, FontId};
use splice_ui::gp::theme;
use splice_ui::gp::widgets::FontExt;

/// egui's vertical item spacing.
const ITEM: f32 = 5.0;

/// A top-down egui layout: `ITEM` between widgets, `space` adds extra room
/// like `ui.add_space`.
pub struct Stack {
    el: Div,
    first: bool,
    pending: f32,
}

impl Stack {
    pub fn new() -> Self {
        Self { el: div().flex().flex_col().w_full(), first: true, pending: 0.0 }
    }

    pub fn add(mut self, child: impl IntoElement) -> Self {
        let gap = if self.first { self.pending } else { ITEM + self.pending };
        if gap > 0.0 {
            self.el = self.el.child(div().h(px(gap)).flex_none());
        }
        self.el = self.el.child(child);
        self.first = false;
        self.pending = 0.0;
        self
    }

    pub fn space(mut self, h: f32) -> Self {
        self.pending += h;
        self
    }

    pub fn into_div(self) -> Div {
        self.el
    }
}

/// Wrapping label (egui `ui.label`).
pub fn text(s: impl Into<SharedString>, font: &FontId, color: impl Into<Hsla>) -> Div {
    div().w_full().font_id(font).text_color(color.into()).child(s.into())
}

pub fn content(v: &mut InstallerView, cx: &mut Context<InstallerView>) -> AnyElement {
    let mut s = Stack::new();
    if shows_running_banner(&v.app) {
        s = s.add(running_banner()).space(14.0);
    }
    let s = match v.app.step {
        Step::Welcome => welcome::show(v, s),
        Step::License => license::show(v, s, cx),
        Step::Location => location::show(v, s, cx),
        Step::Components => components::show(v, s, cx),
        Step::Installing => progress::show(v, s),
        Step::Finished => finish::show(v, s, cx),
    };
    s.into_div().into_any_element()
}

/// Shown while Splice is open: its files cannot be replaced until it is closed.
fn running_banner() -> Div {
    let inner = Stack::new()
        .add(text(format!("{}  {RUNNING_TITLE}", splice_ui::icons::INFO), &fonts::semibold(13.5), theme::TEXT))
        .add(text(RUNNING_TEXT, &fonts::regular(12.5), theme::TEXT_DIM));
    div().w_full().bg(theme::alpha(theme::MUTE, 0.18)).border_1().border_color(theme::MUTE).rounded(px(8.0)).p(px(12.0)).child(inner.into_div())
}

pub fn title(s: Stack, title: &str, sub: &str) -> Stack {
    s.add(text(title.to_string(), &fonts::semibold(24.0), theme::TEXT))
        .space(2.0)
        .add(text(sub.to_string(), &fonts::regular(13.0), theme::TEXT_DIM))
        .space(20.0)
}

/// `el` only as wide as its content (a stack stretches its children).
pub fn hug(el: impl IntoElement) -> Div {
    div().flex().child(el)
}

/// Frame with `fill`, 8 px corners and `margin` inside, full width.
pub fn frame(fill: gpui::Rgba, margin: f32) -> Div {
    div().w_full().bg(fill).rounded(px(8.0)).p(px(margin))
}
