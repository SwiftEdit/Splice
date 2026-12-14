//! Mixer: one channel strip per audio track plus the master bus, with
//! per-channel meters (GPUI version of `crate::editor::mixer`). Each strip
//! is one canvas (meters, fader, texts), so meters cost no elements per
//! segment while they move every frame.

mod fader;

use super::{editor_canvas, interactive_canvas, EditorView};
use fader::{FaderDrag, Outcome};
use gpui::{div, prelude::*, px, Context, Entity, Window};
use splice_core::{ChannelLayout, TrackId, TrackKind};
use splice_ui::gp::paint::Painter;
use splice_ui::gp::widgets::{label, letter_toggle, paint_meter};
use splice_ui::gp::{fonts, theme, Align2, Pos2, Rect, Vec2};
use splice_ui::icons;

/// `full`: the wide mixer of the Audio page.
pub fn show(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>, full: bool) -> impl IntoElement {
    let wide = full;
    let view = cx.entity();
    let header = editor_canvas(&view, |v, p, r| {
        p.rect_filled(r, 0.0, theme::BG_HEADER);
        p.text(r.left_center() + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, format!("{}  Mixer", icons::ADJUSTMENTS), &fonts::semibold(12.0), theme::TEXT);
        let fmt = format!("Main · {}", crate::layouts::display_name(v.e.project.timeline.master_layout));
        p.text(r.right_center() - Vec2::new(10.0, 0.0), Align2::RIGHT_CENTER, fmt, &fonts::regular(11.0), theme::TEXT_DIM);
    })
    .w_full()
    .h(px(30.0))
    .flex_none();
    let strip_w = if wide { 74.0 } else { 54.0 };
    let tracks: Vec<TrackId> = v.e.project.timeline.tracks_of(TrackKind::Audio).map(|t| t.id).collect();
    let master_layout = v.e.project.timeline.master_layout;
    let master_w = (master_layout.channels() as f32 * if wide { 15.0 } else { 12.0 } + 44.0).max(strip_w + 10.0);
    let mut strips = div().id("mixer-strips").flex_1().min_w_0().h_full().mr(px(1.0)).pb(px(4.0)).flex().gap(px(1.0)).overflow_x_scroll();
    // egui places each strip's M/S row with `ui.put`, which moves the layout
    // cursor only to that row's right edge: the next strip starts there and
    // covers the rest of this one. Same overlap here.
    let overlap = strip_w - (strip_w + 40.0) / 2.0;
    for (i, id) in tracks.iter().enumerate() {
        let last = i + 1 == tracks.len();
        strips = strips.child(div().flex_none().h_full().when(!last, |d| d.mr(px(-overlap))).child(strip(v, &view, window, cx, *id, strip_w, wide)));
    }
    if tracks.is_empty() {
        strips = strips.child(label("No audio tracks", &fonts::body(), theme::TEXT_FAINT));
    }
    let drag = window.use_keyed_state("mixer-master-fader", cx, |_, _| FaderDrag::default());
    let (d1, d2) = (drag.clone(), drag);
    let master = interactive_canvas(
        &view,
        move |v, p, r, _| master_strip(v, p, r, wide, &d1),
        move |v, ev, r, _, cx| {
            let fr = master_geom(r, v.e.project.timeline.master_layout, wide).1;
            match fader::input(&d2, fr, ev, cx) {
                Outcome::Set(db) => {
                    v.e.edit_live("Master Gain", |tl| tl.master_gain_db = db);
                    true
                }
                Outcome::Redraw => true,
                Outcome::Nothing => false,
            }
        },
    )
    .w(px(master_w))
    .h_full()
    .flex_none();
    div()
        .size_full()
        .flex()
        .flex_col()
        .child(header)
        .child(div().flex_1().min_h_0().mt(px(1.0)).flex().child(strips).child(master))
}

/// Meter top, meter height, meter width and the fader rect of a track strip.
fn strip_geom(r: Rect, channels: usize, wide: bool) -> (f32, f32, f32, Rect) {
    let meter_top = r.top() + 40.0;
    let meter_h = (r.height() - 40.0 - 70.0).max(40.0);
    let mw = if wide { 6.0 } else { 4.0 };
    let mx = r.left() + 8.0;
    let meters_w = channels as f32 * (mw + 1.0);
    let fader = Rect::from_min_max(Pos2::new(mx + meters_w + 4.0, meter_top), Pos2::new(r.right() - 4.0, meter_top + meter_h));
    (meter_top, meter_h, mw, fader)
}

