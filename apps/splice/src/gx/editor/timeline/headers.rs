//! Track headers: label box, name, lock / eye / solo / mute, layout or
//! speaker badge, clip count, gain, mini meters, context menu (GPUI side
//! of `crate::editor::timeline::headers`). Painted parts are a canvas per
//! row; the controls are divs on top of it.

use super::super::shared::layout_menu;
use super::super::EditorView;
use super::menus::{menu_trigger, speaker_menu};
use super::toolbar::add_track_button;
use super::{layout, MenuKind};
use crate::editor::timeline::headers::toggle;
use crate::editor::timeline::layout::Row;
use crate::layouts::Target;
use gpui::{div, prelude::*, px, Context, Entity, MouseButton, Rgba, Window};
use splice_core::{Track, TrackId, TrackKind};
use splice_ui::gp::paint::{self, paint_canvas};
use splice_ui::gp::widgets::{badge, icon_button, label, letter_toggle, paint_meter};
use splice_ui::gp::{fonts, theme, Align2, Pos2, Rect, Vec2};
use splice_ui::icons;

pub fn show(v: &mut EditorView, rows: &[Row], _window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let view = cx.entity();
    let scroll_y = v.e.tl_view.scroll_y;
    let height = v.tl.geo.map(|g| g.headers.height()).unwrap_or(f32::MAX);
    let mut area = div().id("tl-headers").flex_1().min_h_0().w_full().relative().overflow_hidden().bg(theme::BG);
    for row in rows {
        let top = row.y - scroll_y;
        if top + row.h < 0.0 || top > height {
            continue;
        }
        if let Some(track) = v.e.project.timeline.track(row.track) {
            area = area.child(header(v, &view, row, track).absolute().left_0().top(px(top)).w_full().h(px(row.h)));
        }
    }
    // "Add track" button under the last track.
    let bottom = rows.last().map(|r| r.y + r.h - scroll_y + 8.0).unwrap_or(8.0);
    if bottom + 24.0 < height {
        let btn = add_track_button(v, &view, "tl-add-track-below", true, false);
        area = area.child(div().absolute().top(px(bottom)).left(px(10.0)).right(px(10.0)).h(px(24.0)).child(btn));
    }
    let vs = view.clone();
    area.on_scroll(move |ev, _, cx| {
        let d = ev.delta.pixel_delta(px(20.0));
        let pos = paint::pos(ev.position);
        vs.update(cx, |this, cx| {
            if layout::wheel(this, pos, Vec2::new(d.x.into(), d.y.into()), ev.modifiers) {
                cx.notify();
            }
        });
    })
}

