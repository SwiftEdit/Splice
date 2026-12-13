//! Media pool cards (thumbnail, badges, name), the "Importing…" card and
//! the card context menu. Part of `media_pool`.

use super::media_pool::{CARD, GAP};
use super::shared::DragMedia;
use super::{effects_preview, EditorView};
use crate::editor::media_pool::{move_to_bin, remove_from_pool};
use gpui::{
    anchored, canvas, deferred, div, prelude::*, px, AnyElement, App, ClickEvent, Context, Div, HitboxBehavior, MouseButton, MouseDownEvent, Pixels,
    Point, RenderImage, Rgba, Window,
};
use splice_core::{MediaId, MediaKind, Timecode};
use splice_ui::gp::brand::render_image;
use splice_ui::gp::paint::{self, anchor, measure, Painter};
use splice_ui::gp::widgets::{label, selectable, tooltip};
use splice_ui::gp::{fonts, theme, vec2, Align2, Pos2, Rect, Vec2};
use splice_ui::icons;
use std::ops::Range;
use std::rc::Rc;
use std::sync::Arc;

const THUMB_H: f32 = 63.0;

/// Open context menu of a card.
pub struct Menu {
    media: MediaId,
    pos: Point<Pixels>,
    /// "Move to Bin" submenu open.
    sub: bool,
}

/// Everything a card paints (built in render, painted in the canvas).
struct Card {
    image: Option<(Arc<RenderImage>, Vec2)>,
    peaks: Option<Rc<Vec<f32>>>,
    kind_icon: &'static str,
    duration: Option<String>,
    badge: Option<String>,
    name: String,
    selected: bool,
}

/// One grid row: the cards with indices `cells` (the index after the last
/// media is the "Importing…" card).
pub fn row(v: &mut EditorView, ids: &[MediaId], cells: Range<usize>, window: &mut Window, cx: &mut Context<EditorView>) -> Div {
    let mut row = div().h(px(CARD.y + GAP)).w_full().flex().gap(px(GAP));
    for i in cells {
        row = row.child(match ids.get(i) {
            Some(id) => card(v, *id, window, cx),
            None => busy_card(),
        });
    }
    row
}

fn card(v: &mut EditorView, id: MediaId, window: &mut Window, cx: &mut Context<EditorView>) -> AnyElement {
    let size = div().w(px(CARD.x)).h(px(CARD.y)).flex_none();
    let Some(m) = v.e.project.media(id).cloned() else {
        return size.into_any_element();
    };
    let image = thumb(v, id, window, cx);
    let peaks = if image.is_none() { peaks(v, id, m.duration) } else { None };
    let data = Card {
        image,
        peaks,
        kind_icon: match m.kind {
            MediaKind::Video => icons::MOVIE,
            MediaKind::Audio => icons::MUSIC,
            MediaKind::Image => icons::PHOTO,
        },
        duration: (m.kind != MediaKind::Image).then(|| Timecode::duration(m.duration)),
        badge: m.audio_layout().is_surround().then(|| m.audio_layout().badge()),
        name: crate::editor::elide(&m.name, 18),
        selected: v.e.pool.selected == Some(id),
    };
    let tip = format!("{}\n{} · {}", m.name, m.resolution_label(), m.audio_layout().name());
    let painted = canvas(
        |b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal),
        move |b, hitbox, window, cx| {
            let hovered = hitbox.is_hovered(window);
            paint_card(&mut Painter::new(window, cx), paint::rect(b), hovered, &data);
        },
    )
    .size_full();
    let view = cx.entity();
    size.id(("pool-card", id.0 as usize))
        .hover(|s| s) // redraw on hover changes (outline)
        .child(painted)
        .tooltip(tooltip(tip))
        .on_click(cx.listener(move |this, ev: &ClickEvent, window, cx| {
            if ev.standard_click() {
                window.focus(&this.focus, cx);
                this.e.pool.selected = Some(id);
                this.e.load_source(id);
                cx.notify();
            }
        }))
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                this.pool_ui.menu = Some(Menu { media: id, pos: ev.position, sub: false });
                cx.notify();
            }),
        )
        .on_drag(DragMedia { media: id, range: None, name: m.name.clone().into() }, move |d: &DragMedia, _, _, cx| {
            view.update(cx, |this, cx| {
                this.e.pool.selected = Some(d.media);
                this.e.load_source(d.media);
                cx.notify();
            });
            cx.new(|_| d.clone())
        })
        .into_any_element()
}

