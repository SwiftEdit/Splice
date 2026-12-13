//! The timeline panel (GPUI version of `crate::editor::timeline`): toolbar,
//! ruler with the big timecode, track headers, tracks with clips, scrollbar.
//!
//! The view state (`e.tl_view`: zoom, scroll, running clip drag) and all edit
//! logic are shared with the egui frontend; [`TimelineUi`] only holds what
//! GPUI needs between events (mouse press, open menu, drop hover, images).

mod clips;
mod headers;
mod interact;
mod layout;
mod menus;
mod ruler;
mod toolbar;

use super::shared::DragMedia;
use super::EditorView;
use crate::editor::timeline::layout::{rows, Geometry, RULER_H};
use gpui::{div, prelude::*, px, Context, MouseButton, Point, Pixels, RenderImage, Window};
use splice_core::TrackId;
use splice_ui::gp::{theme, Pos2};
use std::collections::HashMap;
use std::sync::Arc;

/// GPUI-only timeline state (one field on `EditorView`).
#[derive(Default)]
pub struct TimelineUi {
    /// Geometry of the last paint (for wheel, drops and header layout).
    geo: Option<Geometry>,
    /// Mouse button held on the ruler, tracks or scrollbar.
    press: Option<Press>,
    /// Open context menu.
    menu: Option<Menu>,
    /// Bumped whenever a menu opens, so a submenu survives its parent's close.
    menu_gen: u64,
    /// Media or effect dragged over the timeline, with the pointer.
    drop: Option<(Dropping, Pos2)>,
    /// Filmstrip tiles as GPU images, keyed by their pixel buffer.
    thumbs: HashMap<usize, Arc<RenderImage>>,
}

#[derive(Clone, Copy, PartialEq, Eq)]
enum Area {
    Ruler,
    Tracks,
    Scrollbar,
}

struct Press {
    area: Area,
    button: MouseButton,
    origin: Pos2,
    last: Pos2,
    clicks: usize,
    /// Moved beyond the click distance (egui "decidedly dragging").
    dragging: bool,
}

#[derive(Clone)]
enum Dropping {
    Media(DragMedia),
    Effect,
}

#[derive(Clone, Copy)]
enum MenuKind {
    /// Right click on the tracks: the clip menu (`e.tl_view.context_clip`) or the timeline menu.
    Tracks,
    Track(TrackId),
    ChannelFormat(TrackId),
    Speaker(TrackId),
    /// "Audio Track · other layout" submenu.
    NewTrackLayout,
}

struct Menu {
    pos: Point<Pixels>,
    kind: MenuKind,
}

impl TimelineUi {
    fn open_menu(&mut self, pos: Point<Pixels>, kind: MenuKind) {
        self.menu_gen += 1;
        self.menu = Some(Menu { pos, kind });
    }
}

pub fn show(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let header_w = v.e.prefs.header_width.clamp(150.0, 340.0);
    let row_list = rows(&v.e.project.timeline, &v.e.prefs);
    let view = cx.entity();
    let below = div()
        .flex_1()
        .min_h_0()
        .flex()
        .bg(theme::BG_DEEP)
        .child(
            div()
                .w(px(header_w))
                .flex_none()
                .h_full()
                .flex()
                .flex_col()
                .child(ruler::corner(&view).w_full().h(px(RULER_H)).flex_none())
                .child(headers::show(v, &row_list, window, cx)),
        )
        .child(interact::area(&view).flex_1().min_w_0().h_full());
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(toolbar::show(v, window, cx))
        .child(below)
        .children(menus::popup(v, &view))
}