/// Edits the track and redraws.
fn on_toggle(view: &Entity<EditorView>, id: TrackId, label: &'static str, f: fn(&mut Track)) -> impl Fn(&gpui::ClickEvent, &mut Window, &mut gpui::App) + 'static {
    let view = view.clone();
    move |_, _, cx| {
        view.update(cx, |this, cx| {
            toggle(&mut this.e, id, label, f);
            cx.notify();
        })
    }
}

fn header(v: &EditorView, view: &Entity<EditorView>, row: &Row, track: &Track) -> gpui::Div {
    let tl = &v.e.project.timeline;
    let id = track.id;
    let audio = row.kind == TrackKind::Audio;
    let accent: Rgba = if !audio { theme::CLIP_VIDEO } else if track.layout.is_surround() { theme::CLIP_SURROUND } else { theme::CLIP_AUDIO };
    let n = track.layout.channels();
    let meters_w = if audio { n as f32 * 4.0 + 14.0 } else { 8.0 };
    let gain_w = if audio && track.gain_db != 0.0 { 46.0 } else { 0.0 };
    let (label_text, name, locked, gain_db) = (tl.track_label(id), track.name.clone(), track.locked, track.gain_db);
    let levels: Vec<f32> = if audio { v.e.meters.track(id).to_vec() } else { Vec::new() };
    let canvas = paint_canvas(move |p, r| {
        let bg = if audio { theme::alpha(theme::BG_HEADER, 0.9) } else { theme::hsla(theme::BG_PANEL) };
        p.rect_filled(r, 0.0, bg);
        p.line_segment([r.left_bottom(), r.right_bottom()], 1.0, theme::LINE);
        p.rect_filled(Rect::from_min_size(r.min, Vec2::new(3.0, r.height())), 0.0, accent);
        // Label box (V1 / A1)
        let lb = Rect::from_min_size(r.min + Vec2::new(10.0, 8.0), Vec2::new(30.0, 18.0));
        p.rect_filled(lb, 3.0, if locked { theme::hsla(theme::BG_WIDGET) } else { theme::alpha(accent, 0.55) });
        p.text(lb.center(), Align2::CENTER_CENTER, label_text, &fonts::semibold(11.0), theme::TEXT);
        let name_room = r.right() - meters_w - gain_w - lb.right() - 14.0;
        p.text_fit(Pos2::new(lb.right() + 8.0, lb.center().y), Align2::LEFT_CENTER, &name, &fonts::regular(12.0), theme::TEXT, name_room);
        if audio {
            // Live mini meters on the right edge of the header.
            let mh = r.height() - 14.0;
            for ch in 0..n {
                let mr = Rect::from_min_size(Pos2::new(r.right() - 8.0 - (n - ch) as f32 * 4.0, r.top() + 7.0), Vec2::new(3.0, mh));
                paint_meter(p, mr, levels.get(ch).copied().unwrap_or(0.0));
            }
            if gain_db != 0.0 {
                let at = Pos2::new(r.right() - 14.0 - n as f32 * 4.0, lb.center().y);
                p.text(at, Align2::RIGHT_CENTER, format!("{gain_db:+.1} dB"), &fonts::mono(9.5), theme::TEXT_FAINT);
            }
        }
    });

    // Controls row under the label box.
    let key = id.0 as usize;
    let lock_icon = if track.locked { icons::LOCK } else { icons::UNLOCK };
    let mut ctrl = div().absolute().left(px(8.0)).top(px(32.0)).h(px(22.0)).right(px(meters_w)).flex().items_center().gap(px(3.0)).overflow_hidden();
    ctrl = ctrl.child(icon_button(("tl-lock", key), lock_icon, "Lock track", track.locked).flex_none().on_click(on_toggle(view, id, "Lock", |t| t.locked = !t.locked)));
    if !audio {
        let icon = if track.enabled { icons::EYE } else { icons::EYE_OFF };
        let n = tl.clips_on(id).count();
        ctrl = ctrl
            .child(icon_button(("tl-eye", key), icon, "Show / hide track", !track.enabled).flex_none().on_click(on_toggle(view, id, "Visibility", |t| t.enabled = !t.enabled)))
            .child(label(format!("{n} Clip{}", if n == 1 { "" } else { "s" }), &fonts::regular(10.5), theme::TEXT_FAINT));
    } else {
        ctrl = ctrl
            .child(letter_toggle(("tl-solo", key), "S", track.solo, theme::SOLO, "Solo").flex_none().on_click(on_toggle(view, id, "Solo", |t| t.solo = !t.solo)))
            .child(letter_toggle(("tl-mute", key), "M", track.muted, theme::MUTE, "Mute").flex_none().on_click(on_toggle(view, id, "Mute", |t| t.muted = !t.muted)));
        let master = tl.master_layout;
        let view = view.clone();
        ctrl = ctrl.child(match track.routed(master) {
            Some(sp) => {
                let (current, tip) = (track.speaker, format!("Plays only on {}. Click to change.", sp.name));
                menu_trigger(("tl-speaker", key), badge(format!("→ {}", sp.label), theme::ACCENT), tip, 18.0, move || speaker_menu(&view, id, current, master))
            }
            None => {
                let layout = track.layout;
                let color = if layout.is_surround() { theme::ACCENT } else { theme::TEXT_DIM };
                let tip = format!("{}. Click to change.", crate::layouts::display_name(layout));
                menu_trigger(("tl-layout", key), badge(layout.badge(), color), tip, 18.0, move || layout_menu(&view, Target::Track(id), Some(layout)))
            }
        });
    }
    let vm = view.clone();
    div()
        .child(canvas.absolute().size_full())
        .child(ctrl)
        .on_mouse_up(MouseButton::Right, move |ev, _, cx| {
            vm.update(cx, |this, cx| {
                this.tl.open_menu(ev.position, MenuKind::Track(id));
                cx.notify();
            })
        })
}
