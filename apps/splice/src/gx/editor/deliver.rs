//! Deliver page: render the timeline to a file (GPUI version of
//! `crate::editor::deliver`). Settings on the left, the program viewer and
//! the timeline on the right.

mod parts;

use super::{pagebar, panel_frame, shared, timeline, topbar, viewer, EditorView};
use crate::editor::export::PRESETS;
use crate::editor::export_settings::{rate_hz_label, AUDIO_KBPS, VIDEO_KBPS};
use crate::editor::render;
use crate::layouts::Target;
use gpui::{div, prelude::*, px, Context, Window};
use splice_ui::gp::controls::{combo, splitter, MenuItem};
use splice_ui::gp::paint::paint_canvas;
use splice_ui::gp::widgets::{button, button_styled, label, prop_row, FontExt};
use splice_ui::gp::{fonts, theme, Align2, Vec2};
use splice_ui::icons;
use std::cell::Cell;

thread_local! {
    /// Height of the timeline under the viewer once the user dragged it
    /// (egui keeps panel sizes in its memory the same way).
    static TIMELINE_H: Cell<Option<f32>> = const { Cell::new(None) };
}

pub fn page(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let total_h = f32::from(window.viewport_size().height) - topbar::HEIGHT - pagebar::HEIGHT;
    let max_h = (total_h - 120.0).max(120.0);
    let tl_h = TIMELINE_H.get().unwrap_or(total_h * 0.42).clamp(120.0, max_h);
    let view = cx.entity();
    let right = div()
        .flex_1()
        .min_w_0()
        .h_full()
        .flex()
        .flex_col()
        .relative()
        .child(div().flex_1().min_h_0().child(panel_frame().size_full().child(viewer::show_single(v, window, cx, false))))
        .child(div().h(px(tl_h)).flex_none().child(panel_frame().size_full().child(timeline::show(v, window, cx))))
        .child(div().absolute().left_0().w_full().bottom(px(tl_h - 3.0)).h(px(6.0)).child(splitter("split-deliver-timeline", false, tl_h, -1.0, 120.0..=max_h, move |h, _, cx| {
            TIMELINE_H.set(Some(h));
            view.update(cx, |_, cx| cx.notify());
        })));
    div()
        .size_full()
        .flex()
        .bg(theme::LINE)
        .child(div().w(px(400.0)).flex_none().h_full().child(panel_frame().size_full().child(settings(v, window, cx))))
        .child(right)
}

/// egui `ui.add_space(n)` between two widgets of a column with 5 px item spacing.
fn space(n: f32) -> gpui::Div {
    div().h(px(n - 5.0)).flex_none()
}

