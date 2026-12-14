//! The settings pages (GPUI version of `crate::editor::prefs::pages`).

use super::settings::{column, group, row, set_prefs, SettingsHost};
use crate::prefs::{Graphics, Prefs};
use gpui::{div, prelude::*, px, Entity, SharedString};
use splice_ui::gp::controls::{combo, drag_value, slider, MenuItem};
use splice_ui::gp::widgets::{checkbox, label, label_fit};
use splice_ui::gp::{fonts, theme};

/// Shown for live values while no project is open.
const NO_PROJECT: &str = "Shown while a project is open";

/// Page `page` (0..=5; the Keyboard page is drawn by `settings`).
pub fn show<H: SettingsHost>(v: &H, view: &Entity<H>, page: usize) -> gpui::Div {
    let p = v.prefs();
    let col = column();
    match page {
        0 => {
            let col = group(col, "PROJECTS");
            let col = row(col, "Open projects maximized", "The editor fills the screen when a project opens.", check(view, "open-max", p.open_maximized, |p| &mut p.open_maximized));
            let mins = |m: u32| if m == 0 { "Off".to_string() } else { format!("Every {m} min") };
            let items = [0, 1, 2, 5, 10, 15, 30].map(|m| (m, mins(m)));
            row(col, "Auto-save", "Saves projects that already have a file, to that same file.", choice(view, "autosave", p.autosave_minutes, &items, |p, m| p.autosave_minutes = m))
        }
        1 => {
            let col = group(col, "SIZE");
            let items = [0.8, 0.9, 1.0, 1.1, 1.25, 1.4, 1.5].map(|s: f32| (s, format!("{:.0} %", s * 100.0)));
            let col = row(col, "Interface size", "Scales all text, buttons and panels.", choice(view, "ui-scale", p.ui_scale, &items, |p, s| p.ui_scale = s));
            let col = row(
                col,
                "Track header width",
                "Width of the track names and controls left of the timeline.",
                num_slider(view, "header-width", p.header_width, 150.0..=340.0, " px", 0, |p, x| p.header_width = x),
            );
            let col = group(col, "GRAPHICS");
            let items = Graphics::ALL.map(|g| (g, g.label().to_string()));
            let col = row(col, "Graphics engine", "Toolkit that draws Splice. Takes effect after a restart.", choice(view, "graphics", p.graphics, &items, |p, g| p.graphics = g));
            let col = group(col, "STATUS BAR");
            row(col, "Show output info", "Master format and audio output, bottom right.", check(view, "status-info", p.status_info, |p| &mut p.status_info))
        }
        2 => {
            let col = group(col, "TRACK HEIGHT");
            let col = row(col, "Video tracks", "", num_slider(view, "video-h", p.video_track_h, 36.0..=160.0, " px", 0, |p, x| p.video_track_h = x));
            let col = row(col, "Audio tracks", "", num_slider(view, "audio-h", p.audio_track_h, 36.0..=160.0, " px", 0, |p, x| p.audio_track_h = x));
            let col = row(col, "Surround tracks", "", num_slider(view, "surround-h", p.surround_track_h, 48.0..=200.0, " px", 0, |p, x| p.surround_track_h = x));
            let col = group(col, "CLIPS");
            let col = row(col, "Thumbnails on video clips", "", check(view, "thumbs", p.thumbnails, |p| &mut p.thumbnails));
            let col = row(col, "Waveforms on audio clips", "", check(view, "waves", p.waveforms, |p| &mut p.waveforms));
            let col = group(col, "EDITING");
            let col = row(col, "Snapping (N)", "Clips snap to cuts, markers and the playhead.", check(view, "snapping", p.snapping, |p| &mut p.snapping));
            let col = row(col, "Follow the playhead", "The timeline scrolls along during playback.", check(view, "follow", p.follow_playhead, |p| &mut p.follow_playhead));
            row(col, "Buffer line under the ruler", "Green: ready to play. Red: still decoding.", check(view, "cache-line", p.cache_line, |p| &mut p.cache_line))
        }
        3 => {
            let col = group(col, "MOVING PICTURES");
            let col = row(
                col,
                "Snap when moving a picture",
                "Pictures snap to the centre lines and the frame edges. Hold Alt to move freely.",
                check(view, "viewer-snap", p.viewer_snap, |p| &mut p.viewer_snap),
            );
            let col = group(col, "GUIDES");
            row(col, "Safe area guides", "Action safe (93 %) and title safe (90 %) frames in the program viewer.", check(view, "safe-areas", p.safe_areas, |p| &mut p.safe_areas))
        }
        4 => playback(v, view, col),
        _ => audio(v, view, col),
    }
}

