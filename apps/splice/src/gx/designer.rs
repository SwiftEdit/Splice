//! "Speaker Layout" dialog (GPUI version of `crate::layouts::designer`).
//!
//! The dialog state is the shared `LayoutDesigner` (layout, name, open
//! target). It sits inside the owning view `T` (editor or New Project), so
//! click handlers cannot borrow it: they queue [`Action`]s and notify `T`,
//! and the next [`take_result`] / [`render`] applies them to the designer.
//! The queue, the name `TextInput` entity and the map's hover state live in
//! [`Dialog`], stored in `LayoutDesigner::frontend` while the dialog is
//! open (dropped when it closes, so every opening starts fresh).

mod map;

use crate::layouts::{self, LayoutDesigner, Target};
use gpui::{anchored, deferred, div, point, prelude::*, px, AnyElement, App, Entity, SharedString, Subscription, WeakEntity, Window};
use splice_core::{ChannelLayout, Speaker, PRESETS};
use splice_ui::gp::controls::{dialog_frame, modal};
use splice_ui::gp::input::{InputEvent, TextInput};
use splice_ui::gp::widgets::{button, label, selectable, tooltip, FontExt};
use splice_ui::gp::{fonts, theme};
use splice_ui::icons;
use std::cell::RefCell;
use std::rc::Rc;

/// A click in the dialog, applied to the `LayoutDesigner` on the next frame.
enum Action {
    Toggle(Speaker),
    Pick(ChannelLayout, String),
    Name(String),
    Save,
    Apply,
    Cancel,
}

type Queue = Rc<RefCell<Vec<Action>>>;

/// GPUI-only state of the open dialog.
struct Dialog {
    actions: Queue,
    name: Entity<TextInput>,
    map: Rc<RefCell<map::MapState>>,
    _name_sub: Subscription,
}

fn dialog(d: &LayoutDesigner) -> Option<&Dialog> {
    d.frontend.as_ref()?.downcast_ref()
}

/// Applies the queued clicks to the designer.
fn apply(d: &mut LayoutDesigner) {
    let actions: Vec<Action> = match dialog(d) {
        Some(ui) => ui.actions.borrow_mut().drain(..).collect(),
        None => Vec::new(),
    };
    for a in actions {
        let Some(target) = d.open else { break };
        match a {
            Action::Toggle(s) => d.toggle(s),
            Action::Pick(l, name) => d.pick(l, &name),
            Action::Name(n) => d.set_name(n),
            Action::Save => {
                let layout = d.layout.unwrap_or(ChannelLayout::Stereo);
                if layout.preset_name().is_none() && !d.name().trim().is_empty() {
                    layouts::save_user(d.name().trim(), layout);
                }
            }
            Action::Apply => {
                d.result = Some((target, d.layout.unwrap_or(ChannelLayout::Stereo)));
                d.open = None;
            }
            Action::Cancel => d.open = None,
        }
    }
    if d.open.is_none() {
        d.frontend = None;
    }
}

/// A layout applied with "Apply", if any.
pub fn take_result(d: &mut LayoutDesigner) -> Option<(Target, ChannelLayout)> {
    apply(d);
    d.result.take()
}

/// Handler that queues an action and redraws the owning view.
fn send<T: 'static>(q: &Queue, view: &WeakEntity<T>, make: impl Fn() -> Action + 'static) -> impl Fn(&mut Window, &mut App) + 'static {
    let (q, view) = (q.clone(), view.clone());
    move |_, cx| {
        q.borrow_mut().push(make());
        let _ = view.update(cx, |_, cx| cx.notify());
    }
}

/// egui `add_space(x)` inside a column whose items are 5 px apart.
fn space(x: f32) -> gpui::Div {
    div().h(px((x - 5.0).max(0.0))).flex_none()
}

