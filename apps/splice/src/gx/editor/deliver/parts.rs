//! Pieces of the render settings: file name field, folder picker and the
//! progress bar (egui `ProgressBar` look).

use super::super::EditorView;
use gpui::{div, prelude::*, px, Context, Entity, Subscription, Window};
use splice_ui::gp::input::{InputEvent, TextInput};
use splice_ui::gp::paint::paint_canvas;
use crate::editor::export::ExportSettings;
use crate::editor::export_settings::{nearest, rate_label};
use splice_ui::gp::controls::slider;
use splice_ui::gp::widgets::{label, prop_row};
use splice_ui::gp::{fonts, theme, Align2, Rect, Vec2};

/// The file name text field (kept while the Deliver page is shown).
struct FileField {
    input: Entity<TextInput>,
    _changed: Subscription,
}

/// egui `TextEdit::singleline(&mut s.file_name).desired_width(200.0)`.
pub fn file_name_field(v: &EditorView, window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let name = v.e.deliver.settings.file_name.clone();
    let view = cx.entity();
    let field = window.use_keyed_state("render-file-name", cx, |_, cx| {
        let input = cx.new(|cx| TextInput::new(cx, name.clone()));
        let changed = cx.subscribe(&input, move |_, _, ev: &InputEvent, cx| {
            if let InputEvent::Changed(t) = ev {
                view.update(cx, |this, cx| {
                    this.e.deliver.settings.file_name = t.clone();
                    cx.notify();
                });
            }
        });
        FileField { input, _changed: changed }
    });
    let input = field.read(cx).input.clone();
    // Changed elsewhere (e.g. autopilot): show the current name.
    if input.read(cx).text() != name && !input.read(cx).is_focused(window) {
        input.update(cx, |i, cx| i.set_text(name, cx));
    }
    div().w(px(200.0)).flex_none().child(input)
}

/// "Browse": picks the output folder without blocking the UI thread.
pub fn pick_folder(this: &mut EditorView, cx: &mut Context<EditorView>) {
    let folder = this.e.deliver.settings.folder.clone();
    cx.spawn(async move |view, cx| {
        if let Some(dir) = rfd::AsyncFileDialog::new().set_directory(&folder).pick_folder().await {
            let _ = view.update(cx, |this, cx| {
                this.e.deliver.settings.folder = dir.path().to_path_buf();
                cx.notify();
            });
        }
    })
    .detach();
}

/// egui `ProgressBar` with text and accent fill: 20 px pill, the filled part
/// at least as wide as it is high, text left with 6 px inset.
pub fn progress_bar(progress: f32, status: String) -> impl IntoElement {
    paint_canvas(move |p, r| {
        let radius = r.height() / 2.0;
        p.rect_filled(r, radius, theme::BG_DEEP);
        let fill = Rect::from_min_size(r.min, Vec2::new((r.width() * progress.clamp(0.0, 1.0)).max(r.height()), r.height()));
        p.rect_filled(fill, radius, theme::ACCENT);
        p.text_fit(r.left_center() + Vec2::new(6.0, 0.0), Align2::LEFT_CENTER, &status, &fonts::body(), theme::TEXT, r.width() - 12.0);
    })
    .w_full()
    .h(px(20.0))
}

/// `crate::editor::media_pool::elide`: at most `n` characters, else cut with "…".
pub fn elide(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}

/// A bitrate slider stepping through `stops`, with the rate as text (as
/// the egui `rate_row`).
pub fn rate_slider(view: &Entity<EditorView>, id: &'static str, kbps: u32, stops: &'static [u32], set: fn(&mut ExportSettings, u32)) -> impl IntoElement {
    let i = nearest(stops, kbps);
    let view = view.clone();
    let rail = slider(id, i as f64, 0.0..=(stops.len() - 1) as f64, move |x, _, cx| {
        let k = stops[(x.round() as usize).min(stops.len() - 1)];
        view.update(cx, |this, cx| {
            set(&mut this.e.deliver.settings, k);
            cx.notify();
        })
    })
    .step(1.0)
    .show_value(false);
    div().flex().items_center().gap(px(6.0)).child(rail).child(label(rate_label(stops[i]), &fonts::body(), theme::TEXT))
}

/// Explanation under a setting (the egui `hint`).
pub fn hint(text: &str) -> impl IntoElement {
    prop_row("", label(text.to_string(), &fonts::regular(11.0), theme::TEXT_FAINT))
}
