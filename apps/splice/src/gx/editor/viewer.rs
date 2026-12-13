//! Source and program viewers with transport controls (GPUI version of
//! `crate::editor::viewer`). Header, picture and scrub bar are one custom-
//! drawn canvas (`viewer_canvas`); the transport row is made of widgets.

use super::compositor::{ProgramImage, SourceImage};
use super::shared::DragMedia;
use super::{viewer_canvas, EditorView};
use crate::editor::viewer::source_range;
use gpui::{div, prelude::*, px, Context, Window};
use splice_core::MediaKind;
use splice_ui::gp::paint::measure;
use splice_ui::gp::widgets::{button, icon_button_sized, label, label_fit, tooltip};
use splice_ui::gp::{fonts, theme};
use splice_ui::icons;

pub const HEADER: f32 = 28.0;
pub const SCRUB: f32 = 16.0;
const TRANSPORT: f32 = 34.0;

/// What the viewers keep between frames (images, drags).
#[derive(Default)]
pub struct ViewerState {
    pub(super) program: ProgramImage,
    pub(super) source: SourceImage,
    /// Scrub bar held: (program viewer?, frame).
    pub(super) scrub: Option<(bool, i64)>,
    pub(super) xform: Option<viewer_canvas::XformDrag>,
    /// The source picture is being dragged out (grab cursor).
    pub(super) source_drag: bool,
    /// Width of the source viewer when it was last painted.
    pub(super) source_w: f32,
}

/// Source and program viewer side by side (Edit page).
pub fn show_dual(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    // 2 px line between the halves (egui: centre ± 1).
    div()
        .size_full()
        .flex()
        .gap(px(2.0))
        .bg(theme::LINE)
        .child(div().flex_1().min_w_0().h_full().bg(theme::BG_PANEL).child(viewer(v, window, cx, true)))
        .child(div().flex_1().min_w_0().h_full().bg(theme::BG_PANEL).child(viewer(v, window, cx, false)))
}

/// One viewer: the source viewer (`source`) or the program viewer.
pub fn show_single(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>, source: bool) -> impl IntoElement {
    viewer(v, window, cx, source)
}

fn viewer(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>, source: bool) -> gpui::Div {
    let view = cx.entity();
    let canvas = if source { viewer_canvas::source(&view) } else { viewer_canvas::program(&view) };
    let transport = if source { source_transport(v, window, cx) } else { program_transport(v, cx) };
    let mut el = div()
        .size_full()
        .relative()
        .flex()
        .flex_col()
        .child(canvas.w_full().flex_1().min_h_0())
        .child(div().h(px(TRANSPORT)).flex_none().w_full().child(transport));
    // Drag the source picture onto the timeline.
    if let Some(info) = v.e.source.media.and_then(|m| v.e.project.media(m)).filter(|_| source) {
        let payload = DragMedia { media: info.id, range: source_range(&v.e), name: info.name.clone().into() };
        let started = view.clone();
        el = el.child(
            div()
                .id("source-drag")
                .absolute()
                .left_0()
                .w_full()
                .top(px(HEADER))
                .bottom(px(SCRUB + TRANSPORT))
                .on_drag(payload, move |d, _, _, cx| {
                    started.update(cx, |this, _| this.viewer.source_drag = true);
                    cx.new(|_| d.clone())
                }),
        );
    }
    el
}

