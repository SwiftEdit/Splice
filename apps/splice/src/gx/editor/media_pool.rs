//! Media pool: bins, smart bins and thumbnail grid (GPUI version of
//! `crate::editor::media_pool`). Drag items to the timeline. The grid is a
//! `uniform_list` of rows, so only visible cards are built; thumbnails are
//! uploaded once per media (see `media_pool_card`).

use super::media_pool_card::{self, Menu};
use super::EditorView;
use crate::editor::builtin;
use crate::editor::media_pool::{visible, PoolState, Smart};
use gpui::{
    div, prelude::*, px, uniform_list, AnyElement, Context, Div, ElementId, Entity, RenderImage, SharedString, Stateful, UniformListScrollHandle,
    Window,
};
use splice_core::MediaId;
use splice_ui::gp::input::{InputEvent, TextInput};
use splice_ui::gp::paint::paint_canvas;
use splice_ui::gp::widgets::{icon_button, label, label_fit, with_tooltip};
use splice_ui::gp::{fonts, theme, Align2, Vec2};
use splice_ui::icons;
use std::collections::HashMap;
use std::rc::Rc;
use std::sync::Arc;

/// Card size and spacing of the grid (egui `horizontal_wrapped`, spacing 10).
pub const CARD: Vec2 = Vec2::new(112.0, 92.0);
pub const GAP: f32 = 10.0;

/// GPUI-only state of the pool (the shared part is `Editor::pool`).
#[derive(Default)]
pub struct PoolUi {
    search: Option<Entity<TextInput>>,
    scroll: UniformListScrollHandle,
    /// Thumbnail per media, keyed by the pixel buffer it was made from.
    pub(super) thumbs: HashMap<MediaId, (usize, Arc<RenderImage>)>,
    /// Waveform column peaks per media, keyed by the waveform.
    pub(super) waves: HashMap<MediaId, (usize, Rc<Vec<f32>>)>,
    pub(super) menu: Option<Menu>,
}

