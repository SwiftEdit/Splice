//! Top bar = window title bar: logo, File / Edit menus, panel toggles,
//! project name, window buttons. The empty space moves the window.

use super::EditorView;
use crate::editor::Page;
use gpui::{div, img, prelude::*, px, Context, Entity, Window};
use splice_ui::gp::controls::{editable_label, menu_button, MenuItem};
use splice_ui::gp::widgets::{label, tab_toggle, FontExt};
use splice_ui::gp::{brand, fonts, theme, window as chrome};
use splice_ui::icons;

pub const HEIGHT: f32 = 38.0;

pub fn show(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let e = &v.e;
    let view = cx.entity();
    let title = e.project.name.clone();
    let state = if e.dirty { "Edited" } else { "Saved" };
    let toggle = |id: &'static str, icon: &'static str, text: &'static str, on: bool, flip: fn(&mut EditorView)| {
        tab_toggle(id, icon, text, on).on_click(cx.listener(move |this, _, _, cx| {
            flip(this);
            cx.notify();
        }))
    };
    let left = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .pl(px(10.0))
        .child(img(brand::logo(window, 18.0)).size(px(18.0)))
        .child(div().w(px(-2.0)))
        .child(menu_button("menu-file", menu_label("File"), 260.0, file_menu(&view)))
        .child(menu_button("menu-edit", menu_label("Edit"), 240.0, edit_menu(&view)))
        .child(div().w(px(4.0)))
        .child(toggle("t-pool", icons::PHOTO_VIDEO, "Media Pool", e.show.pool, |v| v.e.show.pool = !v.e.show.pool))
        .child(toggle("t-fx", icons::WAND, "Effects", e.show.effects, |v| v.e.show.effects = !v.e.show.effects));
    let right = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .pr(px(8.0))
        .child(toggle("t-mixer", icons::ADJUSTMENTS, "Mixer", e.show.mixer, |v| v.e.show.mixer = !v.e.show.mixer))
        .child(toggle("t-insp", icons::ADJUST, "Inspector", e.show.inspector, |v| v.e.show.inspector = !v.e.show.inspector));
    div()
        .h(px(HEIGHT))
        .flex_none()
        .w_full()
        .relative()
        .bg(theme::BG)
        .border_b_1()
        .border_color(theme::LINE)
        .child(chrome::drag_area(div().id("topbar-drag").absolute().top_0().left_0().size_full(), true))
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                .justify_center()
                // Double-click the project name to rename the project.
                .child(editable_label("project-title", title, &fonts::semibold(13.0), theme::TEXT, {
                    let view = cx.entity();
                    move |t, _, cx| view.update(cx, |v, cx| {
                        v.e.rename_project(&t);
                        cx.notify();
                    })
                }).edit_width(240.0))
                .child(label(state, &fonts::regular(11.0), theme::TEXT_FAINT).ml(px(10.0)).mr(px(-10.0 - 34.0))),
        )
        .child(
            div()
                .absolute()
                .top_0()
                .left_0()
                .size_full()
                .flex()
                .items_center()
                // Menus and toggles block the drag area under them.
                .child(left.occlude())
                .child(div().flex_1())
                .child(right.occlude())
                .child(chrome::buttons(window, HEIGHT - 1.0, true)),
        )
}

fn menu_label(s: &str) -> gpui::Div {
    div().px(px(8.0)).py(px(3.0)).font_id(&fonts::regular(12.5)).text_color(theme::TEXT_DIM).child(s.to_string())
}

/// Menu command that runs `f` on the editor.
fn cmd(view: &Entity<EditorView>, icon: &str, text: &str, shortcut: &str, f: fn(&mut EditorView)) -> MenuItem {
    let view = view.clone();
    MenuItem::command(format!("{icon}  {text}"), shortcut, move |_, cx| {
        view.update(cx, |this, cx| {
            f(this);
            cx.notify();
        })
    })
}

fn file_menu(view: &Entity<EditorView>) -> impl FnOnce() -> Vec<MenuItem> + 'static {
    let view = view.clone();
    move || {
        vec![
            cmd(&view, icons::SAVE, "Save Project", "Ctrl+S", |v| v.e.save(false)),
            cmd(&view, icons::COPY, "Save Project As…", "Ctrl+Shift+S", |v| v.e.save(true)),
            cmd(&view, icons::PACKAGE, "Save Project with Media…", "", |v| v.e.save_with_media()),
            MenuItem::Note("Copies all video and audio files into the\nproject folder, to open it on another computer.".into()),
            cmd(&view, icons::DOWNLOAD, "Export Project…", "", |v| v.e.export_project_dialog()),
            MenuItem::Separator,
            cmd(&view, icons::IMPORT, "Import Media…", "Ctrl+I", |v| v.e.import_dialog()),
            cmd(&view, icons::EXPORT, "Export…", "", |v| v.e.page = Page::Deliver),
            MenuItem::Separator,
            cmd(&view, icons::SETTINGS, "Settings…", "", |v| v.e.settings_open = true),
            MenuItem::Separator,
            cmd(&view, icons::HOME, "Close Project", "", |v| v.e.close_project()),
        ]
    }
}

fn edit_menu(view: &Entity<EditorView>) -> impl FnOnce() -> Vec<MenuItem> + 'static {
    let view = view.clone();
    move || {
        vec![
            cmd(&view, icons::UNDO, "Undo", "Ctrl+Z", |v| v.e.undo()),
            cmd(&view, icons::REDO, "Redo", "Ctrl+Shift+Z", |v| v.e.redo()),
            MenuItem::Separator,
            cmd(&view, icons::BLADE, "Split at Playhead", "Ctrl+B", |v| v.e.split_at_playhead()),
            cmd(&view, icons::TRASH, "Delete", "Del", |v| v.e.delete_selection(false)),
            cmd(&view, icons::TRASH, "Ripple Delete", "Shift+Del", |v| v.e.delete_selection(true)),
            MenuItem::Separator,
            cmd(&view, icons::POINTER, "Select All", "Ctrl+A", |v| v.e.selection = v.e.project.timeline.clips.iter().map(|c| c.id).collect()),
        ]
    }
}
