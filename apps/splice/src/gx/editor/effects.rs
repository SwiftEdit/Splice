//! Effects library: transitions, animations, titles, generators, effects
//! (GPUI version of `crate::editor::effects`). Drag an item onto a clip
//! (transitions: onto a cut), or double-click to apply it to the selection.
//! Transitions and animations preview themselves while the mouse is over them.

use super::media_pool::{section, sidebar_row};
use super::{effects_preview, fx_thumbs, EditorView};
use crate::editor::effects::{apply, categories, headings, items, Effect};
use gpui::{canvas, div, prelude::*, px, ClickEvent, Context, HitboxBehavior, SharedString, Window};
use splice_ui::gp::paint::{self, Painter};
use splice_ui::gp::widgets::{label, tooltip};
use splice_ui::gp::{fonts, theme, vec2, Align2, Pos2, Rect, Vec2};
use splice_ui::icons;

/// An effect dragged from the library onto the timeline. Accept it with
/// `.on_drop(|d: &DragEffect, ..| ..)` and apply `d.fx` with
/// `crate::editor::effects::apply`.
#[derive(Clone, Debug)]
pub struct DragEffect {
    pub fx: Effect,
    /// Shown next to the cursor while dragging.
    pub name: SharedString,
}

impl Render for DragEffect {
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

pub fn show(v: &mut EditorView, _window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let cats = categories();
    v.e.effects_category = v.e.effects_category.min(cats.len() - 1);
    let cat = v.e.effects_category;
    let entries = items(cat);
    let header = div()
        .h(px(30.0))
        .flex_none()
        .flex()
        .items_center()
        .pl(px(10.0))
        .bg(theme::BG_HEADER)
        .child(label(format!("{}  Effects Library", icons::WAND), &fonts::semibold(12.0), theme::TEXT));

    // Category sidebar.
    fx_thumbs::new_frame();
    let mut list = div().id("fx-cats").size_full().overflow_y_scroll().flex().flex_col().gap(px(5.0));
    for (i, (icon, text)) in cats.iter().enumerate() {
        if let Some((_, h)) = headings().iter().find(|h| h.0 == i) {
            list = list.child(section(h).when(i > 0, |d| d.mt(px(6.0))));
        }
        list = list.child(sidebar_row(("fx-cat", i), icon, text, None, cat == i).on_click(cx.listener(move |this, _, _, cx| {
            this.e.effects_category = i;
            cx.notify();
        })));
    }
    let side = div().w(px(150.0)).flex_none().h_full().bg(theme::BG).px(px(6.0)).py(px(8.0)).child(list);

    // Items of the category.
    let icon = cats[cat].0;
    let title = label(format!("{}  ·  {}", cats[cat].1, entries.len()), &fonts::semibold(11.5), theme::TEXT_DIM).mb(px(9.0));
    let mut rows = div().id("fx-items").flex_1().min_h_0().overflow_y_scroll().flex().flex_col().gap(px(5.0));
    for (i, (fx, name, desc)) in entries.into_iter().enumerate() {
        rows = rows.child(item(cx, i, fx, name, desc, icon));
    }
    let body = div()
        .flex_1()
        .min_h_0()
        .flex()
        .child(side)
        .child(div().flex_1().min_w_0().h_full().ml(px(1.0)).p(px(8.0)).flex().flex_col().child(title).child(rows));
    div().size_full().flex().flex_col().child(header).child(body)
}

/// One library entry: preview, name, description.
fn item(cx: &mut Context<EditorView>, i: usize, fx: Effect, name: &'static str, desc: &'static str, icon: &'static str) -> impl IntoElement {
    let preview = canvas(
        |b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal),
        move |b, hitbox, window, cx| {
            let hovered = hitbox.is_hovered(window);
            if hovered {
                window.request_animation_frame();
            }
            paint_item(&mut Painter::new(window, cx), paint::rect(b), hovered, fx, name, desc, icon);
        },
    )
    .size_full();
    let tip = if matches!(fx, Effect::Transition(_)) {
        "Drag onto the cut between two clips, or double-click to add it to the selected clip"
    } else {
        "Drag onto a clip, or double-click to apply to the selection"
    };
    div()
        .id(("fx-item", i))
        .h(px(40.0))
        .w_full()
        .flex_none()
        .rounded(px(4.0))
        .bg(theme::BG_HEADER)
        .hover(|s| s.bg(theme::BG_HOVER))
        .child(preview)
        .tooltip(tooltip(tip))
        .on_click(cx.listener(move |this, ev: &ClickEvent, _, cx| {
            if ev.standard_click() && ev.click_count() == 2 {
                let sel = this.e.selection.clone();
                apply(&mut this.e, fx, &sel, None);
                cx.notify();
            }
        }))
        .on_drag(DragEffect { fx, name: name.into() }, |d: &DragEffect, _, _, cx| cx.new(|_| d.clone()))
}

fn paint_item(p: &mut Painter, r: Rect, hovered: bool, fx: Effect, name: &str, desc: &str, icon: &'static str) {
    let thumb = Rect::from_min_size(r.min + vec2(5.0, 5.0), Vec2::new(54.0, 30.0));
    let t = if hovered {
        let s = effects_preview::now() as f32 % 1.6;
        (s / 1.2).min(1.0)
    } else {
        0.42
    };
    if !fx_thumbs::paint(p, thumb, fx, hovered) && !effects_preview::paint(p, thumb, fx, t) {
        p.rect_filled(thumb, 3.0, theme::BG_DEEP);
        p.text(thumb.center(), Align2::CENTER_CENTER, icon, &fonts::regular(13.0), theme::ACCENT);
    }
    let tx = thumb.right() + 10.0;
    p.text_fit(Pos2::new(tx, r.top() + 13.0), Align2::LEFT_CENTER, name, &fonts::regular(12.0), theme::TEXT, r.right() - tx - 6.0);
    p.text_fit(Pos2::new(tx, r.top() + 28.0), Align2::LEFT_CENTER, desc, &fonts::regular(10.0), theme::TEXT_FAINT, r.right() - tx - 6.0);
}
