use super::{frame, text, title, Stack};
use crate::gx::InstallerView;
use crate::steps::welcome::{facts, hint, NO_PAYLOAD};
use gpui::{div, prelude::*, px};
use splice_ui::gp::widgets::{label, label_fit};
use splice_ui::gp::{fonts, theme};

pub fn show(v: &mut InstallerView, s: Stack) -> Stack {
    let app = &v.app;
    let Some(p) = &app.payload else {
        return title(s, "Welcome", "This setup installs Splice on this computer.").add(text(NO_PAYLOAD, &fonts::body(), theme::MUTE));
    };
    let (t, sub, rows) = facts(app, p);
    // Two columns, 26 px apart, 12 px between rows (egui `Grid`).
    let mut keys = div().flex().flex_col().gap(px(12.0)).flex_none();
    let mut values = div().flex().flex_col().gap(px(12.0)).flex_1().min_w_0();
    for (k, val) in rows {
        keys = keys.child(label(k, &fonts::body(), theme::TEXT_DIM));
        values = values.child(label_fit(val, &fonts::body(), theme::TEXT));
    }
    let grid = frame(theme::BG_HEADER, 16.0).child(div().flex().gap(px(26.0)).child(keys).child(values));
    let s = title(s, t, sub).add(grid);
    if app.running {
        return s;
    }
    s.space(16.0).add(text(hint(app), &fonts::body(), theme::TEXT_DIM))
}
