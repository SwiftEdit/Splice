//! Pieces used by several GPUI panels: the media drag payload and the
//! speaker layout menu.

use super::EditorView;
use crate::layouts::Target;
use gpui::{div, prelude::*, px, Context, Entity, SharedString, Window};
use splice_core::{ChannelLayout, MediaId};
use splice_ui::gp::controls::MenuItem;
use splice_ui::gp::widgets::label;
use splice_ui::gp::{fonts, theme};

/// Media dragged from the media pool (or the source viewer, with its in/out
/// range) onto the timeline or a viewer. GPUI drag payload: start with
/// `.on_drag(DragMedia { .. }, |d, _, _, cx| cx.new(|_| d.clone()))`, accept
/// with `.on_drop(|d: &DragMedia, ..| ..)` or `cx.active_drag` checks.
#[derive(Clone, Debug)]
pub struct DragMedia {
    pub media: MediaId,
    pub range: Option<(i64, i64)>,
    /// Shown next to the cursor while dragging.
    pub name: SharedString,
}

impl Render for DragMedia {
    fn render(&mut self, _window: &mut Window, _cx: &mut Context<Self>) -> impl IntoElement {
        div()
            .px(px(6.0))
            .py(px(2.0))
            .rounded(px(4.0))
            .bg(theme::alpha(theme::BG_HEADER, 0.9))
            .border_1()
            .border_color(theme::LINE_SOFT)
            .child(label(self.name.clone(), &fonts::regular(11.5), theme::TEXT))
    }
}

/// The speaker layout menu (`Editor::layout_menu`): picking applies the
/// layout to `target`, "Custom…" opens the speaker layout designer.
pub fn layout_menu(view: &Entity<EditorView>, target: Target, current: Option<ChannelLayout>) -> Vec<MenuItem> {
    let view = view.clone();
    crate::gx::new_project::layout_items(current, move |pick| {
        let view = view.clone();
        Box::new(move |_, cx| {
            view.update(cx, |this, cx| {
                match pick {
                    // The Deliver page sets its layout quietly (as in egui).
                    crate::gx::new_project::LayoutPick::Layout(l) if target == Target::Export => this.e.deliver.settings.audio_layout = l,
                    crate::gx::new_project::LayoutPick::Layout(l) => this.e.apply_layout(target, l),
                    crate::gx::new_project::LayoutPick::Custom => this.e.designer.open(target, current.unwrap_or(ChannelLayout::Surround51)),
                }
                cx.notify();
            })
        })
    })
}
