use super::{title, Stack};
use crate::components::mb;
use crate::gx::InstallerView;
use gpui::{div, prelude::*, px, Context};
use splice_ui::gp::widgets::{button, label};
use splice_ui::gp::{fonts, theme};
use splice_ui::icons;

pub fn show(v: &mut InstallerView, s: Stack, cx: &mut Context<InstallerView>) -> Stack {
    let width = crate::SIZE[0] - 250.0 - 80.0;
    let browse = button("browse", format!("{}  Browse…", icons::FOLDER_OPEN)).min_w(px(100.0)).h(px(30.0)).on_click(cx.listener(|this, _, _, cx| {
        if let Some(d) = rfd::FileDialog::new().set_directory(&this.app.dir).pick_folder() {
            this.app.dir = d.join("Splice");
            let text = this.app.dir.display().to_string();
            this.dir_input.update(cx, |input, cx| input.set_text(text, cx));
            cx.notify();
        }
    }));
    let row = div().flex().items_center().gap(px(6.0)).h(px(30.0)).child(div().w(px(width - 110.0)).flex_none().child(v.dir_input.clone())).child(browse);
    let need = v.app.payload.as_ref().map(|p| v.app.choices.total(p)).unwrap_or(0);
    let info = div().flex().gap(px(20.0)).child(label("Space required", &fonts::body(), theme::TEXT_DIM)).child(label(mb(need), &fonts::body(), theme::TEXT));
    title(s, "Install Location", "Choose the folder Splice will be installed to.")
        .add(label("DESTINATION FOLDER", &fonts::semibold(10.5), theme::TEXT_FAINT))
        .space(4.0)
        .add(row)
        .space(18.0)
        .add(info)
}