fn strip(v: &EditorView, view: &Entity<EditorView>, window: &mut Window, cx: &mut Context<EditorView>, id: TrackId, w: f32, wide: bool) -> impl IntoElement {
    let (muted, solo) = v.e.project.timeline.track(id).map(|t| (t.muted, t.solo)).unwrap_or_default();
    let drag = window.use_keyed_state(("mixer-fader", id.0 as usize), cx, |_, _| FaderDrag::default());
    let (d1, d2) = (drag.clone(), drag);
    let canvas = interactive_canvas(
        view,
        move |v, p, r, _| paint_strip(v, p, r, id, wide, &d1),
        move |v, ev, r, _, cx| {
            let Some(n) = v.e.project.timeline.track(id).map(|t| t.layout.channels()) else { return false };
            match fader::input(&d2, strip_geom(r, n, wide).3, ev, cx) {
                Outcome::Set(db) => {
                    v.e.edit_live("Track Gain", |tl| {
                        if let Some(t) = tl.track_mut(id) {
                            t.gain_db = db;
                        }
                    });
                    true
                }
                Outcome::Redraw => true,
                Outcome::Nothing => false,
            }
        },
    )
    .size_full();
    // M / S: a 40 × 16 row centred 38 px above the strip bottom (as egui).
    let toggles = div()
        .absolute()
        .left_0()
        .w_full()
        .bottom(px(30.0))
        .h(px(16.0))
        .flex()
        .justify_center()
        .gap(px(4.0))
        .child(letter_toggle(("mixer-mute", id.0 as usize), "M", muted, theme::MUTE, "Mute").on_click(cx.listener(move |this, _, _, cx| {
            this.e.edit("Mute", |tl| tl.track_mut(id).into_iter().for_each(|t| t.muted = !t.muted));
            cx.notify();
        })))
        .child(letter_toggle(("mixer-solo", id.0 as usize), "S", solo, theme::SOLO, "Solo").on_click(cx.listener(move |this, _, _, cx| {
            this.e.edit("Solo", |tl| tl.track_mut(id).into_iter().for_each(|t| t.solo = !t.solo));
            cx.notify();
        })));
    div().relative().w(px(w)).h_full().flex_none().child(canvas).child(toggles)
}

fn paint_strip(v: &mut EditorView, p: &mut Painter, r: Rect, id: TrackId, wide: bool, drag: &Entity<FaderDrag>) {
    let tl = &v.e.project.timeline;
    let Some(track) = tl.track(id) else { return };
    p.rect_filled(r, 0.0, theme::BG);
    // Header: A1 + layout badge
    p.text(Pos2::new(r.center().x, r.top() + 12.0), Align2::CENTER_CENTER, tl.track_label(id), &fonts::semibold(12.0), theme::TEXT);
    let routed = track.routed(tl.master_layout);
    let badge_c = if track.layout.is_surround() || routed.is_some() { theme::ACCENT } else { theme::TEXT_DIM };
    let badge = routed.map(|sp| format!("→ {}", sp.label)).unwrap_or_else(|| track.layout.badge());
    p.text(Pos2::new(r.center().x, r.top() + 27.0), Align2::CENTER_CENTER, badge, &fonts::mono(9.5), badge_c);
    // Meters + fader
    let n = track.layout.channels();
    let (meter_top, meter_h, mw, fader_rect) = strip_geom(r, n, wide);
    let levels = v.e.meters.track(id);
    let mx = r.left() + 8.0;
    for ch in 0..n {
        let mr = Rect::from_min_size(Pos2::new(mx + ch as f32 * (mw + 1.0), meter_top), Vec2::new(mw, meter_h));
        paint_meter(p, mr, levels.get(ch).copied().unwrap_or(0.0));
    }
    fader::paint(p, fader_rect, track.gain_db, drag);
    // dB readout (M / S are elements on top) and name
    let y = meter_top + meter_h + 12.0;
    p.text(Pos2::new(r.center().x, y), Align2::CENTER_CENTER, format!("{:+.1}", track.gain_db), &fonts::mono(10.0), theme::TEXT_DIM);
    p.text(Pos2::new(r.center().x, r.bottom() - 10.0), Align2::CENTER_CENTER, elide(&track.name, 9), &fonts::regular(10.0), theme::TEXT_FAINT);
}

