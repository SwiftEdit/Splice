//! Value controls in the egui look: slider, drag value, combo box with a
//! popup menu, modal dialog frame.
//!
//! They are immediate-style: the caller passes the current value and gets
//! the new one in `on_change`. Transient state (dragging, open, editing)
//! lives in GPUI keyed element state.

use super::fonts::{self, FontId};
use super::input::{InputEvent, TextInput};
use super::paint::{self, Painter};
use super::theme;
use super::widgets::{label, FontExt};
use egui::emath::{Pos2, Rect, Vec2};
use gpui::{
    anchored, canvas, deferred, div, prelude::*, px, AnyElement, Anchor, App, ElementId, Entity, Hitbox, HitboxBehavior, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, SharedString, Window,
};
use gpui::Hsla;
use std::ops::RangeInclusive;
use std::rc::Rc;

pub type OnChange<T> = Rc<dyn Fn(T, &mut Window, &mut App)>;

fn rc<T>(f: impl Fn(T, &mut Window, &mut App) + 'static) -> OnChange<T> {
    Rc::new(f)
}

#[derive(Default)]
struct Drag {
    active: bool,
    start_x: f32,
    start_value: f64,
}

/// Formats `v` with `decimals` and `suffix` (egui `DragValue` text).
pub fn format_value(v: f64, decimals: usize, prefix: &str, suffix: &str) -> String {
    format!("{prefix}{v:.decimals$}{suffix}")
}

// ---------------------------------------------------------------- slider

/// egui `Slider`: 100 px rail with trailing accent fill and a value box.
#[derive(IntoElement)]
pub struct Slider {
    id: ElementId,
    value: f64,
    range: RangeInclusive<f64>,
    width: f32,
    decimals: usize,
    suffix: SharedString,
    show_value: bool,
    step: f64,
    on_change: OnChange<f64>,
}

pub fn slider(id: impl Into<ElementId>, value: f64, range: RangeInclusive<f64>, on_change: impl Fn(f64, &mut Window, &mut App) + 'static) -> Slider {
    Slider { id: id.into(), value, range, width: 100.0, decimals: 2, suffix: SharedString::default(), show_value: true, step: 0.0, on_change: rc(on_change) }
}

impl Slider {
    pub fn width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
    pub fn decimals(mut self, d: usize) -> Self {
        self.decimals = d;
        self
    }
    pub fn suffix(mut self, s: impl Into<SharedString>) -> Self {
        self.suffix = s.into();
        self
    }
    pub fn show_value(mut self, on: bool) -> Self {
        self.show_value = on;
        self
    }
    /// Snaps to multiples of `step` (0 = continuous).
    pub fn step(mut self, step: f64) -> Self {
        self.step = step;
        self
    }
}

impl RenderOnce for Slider {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let drag = window.use_keyed_state(self.id.clone(), cx, |_, _| Drag::default());
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let t = if hi > lo { ((self.value - lo) / (hi - lo)).clamp(0.0, 1.0) as f32 } else { 0.0 };
        let on_change = self.on_change.clone();
        let step = self.step;
        let value_at = move |x: f32, r: Rect| {
            let k = ((x - r.left() - 5.0) / (r.width() - 10.0).max(1.0)).clamp(0.0, 1.0) as f64;
            let v = lo + (hi - lo) * k;
            if step > 0.0 { (v / step).round() * step } else { v }
        };
        let rail = canvas(
            |b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal),
            move |b, hitbox: Hitbox, window, cx| {
                let r = paint::rect(b);
                let mut p = Painter::new(window, cx);
                let rail = Rect::from_center_size(r.center(), Vec2::new(r.width() - 10.0, 3.0));
                p.rect_filled(rail, 1.5, theme::BG_WIDGET);
                let x = rail.left() + rail.width() * t;
                p.rect_filled(Rect::from_min_max(rail.min, Pos2::new(x, rail.bottom())), 1.5, theme::ACCENT);
                let hot = drag.read(p.cx).active || hitbox.is_hovered(p.window);
                let handle = Rect::from_center_size(Pos2::new(x, r.center().y), Vec2::new(10.0, 15.0));
                p.rect(handle, 3.0, if hot { theme::TEXT } else { theme::TEXT_DIM }, 1.0, theme::BG_DEEP);
                let (d1, d2, d3) = (drag.clone(), drag.clone(), drag);
                let (c1, c2) = (on_change.clone(), on_change);
                let start = value_at;
                window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
                    if phase.bubble() && ev.button == MouseButton::Left && hitbox.is_hovered(window) {
                        d1.update(cx, |d, _| d.active = true);
                        c1(start(ev.position.x.into(), r), window, cx);
                    }
                });
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                    if phase.bubble() && d2.read(cx).active && ev.pressed_button == Some(MouseButton::Left) {
                        c2(value_at(ev.position.x.into(), r), window, cx);
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                    if d3.read(cx).active {
                        d3.update(cx, |d, _| d.active = false);
                    }
                });
            },
        )
        .w(px(self.width))
        .h(px(20.0));
        let row = div().flex().items_center().gap(px(6.0)).child(rail);
        if self.show_value {
            let box_id = ElementId::Name(format!("{}-value", self.id).into());
            row.child(
                drag_value(box_id, self.value, self.range.clone(), move |v, w, cx| (self.on_change)(v, w, cx))
                    .decimals(self.decimals)
                    .suffix(self.suffix.clone())
                    .speed((hi - lo) / 300.0),
            )
        } else {
            row
        }
    }
}

