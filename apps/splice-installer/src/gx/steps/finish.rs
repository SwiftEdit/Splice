use super::{text, Stack};
use crate::gx::InstallerView;
use gpui::{div, prelude::*, px, Context};
use splice_ui::gp::paint::paint_canvas;
use splice_ui::gp::widgets::checkbox;
use splice_ui::gp::{brand, fonts, theme, vec2, Align2, Rect, Vec2};
use splice_ui::icons;

pub fn show(v: &mut InstallerView, s: Stack, cx: &mut Context<InstallerView>) -> Stack {
    let logo = paint_canvas(|p, r| {
        let lr = Rect::from_center_size(r.center(), Vec2::splat(112.0));
        p.image(&brand::logo(), lr, 0.0);
        let badge = Rect::from_center_size(lr.right_bottom() - vec2(10.0, 10.0), Vec2::splat(30.0));
        p.circle_filled(badge.center(), 15.0, theme::BG_PANEL);
        p.text(badge.center(), Align2::CENTER_CENTER, icons::CIRCLE_CHECK, &fonts::regular(26.0), theme::METER_LOW);
    })
    .w_full()
    .h(px(120.0));
    let app = &v.app;
    let (title, verb) = if app.is_update() { ("Splice is up to date", "Updated to") } else { ("Splice is ready", "Installed") };
    let info = format!("{verb} version {} in {}", brand::version_label(), app.dir.display());
    let launch = checkbox("launch", app.choices.launch_after, "Launch Splice now").on_click(cx.listener(|this, _, _, cx| {
        this.app.choices.launch_after = !this.app.choices.launch_after;
        cx.notify();
    }));
    // egui `vertical_centered`: every row centred.
    s.space(30.0)
        .add(logo)
        .space(18.0)
        .add(text(title, &fonts::semibold(26.0), theme::TEXT).text_center())
        .space(4.0)
        .add(text(info, &fonts::body(), theme::TEXT_DIM).text_center())
        .space(22.0)
        .add(div().flex().justify_center().child(launch))
}