/// Thumbnail image (middle-ish filmstrip tile), uploaded once per tile.
fn thumb(v: &mut EditorView, id: MediaId, window: &mut Window, cx: &mut App) -> Option<(Arc<RenderImage>, Vec2)> {
    let frames = &v.e.assets.get(id)?.frames;
    let f = frames.get(frames.len() / 3)?;
    let size = Vec2::new(f.width as f32, f.height as f32);
    let key = Arc::as_ptr(&f.rgba) as usize;
    if let Some((k, img)) = v.pool_ui.thumbs.get(&id) {
        if *k == key {
            return Some((img.clone(), size));
        }
    }
    let img = render_image(f.width, f.height, &f.rgba);
    if let Some((_, old)) = v.pool_ui.thumbs.insert(id, (key, img.clone())) {
        cx.drop_image(old, Some(window));
    }
    Some((img, size))
}

/// Waveform peaks of every second pixel column of the thumbnail.
fn peaks(v: &mut EditorView, id: MediaId, duration: f64) -> Option<Rc<Vec<f32>>> {
    let w = v.e.assets.get(id)?.waveform.clone()?;
    let key = Arc::as_ptr(&w) as usize;
    if let Some((k, p)) = v.pool_ui.waves.get(&id) {
        if *k == key {
            return Some(p.clone());
        }
    }
    let cols = CARD.x as usize;
    let peaks: Vec<f32> = (0..cols)
        .step_by(2)
        .map(|x| {
            let t0 = duration * x as f64 / cols as f64;
            let t1 = duration * (x + 2) as f64 / cols as f64;
            (0..w.channels.len()).map(|c| w.peak(c, t0, t1)).fold(0.0, f32::max).min(1.0)
        })
        .collect();
    let peaks = Rc::new(peaks);
    v.pool_ui.waves.insert(id, (key, peaks.clone()));
    Some(peaks)
}

fn white(a: u8) -> Rgba {
    Rgba { r: 1.0, g: 1.0, b: 1.0, a: a as f32 / 255.0 }
}

fn black(a: u8) -> Rgba {
    Rgba { r: 0.0, g: 0.0, b: 0.0, a: a as f32 / 255.0 }
}

/// Text with a filled box behind it (`expand` 2 px), like the egui badges.
fn boxed_text(p: &mut Painter, pos: Pos2, align: Align2, text: &str, font: &fonts::FontId, color: Rgba, fill: Rgba) {
    let r = anchor(align, pos, measure(p.window, text, font));
    p.rect_filled(r.expand(2.0), 2.0, fill);
    p.text(pos, align, text.to_string(), font, color);
}

fn paint_card(p: &mut Painter, r: Rect, hovered: bool, c: &Card) {
    let thumb = Rect::from_min_size(r.min, Vec2::new(r.width(), THUMB_H));
    p.rect_filled(thumb, 4.0, theme::BG_DEEP);
    if let Some((img, tsize)) = &c.image {
        let fit = (thumb.width() / tsize.x).min(thumb.height() / tsize.y);
        p.image(img, Rect::from_center_size(thumb.center(), *tsize * fit), 0.0);
    } else if let Some(peaks) = &c.peaks {
        p.rect_filled(thumb, 4.0, theme::CLIP_AUDIO_DARK);
        for (i, pk) in peaks.iter().enumerate() {
            let (hh, xx) = (pk * 26.0, thumb.left() + (i * 2) as f32);
            p.line_segment([Pos2::new(xx, thumb.center().y - hh), Pos2::new(xx, thumb.center().y + hh)], 1.0, theme::WAVE);
        }
    }
    p.text(thumb.left_top() + vec2(5.0, 4.0), Align2::LEFT_TOP, c.kind_icon, &fonts::regular(11.0), white(200));
    if let Some(d) = &c.duration {
        boxed_text(p, thumb.right_bottom() - vec2(5.0, 4.0), Align2::RIGHT_BOTTOM, d, &fonts::mono(9.5), white(255), black(150));
    }
    if let Some(b) = &c.badge {
        boxed_text(p, thumb.right_top() + vec2(-5.0, 4.0), Align2::RIGHT_TOP, b, &fonts::semibold(9.5), black(255), theme::ACCENT);
    }
    // Outside strokes (egui `StrokeKind::Outside`).
    if c.selected {
        p.rect_stroke(thumb.expand(2.0), 6.0, 2.0, theme::SELECT);
    } else if hovered {
        p.rect_stroke(thumb.expand(1.0), 5.0, 1.0, theme::LINE_SOFT);
    }
    let color = if c.selected { theme::TEXT } else { theme::TEXT_DIM };
    p.text(Pos2::new(r.left() + 1.0, thumb.bottom() + 14.0), Align2::LEFT_CENTER, c.name.clone(), &fonts::regular(11.0), color);
}