// ------------------------------------------------------------ drag value

/// egui `DragValue`: drag sideways to change, click to type a number.
#[derive(IntoElement)]
pub struct DragValue {
    id: ElementId,
    value: f64,
    range: RangeInclusive<f64>,
    speed: f64,
    decimals: usize,
    prefix: SharedString,
    suffix: SharedString,
    min_width: f32,
    on_change: OnChange<f64>,
}

pub fn drag_value(id: impl Into<ElementId>, value: f64, range: RangeInclusive<f64>, on_change: impl Fn(f64, &mut Window, &mut App) + 'static) -> DragValue {
    DragValue {
        id: id.into(),
        value,
        range,
        speed: 1.0,
        decimals: 0,
        prefix: SharedString::default(),
        suffix: SharedString::default(),
        min_width: 40.0,
        on_change: rc(on_change),
    }
}

impl DragValue {
    pub fn speed(mut self, s: f64) -> Self {
        self.speed = s;
        self
    }
    pub fn decimals(mut self, d: usize) -> Self {
        self.decimals = d;
        self
    }
    pub fn prefix(mut self, s: impl Into<SharedString>) -> Self {
        self.prefix = s.into();
        self
    }
    pub fn suffix(mut self, s: impl Into<SharedString>) -> Self {
        self.suffix = s.into();
        self
    }
    pub fn min_width(mut self, w: f32) -> Self {
        self.min_width = w;
        self
    }
}

struct DragValueState {
    drag: Drag,
    moved: bool,
    editor: Option<Entity<TextInput>>,
}