pub fn show(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let header = div()
        .h(px(30.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(6.0))
        .px(px(8.0))
        .bg(theme::BG_HEADER)
        .child(label(format!("{}  Media Pool", icons::PHOTO_VIDEO), &fonts::semibold(12.0), theme::TEXT))
        .child(div().flex_1())
        .child(search_field(v, window, cx))
        .child(icon_button("pool-import", icons::IMPORT, "Import media (Ctrl+I)", false).on_click(cx.listener(|this, _, _, cx| {
            this.e.import_dialog();
            cx.notify();
        })));
    let body = div()
        .flex_1()
        .min_h_0()
        .flex()
        .child(bin_list(v, cx))
        .child(div().flex_1().min_w_0().h_full().ml(px(1.0)).p(px(8.0)).child(grid(v, cx)));
    div().size_full().flex().flex_col().child(header).child(body).children(media_pool_card::context_menu(v, cx))
}

/// The search field (egui `TextEdit`, 20 px high, 130 px of text).
fn search_field(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let input = match &v.pool_ui.search {
        Some(input) => input.clone(),
        None => {
            let text = v.e.pool.search.clone();
            let input = cx.new(|cx| TextInput::new(cx, text).placeholder(format!("{} Search", icons::SEARCH)));
            cx.subscribe(&input, |this, _, ev: &InputEvent, cx| {
                if let InputEvent::Changed(t) = ev {
                    this.e.pool.search = t.clone();
                    cx.notify();
                }
            })
            .detach();
            v.pool_ui.search = Some(input.clone());
            input
        }
    };
    let _ = window;
    div().w(px(138.0)).flex_none().child(input)
}

/// Small uppercase section title of the sidebars ("BINS", "TOOLBOX").
pub fn section(text: &str) -> Div {
    label(text.to_string(), &fonts::semibold(10.0), theme::TEXT_FAINT)
}

/// Sidebar row: icon, text, optional count on the right.
pub fn sidebar_row(id: impl Into<ElementId>, icon: &'static str, text: &str, count: Option<usize>, active: bool) -> Stateful<Div> {
    let c = if active { theme::TEXT } else { theme::TEXT_DIM };
    let row = div().id(id).h(px(22.0)).w_full().flex_none().flex().items_center().rounded(px(3.0));
    let row = if active { row.bg(theme::BG_WIDGET) } else { row.hover(|s| s.bg(theme::BG_HOVER)) };
    row.child(label(icon, &fonts::regular(13.0), if active { theme::ACCENT } else { c }).ml(px(6.0)).w(px(18.0)).flex_none())
        .child(label_fit(SharedString::from(text.to_string()), &fonts::regular(11.5), c).flex_1().mr(px(4.0)))
        .when_some(count, |d, n| d.child(label(n.to_string(), &fonts::regular(10.0), theme::TEXT_FAINT).mr(px(6.0))))
}

fn bin_list(v: &mut EditorView, cx: &mut Context<EditorView>) -> Div {
    let e = &v.e;
    let mut col = div().w(px(124.0)).flex_none().h_full().bg(theme::BG).px(px(6.0)).py(px(8.0)).flex().flex_col().gap(px(5.0)).overflow_hidden().child(section("BINS"));
    for (i, bin) in e.project.bins.iter().enumerate() {
        let count = e.project.media.iter().filter(|m| (bin == "Master" && m.bin != builtin::BIN) || m.bin == *bin).count();
        let active = e.pool.smart.is_none() && e.pool.bin == *bin;
        let icon = if active { icons::FOLDER_OPEN } else { icons::FOLDER };
        let name = bin.clone();
        col = col.child(sidebar_row(("pool-bin", i), icon, bin, Some(count), active).on_click(cx.listener(move |this, _, _, cx| {
            this.e.pool.bin = name.clone();
            this.e.pool.smart = None;
            cx.notify();
        })));
    }
    col = col.child(section("SMART BINS").mt(px(10.0)));
    let smarts = [(Smart::Video, icons::MOVIE, "Video"), (Smart::Audio, icons::MUSIC, "Audio"), (Smart::Stills, icons::PHOTO, "Stills"), (Smart::Surround, icons::SPEAKER, "Surround")];
    for (i, (smart, icon, text)) in smarts.into_iter().enumerate() {
        let n = e.project.media.iter().filter(|m| visible(&PoolState { smart: Some(smart), ..Default::default() }, m)).count();
        col = col.child(sidebar_row(("pool-smart", i), icon, text, Some(n), e.pool.smart == Some(smart)).on_click(cx.listener(move |this, _, _, cx| {
            this.e.pool.smart = Some(smart);
            cx.notify();
        })));
    }
    col = col.child(section("LIBRARY").mt(px(10.0)));
    let active = e.pool.smart.is_none() && e.pool.bin == builtin::BIN;
    let row = sidebar_row("pool-builtin", icons::PACKAGE, builtin::BIN, Some(builtin::count()), active);
    col.child(with_tooltip(row, "Black, white, chroma colours, bars, tone, countdown and gradients").on_click(cx.listener(|this, _, _, cx| {
        this.e.open_builtin_bin();
        cx.notify();
    })))
}

fn columns(width: f32) -> usize {
    (((width + GAP) / (CARD.x + GAP)).floor() as usize).max(1)
}

fn grid(v: &mut EditorView, cx: &mut Context<EditorView>) -> AnyElement {
    let ids: Rc<Vec<MediaId>> = Rc::new(v.e.project.media.iter().filter(|m| visible(&v.e.pool, m)).map(|m| m.id).collect());
    let busy = v.e.assets.busy();
    if ids.is_empty() && !busy {
        return paint_canvas(|p, r| {
            p.text(r.center() - Vec2::new(0.0, 14.0), Align2::CENTER_CENTER, icons::IMPORT, &fonts::regular(30.0), theme::TEXT_FAINT);
            p.text(r.center() + Vec2::new(0.0, 16.0), Align2::CENTER_CENTER, "Drop media here or press Ctrl+I", &fonts::regular(12.0), theme::TEXT_FAINT);
        })
        .size_full()
        .into_any_element();
    }
    // Columns from the list width of the last layout (the row count is
    // needed before layout); a changed width redraws once more.
    let handle = v.pool_ui.scroll.clone();
    let width = |h: &UniformListScrollHandle| h.0.borrow().last_item_size.map(|s| f32::from(s.item.width)).unwrap_or(CARD.x);
    let cols = columns(width(&handle));
    let cells = ids.len() + busy as usize;
    let rows = cells.div_ceil(cols);
    let view = cx.entity();
    let h2 = handle.clone();
    uniform_list("pool-grid", rows, move |range, window, cx| {
        if columns(width(&h2)) != cols {
            let view = view.clone();
            window.on_next_frame(move |_, cx| view.update(cx, |_, cx| cx.notify()));
        }
        view.update(cx, |v, cx| range.map(|row| media_pool_card::row(v, &ids, row * cols..((row + 1) * cols).min(cells), window, cx)).collect::<Vec<_>>())
    })
    .track_scroll(&handle)
    .size_full()
    .into_any_element()
}
