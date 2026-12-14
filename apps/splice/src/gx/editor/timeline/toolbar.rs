//! Timeline toolbar: tools, snapping, linked selection, undo / redo, split,
//! delete, add track, zoom (GPUI side of `crate::editor::timeline::toolbar`).

use super::super::EditorView;
use super::menus::{add_track_items, menu_trigger};
use crate::editor::{Editor, Tool};
use crate::editor::timeline::layout::TOOLBAR_H;
use gpui::{div, prelude::*, px, Context, Entity, Window};
use splice_ui::gp::controls::{editable_label, slider};
use splice_ui::gp::widgets::{icon_button, label, separator_v, with_tooltip, FontExt};
use splice_ui::gp::{fonts, theme};
use splice_ui::icons;

/// Icon button that runs `f` on the editor.
fn tool(view: &Entity<EditorView>, id: &'static str, icon: &'static str, tip: &str, active: bool, f: fn(&mut Editor)) -> impl IntoElement {
    let view = view.clone();
    icon_button(id, icon, tip, active).flex_none().on_click(move |_, _, cx| {
        view.update(cx, |this, cx| {
            f(&mut this.e);
            cx.notify();
        })
    })
}

/// "+ Add Track" button with the add-track menu (`compact`: just "+",
/// `full`: as wide as its parent).
pub fn add_track_button(v: &EditorView, view: &Entity<EditorView>, id: &'static str, full: bool, compact: bool) -> impl IntoElement {
    let text = if compact { icons::PLUS.to_string() } else { format!("{}  Add Track", icons::PLUS) };
    let btn = div()
        .flex()
        .items_center()
        .justify_center()
        .min_h(px(20.0))
        .px(px(8.0))
        .py(px(3.0))
        .rounded(px(4.0))
        .bg(theme::BG_HEADER)
        .border_1()
        .border_color(gpui::transparent_black())
        .hover(|s| s.bg(theme::BG_HOVER).border_color(theme::LINE_SOFT))
        .font_id(&fonts::regular(11.5))
        .text_color(theme::TEXT_DIM)
        .whitespace_nowrap()
        .child(text);
    let btn = if full { btn.w_full().h(px(22.0)) } else { btn };
    let (view, master) = (view.clone(), v.e.project.timeline.master_layout);
    let trigger = menu_trigger(id, btn, "Add a track".into(), if full { 24.0 } else { 22.0 }, move || add_track_items(&view, master));
    if full { div().w_full().child(trigger) } else { div().flex_none().child(trigger) }
}

pub fn show(v: &mut EditorView, _window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let view = cx.entity();
    let e = &v.e;
    // Narrow panels drop the title, then the zoom slider, so nothing overlaps.
    let w = v.tl.geo.map(|g| g.tracks.right() - g.headers.left()).unwrap_or(1000.0);
    let mut left = div().flex().items_center().gap(px(3.0)).min_w_0();
    if w > 740.0 {
        let name = e.project.timeline.name.clone();
        let rename = {
            let view = view.clone();
            move |t: String, _: &mut Window, cx: &mut gpui::App| view.update(cx, |v, cx| {
                v.e.rename_timeline(&t);
                cx.notify();
            })
        };
        // Double-click the name to rename the timeline.
        let title = div()
            .flex()
            .items_center()
            .gap(px(6.0))
            .min_w_0()
            .child(label(icons::TIMELINE, &fonts::semibold(12.0), theme::TEXT))
            .child(editable_label("tl-title", name.clone(), &fonts::semibold(12.0), theme::TEXT, rename).edit_width(200.0));
        left = left.child(with_tooltip(div().id("tl-title-tip").min_w_0().child(title), &format!("{name} (double-click to rename)"))).child(div().w(px(14.0)).flex_none());
    }
    left = left
        .child(tool(&view, "tl-select", icons::POINTER, "Selection mode (A)", e.tool == Tool::Select, |e| e.tool = Tool::Select))
        .child(tool(&view, "tl-blade", icons::BLADE, "Blade edit mode (B)", e.tool == Tool::Blade, |e| e.tool = Tool::Blade))
        .child(separator_v())
        .child(tool(&view, "tl-snap", icons::MAGNET, "Snapping (N)", e.prefs.snapping, |e| e.prefs.snapping = !e.prefs.snapping))
        .child(tool(&view, "tl-link", icons::LINK, "Linked selection", e.linked_selection, |e| e.linked_selection = !e.linked_selection))
        .child(separator_v())
        .child(tool(&view, "tl-undo", icons::UNDO, "Undo (Ctrl+Z)", false, |e| e.undo()))
        .child(tool(&view, "tl-redo", icons::REDO, "Redo (Ctrl+Shift+Z)", false, |e| e.redo()))
        .child(separator_v())
        .child(tool(&view, "tl-split", icons::CUT_PAGE, "Split at playhead (Ctrl+B)", false, |e| e.split_at_playhead()))
        .child(tool(&view, "tl-delete", icons::TRASH, "Delete (Del) · Ripple delete (Shift+Del)", false, |e| e.delete_selection(false)));

    let mut right = div().flex().flex_none().items_center().gap(px(3.0));
    right = right
        .child(add_track_button(v, &view, "tl-add-track", false, w < 660.0))
        .child(separator_v())
        .child(tool(&view, "tl-zoom-out", icons::ZOOM_OUT, "Zoom out (Ctrl −)", false, |e| e.tl_view.zoom_by(1.0 / 1.4)));
    if w > 580.0 {
        let vz = view.clone();
        let z = v.e.tl_view.ppf.ln() as f64;
        right = right.child(
            slider("tl-zoom", z, (0.02f32.ln() as f64)..=(60f32.ln() as f64), move |z, _, cx| {
                vz.update(cx, |this, cx| {
                    this.e.tl_view.ppf = (z as f32).exp();
                    cx.notify();
                })
            })
            .width(90.0)
            .show_value(false),
        );
    }
    let width = v.tl.geo.map(|g| g.tracks.width()).unwrap_or(w);
    let vf = view.clone();
    right = right
        .child(tool(&view, "tl-zoom-in", icons::ZOOM_IN, "Zoom in (Ctrl +)", false, |e| e.tl_view.zoom_by(1.4)))
        .child(icon_button("tl-fit", icons::FIT, "Zoom to fit", false).flex_none().on_click(move |_, _, cx| {
            vf.update(cx, |this, cx| {
                this.e.tl_view.fit(&this.e.project.timeline, width);
                cx.notify();
            })
        }));

    div()
        .h(px(TOOLBAR_H))
        .flex_none()
        .w_full()
        .flex()
        .items_center()
        .px(px(10.0))
        .py(px(4.0))
        .gap(px(3.0))
        .bg(theme::BG_HEADER)
        .border_b_1()
        .border_color(theme::LINE)
        .child(left)
        .child(div().flex_1())
        .child(right)
}