impl RenderOnce for DragValue {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| DragValueState { drag: Drag::default(), moved: false, editor: None });
        let (lo, hi) = (*self.range.start(), *self.range.end());
        let clamp = move |v: f64| v.clamp(lo, hi);
        let on_change = self.on_change.clone();
        let text = format_value(self.value, self.decimals, &self.prefix, &self.suffix);
        let boxed = div()
            .id(self.id.clone())
            .flex()
            .items_center()
            .justify_center()
            .min_w(px(self.min_width))
            .h(px(20.0))
            .px(px(5.0))
            .rounded(px(4.0))
            .bg(theme::BG_WIDGET)
            .border_1()
            .border_color(gpui::transparent_black())
            .font_id(&fonts::body())
            .text_color(theme::TEXT)
            .whitespace_nowrap()
            .cursor(gpui::CursorStyle::ResizeLeftRight);
        if let Some(editor) = state.read(cx).editor.clone() {
            return boxed.cursor_text().border_color(theme::ACCENT).child(editor).into_any_element();
        }
        let (s1, s2, s3) = (state.clone(), state.clone(), state);
        let (value, speed, decimals) = (self.value, self.speed, self.decimals);
        boxed
            .hover(|s| s.bg(theme::BG_HOVER).border_color(theme::LINE_SOFT))
            .child(text)
            .on_mouse_down(MouseButton::Left, move |ev, _, cx| {
                s1.update(cx, |s, _| {
                    s.drag = Drag { active: true, start_x: ev.position.x.into(), start_value: value };
                    s.moved = false;
                });
            })
            .on_mouse_move(move |ev, window, cx| {
                let d = &s2.read(cx).drag;
                if !d.active || ev.pressed_button != Some(MouseButton::Left) {
                    return;
                }
                let dx = f32::from(ev.position.x) - d.start_x;
                let step = 10f64.powi(-(decimals as i32));
                let v = clamp(((d.start_value + dx as f64 * speed) / step).round() * step);
                s2.update(cx, |s, _| s.moved |= dx.abs() > 2.0);
                on_change(v, window, cx);
            })
            .on_mouse_up(MouseButton::Left, move |_, window, cx| {
                let start_edit = s3.read(cx).drag.active && !s3.read(cx).moved;
                s3.update(cx, |s, _| s.drag.active = false);
                if start_edit {
                    let editor = cx.new(|cx| TextInput::new(cx, format!("{value:.decimals$}")));
                    editor.update(cx, |e, cx| e.focus_all(window, cx));
                    let (state, on_change) = (s3.clone(), self.on_change.clone());
                    window
                        .subscribe(&editor, cx, move |_, ev: &InputEvent, window, cx| {
                            if let InputEvent::Submitted(t) | InputEvent::Blurred(t) = ev {
                                if let Ok(v) = t.trim().replace(',', ".").parse::<f64>() {
                                    on_change(clamp(v), window, cx);
                                }
                                state.update(cx, |s, _| s.editor = None);
                            }
                        })
                        .detach();
                    s3.update(cx, |s, cx| {
                        s.editor = Some(editor);
                        cx.notify();
                    });
                }
            })
            .into_any_element()
    }
}

// ----------------------------------------------------------- popup menu

/// One entry of a popup menu.
pub enum MenuItem {
    Item { label: SharedString, shortcut: Option<SharedString>, selected: bool, action: Rc<dyn Fn(&mut Window, &mut App)> },
    Heading(SharedString),
    /// Small dim text (explanations under an item).
    Note(SharedString),
    Separator,
}

impl MenuItem {
    pub fn item(label: impl Into<SharedString>, selected: bool, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        MenuItem::Item { label: label.into(), shortcut: None, selected, action: Rc::new(action) }
    }

    /// Menu command with its keyboard shortcut shown on the right.
    pub fn command(label: impl Into<SharedString>, shortcut: &str, action: impl Fn(&mut Window, &mut App) + 'static) -> Self {
        let shortcut = (!shortcut.is_empty()).then(|| SharedString::from(shortcut.to_string()));
        MenuItem::Item { label: label.into(), shortcut, selected: false, action: Rc::new(action) }
    }
}

/// The menu box (egui popup frame) with its entries; `close` runs after a pick.
pub fn menu_list(items: Vec<MenuItem>, min_width: f32, close: Rc<dyn Fn(&mut Window, &mut App)>) -> gpui::Stateful<gpui::Div> {
    let mut list = div()
        .id("menu")
        .flex()
        .flex_col()
        .min_w(px(min_width))
        .max_h(px(420.0))
        .overflow_y_scroll()
        .p(px(4.0))
        .bg(theme::BG_HEADER)
        .border_1()
        .border_color(theme::LINE_SOFT)
        .rounded(px(6.0))
        .shadow_lg()
        .occlude();
    for (i, item) in items.into_iter().enumerate() {
        list = list.child(match item {
            MenuItem::Item { label: text, shortcut, selected, action } => {
                let close = close.clone();
                super::widgets::selectable(("menu-item", i), text, selected)
                    .w_full()
                    .gap(px(16.0))
                    .when_some(shortcut, |el, s| el.child(div().flex_1()).child(label(s, &fonts::body(), theme::TEXT_DIM)))
                    .on_click(move |_, window, cx| {
                        action(window, cx);
                        close(window, cx);
                    })
                    .into_any_element()
            }
            MenuItem::Note(t) => div().px(px(8.0)).py(px(2.0)).font_id(&fonts::regular(10.5)).text_color(theme::TEXT_FAINT).child(t).into_any_element(),
            MenuItem::Heading(t) => label(t, &fonts::semibold(10.5), theme::TEXT_FAINT).px(px(6.0)).pt(px(6.0)).pb(px(2.0)).into_any_element(),
            MenuItem::Separator => super::widgets::separator().into_any_element(),
        });
    }
    list
}

