use super::{frame, text, title, Stack};
use crate::components::mb;
use crate::gx::InstallerView;
use crate::steps::progress::{fraction, heading};
use gpui::{div, prelude::*, px};
use splice_ui::gp::paint::paint_canvas;
use splice_ui::gp::widgets::label;
use splice_ui::gp::{brand, fonts, theme};
use splice_ui::icons;

pub fn show(v: &mut InstallerView, s: Stack) -> Stack {
    let Some(job) = &v.app.job else { return s };
    let st = job.lock().unwrap().clone();
    let (t, sub) = heading(&st, v.app.is_update());
    let frac = fraction(&st);
    let bar = paint_canvas(move |p, bar| {
        p.rect_filled(bar, 4.0, theme::BG_WIDGET);
        let mut fill = bar;
        fill.set_width(bar.width() * frac.clamp(0.01, 1.0));
        brand::paint_gradient_bar(p, fill);
    })
    .w_full()
    .h(px(8.0));
    let numbers = div()
        .flex()
        .items_center()
        .justify_between()
        .h(px(20.0))
        .child(label(format!("{} of {}", mb(st.done_bytes), mb(st.total_bytes)), &fonts::mono(11.5), theme::TEXT_DIM))
        .child(label(format!("{:.0} %", frac * 100.0), &fonts::mono(11.5), theme::TEXT));
    let mut log = Stack::new();
    if !st.finished && !st.current.is_empty() {
        log = log.add(text(format!("Copying {}", st.current), &fonts::mono(11.0), theme::TEXT));
    }
    for line in st.log.iter().rev().take(8).rev() {
        let row = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .min_h(px(20.0))
            .child(label(icons::CHECK, &fonts::regular(12.0), theme::METER_LOW))
            .child(label(line.clone(), &fonts::mono(11.0), theme::TEXT_DIM));
        log = log.add(row);
    }
    if let Some(e) = &st.error {
        log = log.space(4.0).add(text(e.clone(), &fonts::semibold(12.5), theme::MUTE));
    }
    title(s, t, sub)
        .add(bar)
        .space(8.0)
        .add(numbers)
        .space(14.0)
        .add(frame(theme::BG_DEEP, 12.0).min_h(px(170.0 + 24.0)).child(log.into_div()))
}
