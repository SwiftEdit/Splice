use super::{hug, title, Stack};
use crate::components::{mb, Choices, Part};
use crate::gx::InstallerView;
use gpui::{canvas, div, prelude::*, px, Context, HitboxBehavior, Stateful};
use splice_ui::gp::paint::{self, Painter};
use splice_ui::gp::widgets::{checkbox, label};
use splice_ui::gp::{fonts, theme, vec2, Align2, Rect, Vec2};
use splice_ui::icons;

pub fn show(v: &mut InstallerView, s: Stack, cx: &mut Context<InstallerView>) -> Stack {
    let size = |part: Part| v.app.payload.as_ref().map(|p| p.size_of(|e| Part::of(e) == part)).unwrap_or(0);
    let (editor, ffmpeg) = (size(Part::Editor), size(Part::Ffmpeg));
    let has = ffmpeg > 0;
    let c = &v.app.choices;
    let ffmpeg_size = if has { mb(ffmpeg) } else { "uses system FFmpeg".into() };
    let ffmpeg_row = row("ffmpeg", c.ffmpeg, has, icons::CPU, "FFmpeg media engine", "Needed to open and render media. Skip if FFmpeg is installed system-wide.", ffmpeg_size);
    let ffmpeg_row = if has { toggle(ffmpeg_row, cx, |c| &mut c.ffmpeg) } else { ffmpeg_row };
    let menu = if cfg!(windows) { "Add to the Start menu" } else { "Add to the application menu" };
    let desktop = toggle(checkbox("desktop", c.desktop_shortcut, "Create a desktop shortcut"), cx, |c| &mut c.desktop_shortcut);
    let menu = toggle(checkbox("menu", c.menu_entry, menu), cx, |c| &mut c.menu_entry);
    let associate = toggle(checkbox("associate", c.associate, "Open .splice project files with Splice"), cx, |c| &mut c.associate);
    title(s, "Components", "The editor is always installed. FFmpeg is optional.")
        .add(row("editor", true, false, icons::MOVIE, "Splice editor", "The application itself (required)", mb(editor)))
        .add(ffmpeg_row)
        .space(10.0)
        .add(label("SHORTCUTS & INTEGRATION", &fonts::semibold(10.5), theme::TEXT_FAINT))
        .space(4.0)
        .add(hug(desktop))
        .add(hug(menu))
        .add(hug(associate))
}

/// Makes a click on `el` flip one of the choices.
fn toggle(el: Stateful<gpui::Div>, cx: &mut Context<InstallerView>, field: fn(&mut Choices) -> &mut bool) -> Stateful<gpui::Div> {
    el.on_click(cx.listener(move |this, _, _, cx| {
        let f = field(&mut this.app.choices);
        *f = !*f;
        cx.notify();
    }))
}

/// A component card, 52 px tall, with its checkbox, icon, texts and size.
fn row(id: &'static str, on: bool, enabled: bool, icon: &'static str, name: &'static str, desc: &'static str, size: String) -> Stateful<gpui::Div> {
    let paint = move |b: gpui::Bounds<gpui::Pixels>, hitbox: gpui::Hitbox, window: &mut gpui::Window, cx: &mut gpui::App| {
        let hovered = hitbox.is_hovered(window);
        let r = paint::rect(b).shrink2(Vec2::new(0.0, 3.0));
        let mut p = Painter::new(window, cx);
        p.rect_filled(r, 8.0, if hovered && enabled { theme::BG_HOVER } else { theme::BG_HEADER });
        let bx = Rect::from_center_size(r.left_center() + vec2(20.0, 0.0), Vec2::splat(18.0));
        p.rect(bx, 4.0, if on { theme::ACCENT } else { theme::BG_DEEP }, 1.0, theme::LINE_SOFT);
        if on {
            p.text(bx.center(), Align2::CENTER_CENTER, icons::CHECK, &fonts::semibold(12.0), gpui::black());
        }
        p.text(r.left_center() + vec2(44.0, 0.0), Align2::LEFT_CENTER, icon, &fonts::regular(17.0), theme::ACCENT);
        p.text(r.left_center() + vec2(72.0, -8.0), Align2::LEFT_CENTER, name, &fonts::semibold(13.0), if enabled { theme::TEXT } else { theme::TEXT_DIM });
        p.text(r.left_center() + vec2(72.0, 10.0), Align2::LEFT_CENTER, desc, &fonts::regular(11.5), theme::TEXT_FAINT);
        p.text(r.right_center() - vec2(14.0, 0.0), Align2::RIGHT_CENTER, size, &fonts::mono(11.0), theme::TEXT_DIM);
    };
    div().id(id).w_full().h(px(52.0)).flex_none().child(canvas(|b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal), paint).size_full())
}