fn playback<H: SettingsHost>(v: &H, view: &Entity<H>, col: gpui::Div) -> gpui::Div {
    let p = v.prefs();
    let col = group(col, "MEMORY");
    let col = row(col, "RAM for decoded frames", "More RAM keeps more frames ready, so jumping around needs less decoding.", log_slider(view, p.cache_gb));
    let col = row(col, "Decode ahead", "How far ahead of the playhead frames are prepared.", num_slider(view, "lookahead", p.lookahead_secs, 1.0..=15.0, " s", 0, |p, x| p.lookahead_secs = x));
    let in_use = match v.engine() {
        Some(e) => {
            let stats = e.cache_stats();
            format!("{:.2} GB · {} frames", stats.bytes as f32 / (1u64 << 30) as f32, stats.frames)
        }
        None => NO_PROJECT.into(),
    };
    let col = row(col, "In use", "", label(in_use, &fonts::body(), theme::TEXT));
    let col = group(col, "QUALITY");
    let items = [360, 540, 720, 1080].map(|h| (h, format!("{h}p")));
    let col = row(
        col,
        "Preview resolution",
        "Applies the next time a project is opened. Export always uses full quality.",
        choice(view, "preview-res", p.preview_height, &items, |p, h| p.preview_height = h),
    );
    let threads = |n: u32| if n == 0 { "Automatic".to_string() } else { n.to_string() };
    let items = [0, 2, 3, 4, 6, 8, 12].map(|n| (n, threads(n)));
    row(col, "Decoder threads", "Applies the next time a project is opened.", choice(view, "threads", p.decode_threads, &items, |p, n| p.decode_threads = n))
}

fn audio<H: SettingsHost>(v: &H, view: &Entity<H>, col: gpui::Div) -> gpui::Div {
    let col = group(col, "SCRUBBING");
    let col = row(col, "Play audio while scrubbing", "You hear the sound while you drag the playhead.", check(view, "scrub-audio", v.prefs().scrub_audio, |p| &mut p.scrub_audio));
    let col = group(col, "OUTPUT");
    let (device, format) = match v.engine() {
        Some(e) => {
            let s = e.audio_status().clone();
            let format = if s.null_device { "No output".to_string() } else { format!("{} channels · {} kHz", s.channels, s.rate / 1000) };
            (s.device, format)
        }
        None => (NO_PROJECT.into(), NO_PROJECT.into()),
    };
    let col = row(col, "Device", "", div().flex_1().min_w_0().child(label_fit(device, &fonts::body(), theme::TEXT)));
    row(col, "Format", "", label(format, &fonts::body(), theme::TEXT))
}

/// egui `checkbox(&mut p.field, "")`.
fn check<H: SettingsHost>(view: &Entity<H>, id: &'static str, on: bool, field: fn(&mut Prefs) -> &mut bool) -> impl IntoElement {
    let f = set_prefs(view, move |p| {
        let b = field(p);
        *b = !*b;
    });
    checkbox(id, on, "").on_click(move |_, w, cx| f(w, cx))
}

/// egui `ComboBox` with `selectable_value`s (100 px wide).
fn choice<H: SettingsHost, T: Copy + PartialEq + 'static>(view: &Entity<H>, id: &'static str, current: T, items: &[(T, String)], set: fn(&mut Prefs, T)) -> impl IntoElement {
    let selected = items.iter().find(|(v, _)| *v == current).map(|(_, t)| t.clone()).unwrap_or_default();
    let items: Vec<(T, String)> = items.to_vec();
    let view = view.clone();
    combo(id, SharedString::from(selected), move || {
        items
            .into_iter()
            .map(|(v, text)| {
                let f = set_prefs(&view, move |p| set(p, v));
                MenuItem::item(text, v == current, move |w, cx| f(w, cx))
            })
            .collect()
    })
    .width(100.0)
}

/// egui `Slider` with `suffix` and `fixed_decimals`.
fn num_slider<H: SettingsHost>(view: &Entity<H>, id: &'static str, value: f32, range: std::ops::RangeInclusive<f64>, suffix: &'static str, decimals: usize, set: fn(&mut Prefs, f32)) -> impl IntoElement {
    let view = view.clone();
    let step = 10f64.powi(-(decimals as i32));
    slider(id, value as f64, range, move |x, w, cx| set_prefs(&view, move |p| set(p, x as f32))(w, cx)).suffix(suffix).decimals(decimals).step(step)
}

/// egui logarithmic `Slider` for "RAM for decoded frames" (0.25 – 32 GB).
fn log_slider<H: SettingsHost>(view: &Entity<H>, gb: f32) -> impl IntoElement {
    const LO: f64 = 0.25;
    const HI: f64 = 32.0;
    let t = ((gb as f64).clamp(LO, HI) / LO).ln() / (HI / LO).ln();
    let (v1, v2) = (view.clone(), view.clone());
    let rail = slider("cache-gb", t, 0.0..=1.0, move |t, w, cx| {
        let gb = ((LO * (HI / LO).powf(t)) * 100.0).round() / 100.0;
        set_prefs(&v1, move |p| p.cache_gb = gb as f32)(w, cx)
    })
    .show_value(false);
    let value = drag_value("cache-gb-value", gb as f64, LO..=HI, move |x, w, cx| set_prefs(&v2, move |p| p.cache_gb = x as f32)(w, cx)).decimals(2).suffix(" GB").speed(0.01);
    div().flex().items_center().gap(px(6.0)).child(rail).child(value)
}