/// Placeholder card with a spinner while media is imported.
fn busy_card() -> AnyElement {
    paint::paint_canvas(|p, r| {
        let thumb = Rect::from_min_size(r.min, Vec2::new(r.width(), THUMB_H));
        p.rect_filled(thumb, 4.0, theme::BG_DEEP);
        spinner(p, Rect::from_center_size(thumb.center(), Vec2::splat(18.0)));
        p.text(Pos2::new(r.left(), thumb.bottom() + 12.0), Align2::LEFT_CENTER, "Importing…", &fonts::regular(11.0), theme::TEXT_DIM);
        p.window.request_animation_frame();
    })
    .w(px(CARD.x))
    .h(px(CARD.y))
    .flex_none()
    .into_any_element()
}

/// egui `Spinner`: an arc of varying length turning once per second.
fn spinner(p: &mut Painter, r: Rect) {
    let radius = r.height() / 2.0 - 2.0;
    let n = (radius.round() as u32).clamp(8, 128);
    let time = effects_preview::now();
    let start = time * std::f64::consts::TAU;
    let end = start + 240f64.to_radians() * time.sin();
    let pts: Vec<Pos2> = (0..n)
        .map(|i| {
            let a = start + (end - start) * i as f64 / n as f64;
            r.center() + radius * vec2(a.cos() as f32, a.sin() as f32)
        })
        .collect();
    p.polyline(&pts, 3.0, theme::ACCENT);
}

// ----------------------------------------------------------- context menu

fn menu_frame() -> Div {
    div().flex().flex_col().min_w(px(150.0)).p(px(4.0)).bg(theme::BG_HEADER).border_1().border_color(theme::LINE_SOFT).rounded(px(6.0)).shadow_lg().occlude()
}

/// The card context menu (Append, Open, Move to Bin ▸, Remove).
pub fn context_menu(v: &mut EditorView, cx: &mut Context<EditorView>) -> Option<AnyElement> {
    let menu = v.pool_ui.menu.as_ref()?;
    let (id, pos, sub) = (menu.media, menu.pos, menu.sub);
    let entry = |key: &'static str, text: String, action: fn(&mut EditorView, MediaId)| {
        selectable(key, text, false)
            .w_full()
            .on_hover(cx.listener(|this, hovered: &bool, _, cx| {
                if let (true, Some(m)) = (*hovered, this.pool_ui.menu.as_mut()) {
                    m.sub = false;
                    cx.notify();
                }
            }))
            .on_click(cx.listener(move |this, _, _, cx| {
                action(this, id);
                this.pool_ui.menu = None;
                cx.notify();
            }))
    };
    let open_sub = cx.listener(|this, hovered: &bool, _, cx| {
        if let (true, Some(m)) = (*hovered, this.pool_ui.menu.as_mut()) {
            m.sub = true;
            cx.notify();
        }
    });
    let move_row = selectable("pool-menu-bin", format!("{}  Move to Bin", icons::FOLDER), sub)
        .w_full()
        .child(div().flex_1())
        .child(label(icons::CHEVRON_RIGHT, &fonts::regular(12.0), theme::TEXT_DIM))
        .on_hover(open_sub);
    let main = menu_frame()
        .child(entry("pool-menu-append", format!("{}  Append to Timeline", icons::ARROW_RIGHT), |v, id| v.e.append_media(id, None)))
        .child(entry("pool-menu-open", format!("{}  Open in Source Viewer", icons::EYE), |v, id| v.e.load_source(id)))
        .child(move_row)
        .child(splice_ui::gp::widgets::separator())
        .child(entry("pool-menu-remove", format!("{}  Remove from Pool", icons::TRASH), |v, id| {
            remove_from_pool(&mut v.e, id);
            v.pool_ui.thumbs.remove(&id);
            v.pool_ui.waves.remove(&id);
        }));
    let mut outer = div().flex().items_start().child(main);
    if sub {
        let mut bins = menu_frame().min_w(px(100.0)).mt(px(42.5));
        for (i, bin) in v.e.project.bins.iter().filter(|b| *b != "Master").enumerate() {
            let bin = bin.clone();
            bins = bins.child(selectable(("pool-menu-to", i), bin.clone(), false).w_full().on_click(cx.listener(move |this, _, _, cx| {
                move_to_bin(&mut this.e, id, &bin);
                this.pool_ui.menu = None;
                cx.notify();
            })));
        }
        outer = outer.child(bins);
    }
    let outer = outer.on_mouse_down_out(cx.listener(|this, _, _, cx| {
        this.pool_ui.menu = None;
        cx.notify();
    }));
    Some(deferred(anchored().position(pos).snap_to_window().child(outer)).with_priority(1).into_any_element())
}