/// Whether a menu is open. `closed_at` is when a press outside closed it:
/// a press on its own button closes it first, and the click that follows
/// must not open it again.
#[derive(Default)]
struct Open(bool, Option<std::time::Instant>);

impl Open {
    fn toggle(&mut self) {
        let just_closed = self.1.take().is_some_and(|t| t.elapsed() < std::time::Duration::from_millis(400));
        self.0 = !self.0 && !just_closed;
    }

    fn close_outside(&mut self) {
        if self.0 {
            self.0 = false;
            self.1 = Some(std::time::Instant::now());
        }
    }
}

/// Menus draw above modal dialogs (priority 2), so dropdowns inside a
/// dialog are visible and clickable.
const MENU_PRIORITY: usize = 3;

/// egui `ComboBox`: shows the selected text and a ▼, opens a menu below.
#[derive(IntoElement)]
pub struct ComboBox {
    id: ElementId,
    text: SharedString,
    width: Option<f32>,
    items: Box<dyn FnOnce() -> Vec<MenuItem>>,
}

pub fn combo(id: impl Into<ElementId>, text: impl Into<SharedString>, items: impl FnOnce() -> Vec<MenuItem> + 'static) -> ComboBox {
    ComboBox { id: id.into(), text: text.into(), width: None, items: Box::new(items) }
}

impl ComboBox {
    pub fn width(mut self, w: f32) -> Self {
        self.width = Some(w);
        self
    }
}

impl RenderOnce for ComboBox {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = window.use_keyed_state(self.id.clone(), cx, |_, _| Open::default());
        let is_open = open.read(cx).0;
        let (o1, o2) = (open.clone(), open.clone());
        let mut button = div()
            .id(self.id.clone())
            .flex()
            .items_center()
            .gap(px(6.0))
            .h(px(20.0))
            .px(px(8.0))
            .rounded(px(4.0))
            .bg(theme::BG_WIDGET)
            .border_1()
            .border_color(if is_open { theme::alpha(theme::ACCENT, 1.0) } else { gpui::transparent_black() })
            .hover(|s| s.bg(theme::BG_HOVER).border_color(theme::LINE_SOFT))
            .font_id(&fonts::body())
            .text_color(theme::TEXT)
            .child(div().flex_1().min_w_0().overflow_hidden().text_ellipsis().whitespace_nowrap().child(self.text))
            .child(triangle())
            .on_click(move |_, _, cx| o1.update(cx, |o, cx| {
                o.toggle();
                cx.notify();
            }));
        if let Some(w) = self.width {
            button = button.w(px(w));
        }
        let mut root = div().relative().child(button);
        if is_open {
            let close: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |_, cx| o2.update(cx, |o, cx| {
                o.0 = false;
                o.1 = None;
                cx.notify();
            }));
            let o3 = open.clone();
            let menu = menu_list((self.items)(), self.width.unwrap_or(120.0), close).on_mouse_down_out(move |_, _, cx| o3.update(cx, |o, cx| {
                o.close_outside();
                cx.notify();
            }));
            root = root.child(deferred(anchored().anchor(Anchor::TopLeft).snap_to_window().child(div().mt(px(22.0)).child(menu))).with_priority(MENU_PRIORITY));
        }
        root
    }
}

/// egui `menu_button`: `trigger` opens a menu of `items` below it.
#[derive(IntoElement)]
pub struct MenuButton {
    id: ElementId,
    trigger: gpui::Div,
    min_width: f32,
    items: Box<dyn FnOnce() -> Vec<MenuItem>>,
}

pub fn menu_button(id: impl Into<ElementId>, trigger: gpui::Div, min_width: f32, items: impl FnOnce() -> Vec<MenuItem> + 'static) -> MenuButton {
    MenuButton { id: id.into(), trigger, min_width, items: Box::new(items) }
}

