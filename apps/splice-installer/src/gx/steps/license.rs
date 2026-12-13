use super::{frame, hug, text, title, Stack};
use crate::gx::InstallerView;
use crate::steps::license::TEXT;
use gpui::{div, prelude::*, px, Context};
use splice_ui::gp::widgets::checkbox;
use splice_ui::gp::{fonts, theme};

pub fn show(v: &mut InstallerView, s: Stack, cx: &mut Context<InstallerView>) -> Stack {
    let scroll = div()
        .id("license-text")
        .max_h(px(230.0))
        .overflow_y_scroll()
        .track_scroll(&v.license.handle)
        .child(text(TEXT, &fonts::regular(12.0), theme::TEXT_DIM));
    let area = div().relative().w_full().child(scroll).child(v.license.overlay());
    let accept = checkbox("accept", v.app.accepted, "I accept the terms of the license agreement").on_click(cx.listener(|this, _, _, cx| {
        this.app.accepted = !this.app.accepted;
        cx.notify();
    }));
    title(s, "License Agreement", "Please read the license terms before installing Splice.")
        .add(frame(theme::BG_DEEP, 14.0).child(area))
        .space(14.0)
        .add(hug(accept))
}