/// Left edge of the master meters and the master fader rect.
fn master_geom(r: Rect, layout: ChannelLayout, wide: bool) -> (f32, Rect) {
    let meter_top = r.top() + 40.0;
    let meter_h = (r.height() - 40.0 - 62.0).max(40.0);
    let mw = if wide { 13.0 } else { 10.0 };
    let total = layout.channels() as f32 * (mw + 2.0);
    let fader_w = 18.0;
    let x0 = r.left() + ((r.width() - total - fader_w - 6.0) / 2.0).max(4.0);
    (x0, Rect::from_min_size(Pos2::new(x0 + total + 6.0, meter_top), Vec2::new(fader_w, meter_h)))
}

fn master_strip(v: &mut EditorView, p: &mut Painter, r: Rect, wide: bool, drag: &Entity<FaderDrag>) {
    let layout = v.e.project.timeline.master_layout;
    p.rect_filled(r, 0.0, theme::BG_HEADER);
    p.line_segment([r.left_top(), r.left_bottom()], 1.0, theme::LINE);
    p.text(Pos2::new(r.center().x, r.top() + 12.0), Align2::CENTER_CENTER, "Main 1", &fonts::semibold(12.0), theme::ACCENT);
    p.text(Pos2::new(r.center().x, r.top() + 27.0), Align2::CENTER_CENTER, layout.badge(), &fonts::mono(9.5), theme::ACCENT);
    let (x0, fr) = master_geom(r, layout, wide);
    let (meter_top, meter_h) = (fr.top(), fr.height());
    let mw = if wide { 13.0 } else { 10.0 };
    let speakers = layout.speakers();
    let label_font = fonts::mono(if wide { 8.5 } else { 7.0 });
    for (ch, label) in layout.labels().iter().enumerate() {
        let mr = Rect::from_min_size(Pos2::new(x0 + ch as f32 * (mw + 2.0), meter_top), Vec2::new(mw, meter_h));
        paint_meter(p, mr, v.e.meters.master.get(ch).copied().unwrap_or(0.0));
        // Long labels (Ltf, LFE …) alternate between two rows so they never overlap.
        let stagger = if label.len() > 2 && ch % 2 == 1 { 9.0 } else { 0.0 };
        let color = match speakers.get(ch) {
            Some(s) if s.top => theme::ACCENT_HOT,
            Some(s) if s.is_lfe() => theme::SOLO,
            _ => theme::TEXT_DIM,
        };
        p.text(Pos2::new(mr.center().x, mr.bottom() + 8.0 + stagger), Align2::CENTER_CENTER, *label, &label_font, color);
    }
    let gain = v.e.project.timeline.master_gain_db;
    fader::paint(p, fr, gain, drag);
    let peak = v.e.meters.master.iter().copied().fold(0.0, f32::max);
    let peak_db = if peak > 1e-5 { 20.0 * peak.log10() } else { -96.0 };
    let y = meter_top + meter_h + 26.0;
    p.text(Pos2::new(r.center().x, y), Align2::CENTER_CENTER, format!("{gain:+.1} dB"), &fonts::mono(10.0), theme::TEXT_DIM);
    let pk_col = if peak_db > -1.0 { theme::METER_HIGH } else { theme::TEXT_FAINT };
    let pk = if peak_db < -90.0 { "-∞".to_string() } else { format!("pk {peak_db:.1}") };
    p.text(Pos2::new(r.center().x, y + 16.0), Align2::CENTER_CENTER, pk, &fonts::mono(9.5), pk_col);
}

/// `crate::editor::media_pool::elide`: at most `n` characters, else cut with "…".
fn elide(s: &str, n: usize) -> String {
    if s.chars().count() <= n { s.to_string() } else { format!("{}…", s.chars().take(n - 1).collect::<String>()) }
}