fn settings(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let view = cx.entity();
    let header = paint_canvas(|p, r| {
        p.rect_filled(r, 0.0, theme::BG_HEADER);
        p.text(r.left_center() + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, format!("{}  Render Settings", icons::ROCKET), &fonts::semibold(12.0), theme::TEXT);
    })
    .absolute()
    .top_0()
    .left_0()
    .w_full()
    .h(px(30.0));
    v.e.deliver.settings.follow(&v.e.project);
    let s = &v.e.deliver.settings;
    let mut presets = div().flex().flex_col().gap(px(5.0));
    for (title, audio_only) in [("VIDEO", false), ("SOUND ONLY", true)] {
        let mut row = div().flex().flex_wrap().gap_x(px(6.0)).gap_y(px(5.0)).pl(px(10.0));
        for (i, preset) in PRESETS.iter().enumerate().filter(|(_, p)| p.audio_only == audio_only) {
            let on = s.preset == i;
            // egui keeps a button's own fill on hover and only adds the outline.
            let fill = if on { theme::ACCENT } else { theme::BG_WIDGET };
            let color = if on { gpui::black().into() } else { theme::TEXT };
            row = row.child(
                button_styled(("render-preset", i), preset.name, fill, color, fill, theme::LINE_SOFT)
                    .min_w(px(86.0))
                    .min_h(px(40.0))
                    .font_id(&fonts::regular(11.5))
                    .on_click(cx.listener(move |this, _, _, cx| {
                        this.e.deliver.settings.apply_preset(i);
                        cx.notify();
                    })),
            );
        }
        presets = presets.child(div().pl(px(10.0)).child(label(title, &fonts::semibold(10.0), theme::TEXT_FAINT))).child(row).child(space(9.0));
    }
    let file_name = parts::file_name_field(v, window, cx);
    let location = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(label(parts::elide(&s.folder.display().to_string(), 26), &fonts::body(), theme::TEXT_DIM))
        .child(button("render-browse", "Browse").on_click(cx.listener(|this, _, _, cx| parts::pick_folder(this, cx))));
    let resolution = {
        let (view, sizes, now) = (view.clone(), s.resolutions(), (s.width, s.height));
        combo("render-size", format!("{} × {}", s.width, s.height), move || {
            sizes
                .into_iter()
                .map(|r| {
                    let view = view.clone();
                    MenuItem::item(format!("{} × {}", r.0, r.1), r == now, move |_, cx| {
                        view.update(cx, |this, cx| {
                            this.e.deliver.settings.set_resolution(r);
                            cx.notify();
                        })
                    })
                })
                .collect()
        })
    };
    let video_rate = parts::rate_slider(&view, "render-vrate", s.video_kbps, VIDEO_KBPS, |s, k| s.video_kbps = k);
    let audio_rate = parts::rate_slider(&view, "render-arate", s.audio_kbps, AUDIO_KBPS, |s, k| s.audio_kbps = k);
    let sample_rate = {
        let (view, rates, now) = (view.clone(), s.sample_rates(), s.effective_sample_rate());
        combo("render-hz", rate_hz_label(now), move || {
            rates
                .into_iter()
                .map(|r| {
                    let view = view.clone();
                    MenuItem::item(rate_hz_label(r), r == now, move |_, cx| {
                        view.update(cx, |this, cx| {
                            this.e.deliver.settings.sample_rate = r;
                            cx.notify();
                        })
                    })
                })
                .collect()
        })
    };
    let current = s.audio_layout;
    let audio_text = format!("{}  ·  {}", crate::layouts::display_name(current), current.badge());
    let menu_view = view.clone();
    let audio = combo("render-audio", audio_text, move || shared::layout_menu(&menu_view, Target::Export, Some(current)));
    let body_label = |t: String| label(t, &fonts::body(), theme::TEXT);
    let busy = v.e.deliver.job.as_ref().is_some_and(|j| !j.finished());
    let action = if busy {
        button("render-cancel", format!("{}  Cancel Render", icons::CLOSE)).font_id(&fonts::semibold(13.0)).on_click(cx.listener(|this, _, _, cx| {
            if let Some(job) = &this.e.deliver.job {
                job.cancel();
            }
            cx.notify();
        }))
    } else {
        button_styled("render-start", format!("{}  Render", icons::ROCKET), theme::ACCENT, gpui::black().into(), theme::ACCENT, theme::LINE_SOFT)
            .font_id(&fonts::semibold(13.0))
            .on_click(cx.listener(|this, _, _, cx| {
                match render::start(&this.e.project, &this.e.deliver.settings) {
                    Ok(job) => this.e.deliver.job = Some(job),
                    Err(err) => this.e.toast(err),
                }
                cx.notify();
            }))
    };
    let progress = v.e.deliver.job.as_ref().map(|job| {
        let (progress, status) = job.progress();
        div().px(px(10.0)).child(parts::progress_bar(progress, status)).into_any_element()
    });
    let output = format!("Output file: {}", s.output_path().display());
    div()
        .size_full()
        .relative()
        .overflow_hidden()
        .child(header)
        .child(
            div()
                .flex()
                .flex_col()
                .gap(px(5.0))
                .pt(px(36.0))
                .child(presets)
                .child(prop_row("File name", file_name))
                .child(prop_row("Location", location))
                .child(prop_row("Format", body_label(s.format_label())))
                .when(!s.audio_only, |d| d.child(prop_row("Resolution", resolution)))
                .when(s.has_video_rate(), |d| d.child(prop_row("Video bitrate", video_rate)).child(parts::hint(s.video_hint())))
                .child(prop_row("Speakers", audio))
                .map(|d| if s.has_audio_rate() { d.child(prop_row("Audio bitrate", audio_rate)).child(parts::hint(s.audio_hint())) } else { d.child(parts::hint(&s.lossless_note())) })
                .child(prop_row("Sample rate", sample_rate))
                .child(parts::hint(s.sample_rate_hint()))
                .child(prop_row("File size", label(s.size_estimate(), &fonts::body(), theme::TEXT_DIM)))
                .child(space(14.0))
                .child(div().px(px(10.0)).child(action.w_full().h(px(36.0))))
                .child(space(10.0))
                .children(progress.into_iter().flat_map(|p| [p, space(10.0).into_any_element()]))
                .when(v.e.deliver.job.is_none(), |d| d.child(space(10.0)))
                .child(div().px(px(10.0)).font_id(&fonts::regular(10.5)).text_color(theme::TEXT_FAINT).child(output)),
        )
}