fn source_transport(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>) -> gpui::Div {
    let row = div().size_full().px(px(8.0)).py(px(5.0)).flex().items_center().gap(px(6.0));
    let Some(info) = v.e.source.media.and_then(|m| v.e.project.media(m)).cloned() else { return row };
    let max = info.default_frames(v.e.project.timeline.rate);
    let id = info.id;
    let has = (v.e.source.mark_in.is_some(), v.e.source.mark_out.is_some());
    let append_text = format!("{} Append", icons::ARROW_RIGHT);
    let insert_text = format!("{} Insert", icons::PLUS);
    let kind = match info.kind {
        MediaKind::Video => format!("{} · {} fps", info.resolution_label(), info.fps.map(|f| f.label()).unwrap_or_default()),
        MediaKind::Image => format!("Still · {}", info.resolution_label()),
        MediaKind::Audio => format!("Audio · {}", info.audio_layout().name()),
    };
    // egui shows the media kind only when more than 150 px are left for it.
    let font = fonts::body();
    let buttons = measure(window, &append_text, &font).x + measure(window, &insert_text, &font).x + 32.0;
    let room = v.viewer.source_w - 16.0 - (4.0 * 24.0 + 4.0 * 6.0) - buttons - 12.0;
    row.child(icon_button_sized("src-start", icons::SKIP_BACK, "Go to start", false, 24.0, 15.0).on_click(cx.listener(|this, _, _, cx| {
        this.e.source.frame = 0;
        cx.notify();
    })))
    .child(icon_button_sized("src-in", "{", "Mark in (I)", has.0, 24.0, 15.0).on_click(cx.listener(|this, _, _, cx| {
        this.e.source.mark_in = Some(this.e.source.frame);
        cx.notify();
    })))
    .child(icon_button_sized("src-out", "}", "Mark out (O)", has.1, 24.0, 15.0).on_click(cx.listener(|this, _, _, cx| {
        this.e.source.mark_out = Some(this.e.source.frame);
        cx.notify();
    })))
    .child(icon_button_sized("src-end", icons::SKIP_FORWARD, "Go to end", false, 24.0, 15.0).on_click(cx.listener(move |this, _, _, cx| {
        this.e.source.frame = max - 1;
        cx.notify();
    })))
    .child(
        div()
            .flex_1()
            .min_w_0()
            .flex()
            .justify_end()
            .when(room > 150.0, |d| d.child(label_fit(kind, &fonts::regular(11.0), theme::TEXT_FAINT))),
    )
    .child(button("src-insert", insert_text).tooltip(tooltip("Overwrite at playhead (F9)")).on_click(cx.listener(move |this, _, _, cx| {
        let r = source_range(&this.e);
        let ph = this.e.playhead();
        this.e.insert_media(id, None, ph, r);
        cx.notify();
    })))
    .child(button("src-append", append_text).tooltip(tooltip("Append to timeline end (F12)")).on_click(cx.listener(move |this, _, _, cx| {
        let r = source_range(&this.e);
        this.e.append_media(id, r);
        cx.notify();
    })))
}

fn program_transport(v: &mut EditorView, cx: &mut Context<EditorView>) -> gpui::Div {
    let playing = v.e.engine.is_playing();
    let speed = v.e.engine.speed();
    let play_icon = if playing && speed > 0 { icons::PAUSE } else { icons::PLAY };
    // egui: buttons start 120 px left of the centre (never left of the edge).
    let group = div()
        .flex_none()
        .w(px(240.0))
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(icon_button_sized("pgm-start", icons::SKIP_BACK, "Go to start (Home)", false, 26.0, 16.0).on_click(cx.listener(|this, _, _, cx| {
            this.e.engine.seek(0);
            cx.notify();
        })))
        .child(icon_button_sized("pgm-prev", icons::PREV, "Previous edit (↑)", false, 26.0, 16.0).on_click(cx.listener(|this, _, _, cx| {
            let ph = this.e.playhead();
            if let Some(p) = this.e.project.timeline.snap_points(&[]).iter().rev().find(|p| **p < ph) {
                this.e.engine.seek(*p);
            }
            cx.notify();
        })))
        .child(icon_button_sized("pgm-stop", icons::STOP, "Stop (K)", false, 26.0, 16.0).on_click(cx.listener(|this, _, _, cx| {
            this.e.engine.pause();
            cx.notify();
        })))
        .child(icon_button_sized("pgm-play", play_icon, "Play / Pause (Space)", playing && speed > 0, 26.0, 18.0).on_click(cx.listener(|this, _, _, cx| {
            this.e.engine.toggle();
            cx.notify();
        })))
        .child(icon_button_sized("pgm-next", icons::NEXT, "Next edit (↓)", false, 26.0, 16.0).on_click(cx.listener(|this, _, _, cx| {
            let ph = this.e.playhead();
            if let Some(p) = this.e.project.timeline.snap_points(&[]).iter().find(|p| **p > ph) {
                this.e.engine.seek(*p);
            }
            cx.notify();
        })))
        .child(icon_button_sized("pgm-end", icons::SKIP_FORWARD, "Go to end (End)", false, 26.0, 16.0).on_click(cx.listener(|this, _, _, cx| {
            this.e.engine.seek(this.e.project.timeline.duration());
            cx.notify();
        })))
        .when(speed.abs() > 1 && playing, |d| d.child(label(format!("{speed}×"), &fonts::mono(11.0), theme::ACCENT)));
    div()
        .size_full()
        .px(px(8.0))
        .py(px(4.0))
        .flex()
        .items_center()
        .child(div().flex_1().flex_basis(px(0.0)))
        .child(group)
        .child(div().flex_1().flex_basis(px(0.0)))
}