/// The dialog while it is open.
pub fn render<T: 'static>(d: &mut LayoutDesigner, window: &mut Window, cx: &mut gpui::Context<T>) -> Option<AnyElement> {
    apply(d);
    d.open?;
    if dialog(d).is_none() {
        let name = cx.new(|cx| TextInput::new(cx, d.name().to_string()));
        let actions: Queue = Rc::default();
        let q = actions.clone();
        let sub = cx.subscribe(&name, move |_, _, ev: &InputEvent, cx| {
            if let InputEvent::Changed(t) = ev {
                q.borrow_mut().push(Action::Name(t.clone()));
                cx.notify();
            }
        });
        d.frontend = Some(Box::new(Dialog { actions, name, map: Rc::default(), _name_sub: sub }));
    }
    let ui = dialog(d)?;
    // A preset pick or a speaker click renames the layout: show it.
    if ui.name.read(cx).text() != d.name() {
        let n = d.name().to_string();
        ui.name.update(cx, |i, cx| i.set_text(n, cx));
    }
    let view = cx.entity().downgrade();
    let layout = d.layout.unwrap_or(ChannelLayout::Stereo);
    let q = &ui.actions;
    let custom = layout.preset_name().is_none();
    let can_save = custom && !d.name().trim().is_empty();
    let header = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(label(format!("{}  Speaker Layout", icons::SPEAKERPHONE), &fonts::semibold(17.0), theme::TEXT))
        .child(label("Click speakers to add or remove them: ear level, height (top) and subwoofers.", &fonts::body(), theme::TEXT_FAINT));
    let main = div()
        .flex()
        .items_start()
        .gap(px(6.0))
        .child(preset_list(layout, q, &view))
        .child(div().w(px(8.0)).flex_none())
        .child(map::interactive(layout, ui.map.clone(), q.clone(), view.clone()))
        .child(div().w(px(8.0)).flex_none())
        .child(div().id("channels").w(px(230.0)).max_h(px(420.0)).overflow_y_scroll().child(channel_list(layout)));
    let save = button("ld-save", format!("{}  Save as Preset", icons::SAVE));
    let save = if can_save { save.on_click({ let f = send(q, &view, || Action::Save); move |_, w, cx| f(w, cx) }) } else { save.opacity(0.5) };
    let apply_btn = button("ld-apply", format!("{}  Apply", icons::CHECK))
        .min_w(px(110.0))
        .h(px(30.0))
        .bg(theme::ACCENT)
        .text_color(gpui::black())
        .font_id(&fonts::semibold(13.0))
        .on_click({ let f = send(q, &view, || Action::Apply); move |_, w, cx| f(w, cx) });
    let cancel = button("ld-cancel", "Cancel").on_click({ let f = send(q, &view, || Action::Cancel); move |_, w, cx| f(w, cx) });
    let footer = div()
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(label("Name", &fonts::body(), theme::TEXT_DIM))
        .child(div().w(px(228.0)).flex_none().child(ui.name.clone()))
        .child(save)
        .child(div().flex_1())
        .child(cancel)
        .child(apply_btn);
    let body = dialog_frame(18.0)
        .w(px(938.0))
        .flex()
        .flex_col()
        .gap(px(5.0))
        .font_id(&fonts::body())
        .text_color(theme::TEXT)
        .child(header)
        .child(space(10.0))
        .child(main)
        .child(space(12.0))
        .child(footer);
    let hover = ui.map.borrow().hover;
    let tip = hover.map(|s| {
        let m = window.mouse_position();
        deferred(anchored().position(point(m.x + px(12.0), m.y + px(18.0))).snap_to_window().child(
            div()
                .bg(theme::BG_HEADER)
                .border_1()
                .border_color(theme::LINE_SOFT)
                .rounded(px(6.0))
                .px(px(8.0))
                .py(px(5.0))
                .shadow_md()
                .child(label(format!("{} ({})", s.name, s.ff), &fonts::body(), theme::TEXT)),
        ))
        .with_priority(3)
    });
    let close = send(q, &view, || Action::Cancel);
    // Covers the window: the modal fills its parent and centres in it.
    Some(div().absolute().top_0().left_0().size_full().child(modal("layout-designer", body, close)).children(tip).into_any_element())
}

/// Left column: the user's own layouts, then the built-in presets.
fn preset_list<T: 'static>(layout: ChannelLayout, q: &Queue, view: &WeakEntity<T>) -> impl IntoElement {
    let mut col = div().id("ld-presets").size_full().overflow_y_scroll().flex().flex_col().gap(px(5.0));
    col = col.child(label("MY LAYOUTS", &fonts::small(), theme::TEXT_FAINT));
    let own = layouts::user_layouts();
    if own.is_empty() {
        col = col.child(label("None yet. Design one and save it.", &fonts::small(), theme::TEXT_FAINT));
    }
    for (i, u) in own.into_iter().enumerate() {
        let (l, name) = (u.layout, u.name.clone());
        let pick = send(q, view, move || Action::Pick(l, name.clone()));
        let remove = {
            let (name, view) = (u.name.clone(), view.clone());
            move |_: &gpui::ClickEvent, _: &mut Window, cx: &mut App| {
                layouts::remove_user(&name);
                let _ = view.update(cx, |_, cx| cx.notify());
            }
        };
        col = col.child(
            div()
                .flex()
                .items_center()
                .gap(px(6.0))
                .child(selectable(("ld-own", i), SharedString::from(u.name.clone()), layout == u.layout).on_click(move |_, w, cx| pick(w, cx)))
                .child(button(("ld-del", i), icons::TRASH).px(px(4.0)).py(px(0.0)).min_h(px(18.0)).tooltip(tooltip("Delete preset")).on_click(remove)),
        );
    }
    col = col.child(space(8.0)).child(label("PRESETS", &fonts::small(), theme::TEXT_FAINT));
    for (i, (name, l)) in PRESETS.into_iter().enumerate() {
        let pick = send(q, view, move || Action::Pick(l, name.to_string()));
        col = col.child(div().flex().child(selectable(("ld-preset", i), name, layout == l).on_click(move |_, w, cx| pick(w, cx))));
    }
    div().w(px(206.0)).h(px(420.0)).flex_none().p(px(8.0)).rounded(px(8.0)).bg(theme::BG_DEEP).child(col)
}

/// Channel order (as rendered / exported) with speaker names.
fn channel_list(layout: ChannelLayout) -> impl IntoElement {
    let mut col = div()
        .flex()
        .flex_col()
        .gap(px(5.0))
        .child(label(layout.badge(), &fonts::semibold(28.0), theme::ACCENT))
        .child(label(format!("{} channels", layout.channels()), &fonts::body(), theme::TEXT_DIM))
        .child(space(8.0));
    for (i, s) in layout.speakers().iter().enumerate() {
        let color = if s.top { theme::ACCENT_HOT } else if s.is_lfe() { theme::SOLO } else { theme::TEXT };
        col = col.child(label(format!("{:>2}  {:<4} {}", i + 1, s.label, s.name), &fonts::mono(10.0), color));
    }
    col
}
