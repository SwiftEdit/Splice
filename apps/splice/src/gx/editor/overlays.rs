//! Windows and dialogs over the editor: Settings, Save with Media,
//! Speaker Layout designer (GPUI versions of `crate::editor::prefs`,
//! `crate::editor::package`, `crate::layouts::designer`).

#[path = "settings.rs"]
mod settings;
#[path = "settings_pages.rs"]
mod settings_pages;

use super::EditorView;
use gpui::{div, prelude::*, px, relative, AnyElement, Context, Window};
use splice_ui::gp::controls::modal;
use splice_ui::gp::widgets::{button, checkbox, label, primary_button, FontExt};
use splice_ui::gp::{fonts, theme};

/// Everything shown on top of the editor this frame (same order as egui).
pub fn show(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>) -> Vec<AnyElement> {
    // Shortcuts reach the editor only while it (or nothing) has the focus;
    // a text field that let go of it (Escape) hands it back here.
    if window.focused(cx).is_none() {
        window.focus(&v.focus, cx);
    }
    let mut out = Vec::new();
    if let Some((target, layout)) = crate::gx::designer::take_result(&mut v.e.designer) {
        v.e.apply_layout(target, layout);
    }
    out.extend(crate::gx::designer::render(&mut v.e.designer, window, cx));
    out.extend(package(v, cx));
    out.extend(export_dialog(v, cx));
    out.extend(settings::show(v, window, cx));
    out
}

/// "Saving project with media" progress window; finishes the job when the
/// copy thread is done (`Editor::package_progress`).
fn package(v: &mut EditorView, cx: &mut Context<EditorView>) -> Option<AnyElement> {
    let progress = v.e.package_progress()?;
    let view = cx.entity();
    let frac = progress.frac.clamp(0.0, 1.0);
    let bar = div()
        .relative()
        .w_full()
        .h(px(20.0))
        .rounded(px(10.0))
        .bg(theme::BG_DEEP)
        .overflow_hidden()
        .child(div().absolute().left_0().top_0().h_full().w(relative(frac)).rounded(px(10.0)).bg(theme::ACCENT))
        .child(
            div()
                .absolute()
                .left(px(6.0))
                .top_0()
                .h_full()
                .flex()
                .items_center()
                .child(label(format!("{}%", (frac * 100.0) as usize), &fonts::body(), theme::TEXT)),
        );
    let cancel = button("package-cancel", "Cancel").on_click(move |_, _, cx| view.update(cx, |this, _| this.e.cancel_package()));
    let body = div()
        .w(px(434.0))
        .p(px(6.0))
        .bg(theme::BG_HEADER)
        .border_1()
        .border_color(theme::LINE_SOFT)
        .rounded(px(6.0))
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .font_id(&fonts::body())
        .child(label(progress.title, &fonts::semibold(15.0), theme::TEXT).mb(px(4.0)))
        .child(label(progress.text, &fonts::body(), theme::TEXT_DIM))
        .child(div().h(px(5.0)).flex_none())
        .child(bar)
        .child(div().h(px(5.0)).flex_none())
        .child(div().flex().justify_end().child(cancel));
    // Like egui: a click outside does not close it.
    Some(modal("package-modal", body, |_, _| {}))
}

/// "Export Project" dialog (`crate::editor::project_export`).
fn export_dialog(v: &mut EditorView, cx: &mut Context<EditorView>) -> Option<AnyElement> {
    let d = v.e.export_dialog.as_ref()?;
    let (intro, option, hint) = d.texts(&v.e.project.name);
    let linked = d.options.linked_media;
    let mut body = div()
        .w(px(434.0))
        .p(px(6.0))
        .bg(theme::BG_HEADER)
        .border_1()
        .border_color(theme::LINE_SOFT)
        .rounded(px(6.0))
        .shadow_lg()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .font_id(&fonts::body())
        .child(label("Export Project", &fonts::semibold(15.0), theme::TEXT).mb(px(4.0)))
        .child(div().text_color(theme::TEXT_DIM).child(intro))
        .child(div().h(px(3.0)).flex_none());
    if let Some(option) = option {
        body = body.child(checkbox("export-linked", linked, &option).on_click(cx.listener(|this, _, _, cx| {
            if let Some(d) = &mut this.e.export_dialog {
                d.options.linked_media = !d.options.linked_media;
            }
            cx.notify();
        })));
    }
    let cancel = button("export-cancel", "Cancel").on_click(cx.listener(|this, _, _, cx| {
        this.e.export_dialog = None;
        cx.notify();
    }));
    let export = primary_button("export-go", "Export…").on_click(cx.listener(|this, _, _, cx| {
        this.e.start_project_export();
        cx.notify();
    }));
    body = body
        .child(div().font_id(&fonts::regular(11.0)).text_color(theme::TEXT_FAINT).child(hint))
        .child(div().h(px(7.0)).flex_none())
        .child(div().flex().justify_end().gap(px(6.0)).child(cancel).child(export));
    let view = cx.entity();
    Some(modal("export-modal", body, move |_, cx| view.update(cx, |this, cx| {
        this.e.export_dialog = None;
        cx.notify();
    })))
}