impl RenderOnce for MenuButton {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = window.use_keyed_state(self.id.clone(), cx, |_, _| Open::default());
        let is_open = open.read(cx).0;
        let (o1, o2, o3) = (open.clone(), open.clone(), open);
        let trigger = self.trigger.id(self.id.clone()).rounded(px(4.0)).when(is_open, |d| d.bg(theme::BG_WIDGET)).hover(|s| s.bg(theme::BG_HOVER)).on_click(
            move |_, _, cx| {
                o1.update(cx, |o, cx| {
                    o.toggle();
                    cx.notify();
                })
            },
        );
        let mut root = div().relative().child(trigger);
        if is_open {
            let close: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |_, cx| {
                o2.update(cx, |o, cx| {
                    o.0 = false;
                o.1 = None;
                    cx.notify();
                })
            });
            let o3 = o3.clone();
            let menu = menu_list((self.items)(), self.min_width, close).on_mouse_down_out(move |_, _, cx| o3.update(cx, |o, cx| {
                o.close_outside();
                cx.notify();
            }));
            root = root.child(deferred(anchored().anchor(Anchor::TopLeft).snap_to_window().child(div().mt(px(24.0)).child(menu))).with_priority(MENU_PRIORITY));
        }
        root
    }
}

/// The small ▼ of combo boxes.
pub fn triangle() -> impl IntoElement {
    paint::paint_canvas(|p, r| {
        let c = r.center();
        p.convex_polygon(&[Pos2::new(c.x - 4.0, c.y - 2.5), Pos2::new(c.x + 4.0, c.y - 2.5), Pos2::new(c.x, c.y + 2.5)], theme::TEXT);
    })
    .w(px(10.0))
    .h(px(10.0))
    .flex_none()
}

// ----------------------------------------------------------------- modal

/// egui `Modal`: dims the window and centres `content` in a framed box.
/// `on_close` runs for a click on the backdrop.
pub fn modal(id: impl Into<ElementId>, content: impl IntoElement, on_close: impl Fn(&mut Window, &mut App) + 'static) -> AnyElement {
    deferred(
        div()
            .id(id)
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .flex()
            .items_center()
            .justify_center()
            .bg(gpui::Rgba { r: 0.0, g: 0.0, b: 0.0, a: 0.4 })
            .occlude()
            .on_mouse_down(MouseButton::Left, move |_, window, cx| on_close(window, cx))
            .child(div().on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation()).child(content)),
    )
    .with_priority(2)
    .into_any_element()
}

/// Dialog frame: panel fill, 10 px corners, 1 px line, `margin` inside.
pub fn dialog_frame(margin: f32) -> gpui::Div {
    div().bg(theme::BG_PANEL).rounded(px(10.0)).border_1().border_color(theme::LINE).p(px(margin)).shadow_lg()
}

/// Window-style floating panel (egui `Window` frame).
pub fn window_frame() -> gpui::Div {
    div().bg(theme::BG_HEADER).rounded(px(8.0)).border_1().border_color(theme::LINE_SOFT).shadow_lg()
}

/// Mouse-down on `el` without passing through (for popups over a canvas).
pub fn swallow_mouse(el: gpui::Div) -> gpui::Div {
    el.on_mouse_down(MouseButton::Left, |_, _, cx| cx.stop_propagation())
}

// -------------------------------------------------------------- splitter

/// Drag handle between two panels (egui resizable panel edge). The caller
/// positions it over the boundary; dragging reports the new panel size.
/// `grow` is +1 when moving right / down makes the panel bigger, -1 else.
#[derive(IntoElement)]
pub struct Splitter {
    id: ElementId,
    vertical: bool,
    size: f32,
    grow: f32,
    range: RangeInclusive<f32>,
    on_change: OnChange<f32>,
}

/// `vertical`: the boundary is a vertical line (dragged sideways).
pub fn splitter(id: impl Into<ElementId>, vertical: bool, size: f32, grow: f32, range: RangeInclusive<f32>, on_change: impl Fn(f32, &mut Window, &mut App) + 'static) -> Splitter {
    Splitter { id: id.into(), vertical, size, grow, range, on_change: rc(on_change) }
}

impl RenderOnce for Splitter {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let drag = window.use_keyed_state(self.id.clone(), cx, |_, _| Drag::default());
        let (vertical, size, grow, range, on_change) = (self.vertical, self.size, self.grow, self.range, self.on_change);
        let cursor = if vertical { gpui::CursorStyle::ResizeLeftRight } else { gpui::CursorStyle::ResizeUpDown };
        let el = canvas(
            |b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal),
            move |_, hitbox: Hitbox, window, cx| {
                let active = drag.read(cx).active;
                if active || hitbox.is_hovered(window) {
                    window.set_cursor_style(cursor, &hitbox);
                }
                let coord = move |p: gpui::Point<gpui::Pixels>| -> f32 { if vertical { p.x.into() } else { p.y.into() } };
                let (d1, d2, d3) = (drag.clone(), drag.clone(), drag);
                window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
                    if phase.bubble() && ev.button == MouseButton::Left && hitbox.is_hovered(window) {
                        d1.update(cx, |d, _| *d = Drag { active: true, start_x: coord(ev.position), start_value: size as f64 });
                        cx.stop_propagation();
                    }
                });
                let range = range.clone();
                window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                    let d = d2.read(cx);
                    if phase.bubble() && d.active && ev.pressed_button == Some(MouseButton::Left) {
                        let v = (d.start_value as f32 + grow * (coord(ev.position) - d.start_x)).clamp(*range.start(), *range.end());
                        on_change(v, window, cx);
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, _, _, cx| {
                    if d3.read(cx).active {
                        d3.update(cx, |d, _| d.active = false);
                    }
                });
            },
        )
        .absolute();
        if vertical { el.w(px(6.0)).h_full() } else { el.h(px(6.0)).w_full() }
    }
}

// ---------------------------------------------------------- editable label

/// A label that turns into a text field on double-click. Enter, Escape or a
/// click elsewhere finishes; a changed, non-empty text goes to `on_commit`.
#[derive(IntoElement)]
pub struct EditableLabel {
    id: ElementId,
    text: SharedString,
    font: FontId,
    color: Hsla,
    width: f32,
    on_commit: Rc<dyn Fn(String, &mut Window, &mut App)>,
}

pub fn editable_label(id: impl Into<ElementId>, text: impl Into<SharedString>, font: &FontId, color: impl Into<Hsla>, on_commit: impl Fn(String, &mut Window, &mut App) + 'static) -> EditableLabel {
    EditableLabel { id: id.into(), text: text.into(), font: font.clone(), color: color.into(), width: 220.0, on_commit: Rc::new(on_commit) }
}

impl EditableLabel {
    /// Width of the text field while editing.
    pub fn edit_width(mut self, w: f32) -> Self {
        self.width = w;
        self
    }
}

#[derive(Default)]
struct EditState {
    editor: Option<Entity<TextInput>>,
}

impl RenderOnce for EditableLabel {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let state = window.use_keyed_state(self.id.clone(), cx, |_, _| EditState::default());
        if let Some(editor) = state.read(cx).editor.clone() {
            return div()
                .id(self.id)
                .w(px(self.width))
                .h(px(22.0))
                .px(px(4.0))
                .flex()
                .items_center()
                .rounded(px(4.0))
                .bg(theme::BG_DEEP)
                .border_1()
                .border_color(theme::ACCENT)
                .occlude()
                .child(editor)
                .into_any_element();
        }
        let text = self.text.clone();
        let on_commit = self.on_commit.clone();
        div()
            .id(self.id)
            .min_w_0()
            .occlude()
            .child(label(self.text, &self.font, self.color))
            .on_click(move |ev, window, cx| {
                if ev.click_count() < 2 {
                    return;
                }
                cx.stop_propagation();
                let editor = cx.new(|cx| TextInput::new(cx, text.clone()));
                editor.update(cx, |e, cx| e.focus_all(window, cx));
                let (st, on_commit, old) = (state.clone(), on_commit.clone(), text.clone());
                window
                    .subscribe(&editor, cx, move |_, ev: &InputEvent, window, cx| {
                        let commit = match ev {
                            InputEvent::Submitted(t) => Some(t.clone()),
                            InputEvent::Blurred(t) => Some(t.clone()),
                            _ => None,
                        };
                        if let Some(t) = commit {
                            if !t.trim().is_empty() && t.trim() != old.as_ref() {
                                on_commit(t.trim().to_string(), window, cx);
                            }
                            st.update(cx, |s, cx| {
                                s.editor = None;
                                cx.notify();
                            });
                        }
                    })
                    .detach();
                state.update(cx, |s, cx| {
                    s.editor = Some(editor);
                    cx.notify();
                });
            })
            .into_any_element()
    }
}
