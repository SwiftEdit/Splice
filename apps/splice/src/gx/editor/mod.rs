//! The main editing window (GPUI version of `crate::editor`). The editor
//! state (`Editor`) is shared with the egui frontend; this module only
//! draws it and turns input into the same `Editor` calls.
//!
//! Panels are functions `fn(&mut EditorView, &mut Window, &mut Context<EditorView>)
//! -> impl IntoElement`, one module per panel like the egui version.
//! Custom-drawn areas use [`editor_canvas`], which paints straight from the
//! editor state with egui-style geometry.

mod animate;
mod compositor;
mod curve;
mod deliver;
pub(crate) mod effects;
mod effects_preview;
mod fx_thumbs;
mod inspector;
mod inspector_fx;
mod inspector_video;
mod media_pool;
mod media_pool_card;
mod mixer;
mod overlays;
mod pagebar;
pub mod shared;
mod shortcuts;
mod surround_pad;
mod timeline;
mod topbar;
mod viewer;
mod viewer_canvas;

use super::Shell;
use crate::editor::{Editor, EditorRequest, Page};
use gpui::{
    canvas, div, prelude::*, px, Canvas, Context, Entity, ExternalPaths, FocusHandle, Focusable, Hitbox, HitboxBehavior, Modifiers, MouseButton, MouseDownEvent,
    MouseMoveEvent, MouseUpEvent, ScrollEvent, Task, Window,
};
use splice_core::Project;
use splice_ui::gp::controls::splitter;
use splice_ui::gp::paint::{self, Painter};
use splice_ui::gp::widgets::{label, FontExt};
use splice_ui::gp::{fonts, theme, Pos2, Rect, Vec2};
use std::path::PathBuf;
use std::time::Duration;

/// Sizes of the resizable panels (egui `Panel` default sizes).
pub struct PanelSizes {
    /// Height of the upper half of the Edit page (`None` = 47 % of the window).
    pub upper_h: Option<f32>,
    pub pool_w: f32,
    pub inspector_w: f32,
    pub effects_w: f32,
    pub mixer_w: f32,
    pub media_inspector_w: f32,
    pub media_viewer_h: Option<f32>,
    pub audio_mixer_w: f32,
    pub audio_viewer_h: f32,
}

impl Default for PanelSizes {
    fn default() -> Self {
        Self {
            upper_h: None,
            pool_w: 430.0,
            inspector_w: 350.0,
            effects_w: 430.0,
            mixer_w: 350.0,
            media_inspector_w: 380.0,
            media_viewer_h: None,
            audio_mixer_w: 620.0,
            audio_viewer_h: 250.0,
        }
    }
}

pub struct EditorView {
    pub e: Editor,
    pub sizes: PanelSizes,
    pub focus: FocusHandle,
    /// Viewer images and drags.
    pub viewer: viewer::ViewerState,
    /// Timeline UI state (mouse press, menus, drop hover, filmstrip images).
    pub tl: timeline::TimelineUi,
    /// Pending "redraw soon" while nothing moves (egui `request_repaint_after`).
    idle_redraw: Option<Task<()>>,
    /// Preferences changed but not written yet.
    prefs_save: Option<Task<()>>,
    /// Media pool UI state (search field, thumbnails, context menu).
    pool_ui: media_pool::PoolUi,
    /// Open Add Effect / effect context menu of the inspector.
    fx_menu: Option<inspector_fx::FxMenu>,
}

impl Focusable for EditorView {
    fn focus_handle(&self, _: &gpui::App) -> FocusHandle {
        self.focus.clone()
    }
}

/// Opens `project` in a new editor window.
pub fn open(cx: &mut gpui::App, project: Project, demo: Option<PathBuf>) {
    let size = crate::app::window_size_env().unwrap_or((1680.0, 980.0));
    let maximize = crate::app::window_size_env().is_none() && cx.global::<Shell>().settings.prefs.open_maximized;
    let mut opts = super::window_options(cx, size, true);
    if maximize {
        if let Some(gpui::WindowBounds::Windowed(b)) = opts.window_bounds {
            opts.window_bounds = Some(gpui::WindowBounds::Maximized(b));
        }
    }
    cx.open_window(opts, |window, cx| {
        let mut editor = Editor::new(project, &cx.global::<Shell>().settings, demo);
        if let Some(note) = cx.global_mut::<Shell>().pending_toast.take() {
            editor.toast(note);
        }
        let view = cx.new(|cx| {
            let focus = cx.focus_handle();
            window.focus(&focus, cx);
            EditorView { e: editor, sizes: PanelSizes::default(), focus, viewer: Default::default(), tl: Default::default(), idle_redraw: None, prefs_save: None, pool_ui: Default::default(), fx_menu: None }
        });
        cx.global_mut::<Shell>().handles.editor = Some(view.downgrade());
        view
    }).detach_and_log_err(cx);
}

impl EditorView {
    fn sync_prefs(&mut self, cx: &mut Context<Self>) {
        let saved = cx.global::<Shell>().settings.prefs.clone();
        if self.e.prefs == saved {
            return;
        }
        self.e.apply_prefs(&saved);
        cx.global_mut::<Shell>().settings.prefs = self.e.prefs.clone();
        // Written shortly after the last change (sliders change on every move).
        self.prefs_save = Some(cx.spawn(async move |_, cx| {
            cx.background_executor().timer(Duration::from_millis(600)).await;
            let _ = cx.update(|cx| cx.global::<Shell>().settings.save());
        }));
    }

    fn handle_request(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        match self.e.take_request() {
            Some(EditorRequest::CloseProject) => {
                cx.defer_in(window, |_, window, cx| {
                    super::open_welcome(cx);
                    window.remove_window();
                });
            }
            Some(EditorRequest::Saved(name, path)) => cx.global_mut::<Shell>().settings.touch_recent(&name, path),
            None => {}
        }
    }

    fn schedule_redraw(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.e.animating() || self.e.engine.is_scrubbing() {
            self.idle_redraw = None;
            window.request_animation_frame();
        } else if self.idle_redraw.is_none() {
            self.idle_redraw = Some(cx.spawn(async move |this, cx| {
                cx.background_executor().timer(Duration::from_millis(120)).await;
                let _ = this.update(cx, |this, cx| {
                    this.idle_redraw = None;
                    cx.notify();
                });
            }));
        }
    }
}

impl Render for EditorView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        self.e.tick(None);
        self.sync_prefs(cx);
        self.handle_request(window, cx);
        self.schedule_redraw(window, cx);
        let page = match self.e.page {
            Page::Edit => self.edit_page(window, cx).into_any_element(),
            Page::Media => self.media_page(window, cx).into_any_element(),
            Page::Audio => self.audio_page(window, cx).into_any_element(),
            Page::Deliver => deliver::page(self, window, cx).into_any_element(),
        };
        let toast = self.e.toast_state().map(|(msg, alpha)| {
            div().absolute().bottom(px(56.0)).left_0().w_full().flex().justify_center().child(
                div()
                    .bg(theme::alpha(theme::BG_HEADER, alpha))
                    .border_1()
                    .border_color(theme::alpha(theme::LINE_SOFT, alpha))
                    .rounded(px(6.0))
                    .px(px(8.0))
                    .py(px(5.0))
                    .child(label(msg, &fonts::body(), theme::alpha(theme::TEXT, alpha))),
            )
        });
        let overlays = overlays::show(self, window, cx);
        let fx_menu = inspector_fx::menu(self, cx);
        div()
            .id("editor")
            .track_focus(&self.focus)
            .on_key_down(cx.listener(|this, ev: &gpui::KeyDownEvent, window, cx| {
                if shortcuts::key_down(this, ev, window, cx) {
                    cx.stop_propagation();
                    cx.notify();
                }
            }))
            .size_full()
            .relative()
            .flex()
            .flex_col()
            .bg(theme::BG)
            .font_id(&fonts::body())
            .text_color(theme::TEXT)
            .on_drop(cx.listener(|this, paths: &ExternalPaths, _, cx| {
                this.e.import_dropped(paths.paths().to_vec());
                cx.notify();
            }))
            .child(topbar::show(self, window, cx))
            .child(div().flex_1().min_h_0().child(page))
            .child(pagebar::show(self, window, cx))
            .children(toast)
            .children(overlays)
            .children(fx_menu)
            .child(splice_ui::gp::window::resize_borders())
    }
}

// ---------------------------------------------------------------- pages

/// egui `panel_frame()`: panel fill with a 1 px gap around it.
pub fn panel_frame() -> gpui::Div {
    div().bg(theme::BG_PANEL).m(px(1.0)).overflow_hidden().relative()
}


impl EditorView {
    fn edit_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let total_h = f32::from(window.viewport_size().height) - topbar::HEIGHT - pagebar::HEIGHT;
        let upper_h = self.sizes.upper_h.unwrap_or(total_h * 0.47).clamp(240.0, (total_h - 120.0).max(240.0));
        let show = (self.e.show.pool, self.e.show.inspector, self.e.show.effects, self.e.show.mixer);
        let view = cx.entity();
        let mut upper = div().h(px(upper_h)).flex_none().flex().relative().bg(theme::LINE);
        if show.0 {
            upper = upper.child(side(self.sizes.pool_w).child(panel_frame().size_full().child(media_pool::show(self, window, cx))));
        }
        upper = upper.child(div().flex_1().min_w_0().h_full().child(panel_frame().size_full().child(viewer::show_dual(self, window, cx))));
        if show.1 {
            upper = upper.child(side(self.sizes.inspector_w).child(panel_frame().size_full().child(inspector::show(self, window, cx))));
        }
        let mut lower = div().flex_1().min_h_0().flex().relative().bg(theme::LINE);
        if show.2 {
            lower = lower.child(side(self.sizes.effects_w).child(panel_frame().size_full().child(effects::show(self, window, cx))));
        }
        lower = lower.child(div().flex_1().min_w_0().h_full().child(panel_frame().size_full().child(timeline::show(self, window, cx))));
        if show.3 {
            lower = lower.child(side(self.sizes.mixer_w).child(panel_frame().size_full().child(mixer::show(self, window, cx, false))));
        }
        // Splitters on the panel boundaries.
        if show.0 {
            upper = upper.child(self.vsplit("split-pool", self.sizes.pool_w, 1.0, 260.0..=900.0, |s, v| s.pool_w = v, &view).left(px(self.sizes.pool_w - 3.0)));
        }
        if show.1 {
            upper = upper.child(self.vsplit("split-insp", self.sizes.inspector_w, -1.0, 280.0..=900.0, |s, v| s.inspector_w = v, &view).right(px(self.sizes.inspector_w - 3.0)));
        }
        if show.2 {
            lower = lower.child(self.vsplit("split-fx", self.sizes.effects_w, 1.0, 220.0..=900.0, |s, v| s.effects_w = v, &view).left(px(self.sizes.effects_w - 3.0)));
        }
        if show.3 {
            lower = lower.child(self.vsplit("split-mixer", self.sizes.mixer_w, -1.0, 200.0..=900.0, |s, v| s.mixer_w = v, &view).right(px(self.sizes.mixer_w - 3.0)));
        }
        let hsplit = {
            let view = view.clone();
            splitter("split-upper", false, upper_h, 1.0, 240.0..=(total_h - 120.0).max(240.0), move |v, _, cx| {
                view.update(cx, |this, cx| {
                    this.sizes.upper_h = Some(v);
                    cx.notify();
                })
            })
        };
        div()
            .size_full()
            .flex()
            .flex_col()
            .relative()
            .child(upper)
            .child(lower)
            .child(div().absolute().left_0().w_full().top(px(upper_h - 3.0)).h(px(6.0)).child(hsplit))
    }

    fn media_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let total_h = f32::from(window.viewport_size().height) - topbar::HEIGHT - pagebar::HEIGHT;
        let viewer_h = self.sizes.media_viewer_h.unwrap_or(total_h * 0.5).clamp(120.0, (total_h - 120.0).max(120.0));
        let view = cx.entity();
        let left = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .relative()
            .child(div().h(px(viewer_h)).flex_none().child(panel_frame().size_full().child(viewer::show_single(self, window, cx, true))))
            .child(div().flex_1().min_h_0().child(panel_frame().size_full().child(media_pool::show(self, window, cx))))
            .child(div().absolute().left_0().w_full().top(px(viewer_h - 3.0)).h(px(6.0)).child({
                let view = view.clone();
                splitter("split-media-viewer", false, viewer_h, 1.0, 120.0..=(total_h - 120.0).max(120.0), move |v, _, cx| {
                    view.update(cx, |this, cx| {
                        this.sizes.media_viewer_h = Some(v);
                        cx.notify();
                    })
                })
            }));
        div()
            .size_full()
            .flex()
            .relative()
            .bg(theme::LINE)
            .child(left)
            .child(side(self.sizes.media_inspector_w).child(panel_frame().size_full().child(inspector::show_media(self, window, cx))))
            .child(self.vsplit("split-media-insp", self.sizes.media_inspector_w, -1.0, 260.0..=900.0, |s, v| s.media_inspector_w = v, &view).right(px(self.sizes.media_inspector_w - 3.0)))
    }

    fn audio_page(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let view = cx.entity();
        let viewer_h = self.sizes.audio_viewer_h;
        let left = div()
            .flex_1()
            .min_w_0()
            .h_full()
            .flex()
            .flex_col()
            .relative()
            .child(div().h(px(viewer_h)).flex_none().child(panel_frame().size_full().child(viewer::show_single(self, window, cx, false))))
            .child(div().flex_1().min_h_0().child(panel_frame().size_full().child(timeline::show(self, window, cx))))
            .child(div().absolute().left_0().w_full().top(px(viewer_h - 3.0)).h(px(6.0)).child({
                let view = view.clone();
                splitter("split-audio-viewer", false, viewer_h, 1.0, 120.0..=800.0, move |v, _, cx| {
                    view.update(cx, |this, cx| {
                        this.sizes.audio_viewer_h = v;
                        cx.notify();
                    })
                })
            }));
        div()
            .size_full()
            .flex()
            .relative()
            .bg(theme::LINE)
            .child(left)
            .child(side(self.sizes.audio_mixer_w).child(panel_frame().size_full().child(mixer::show(self, window, cx, true))))
            .child(self.vsplit("split-audio-mixer", self.sizes.audio_mixer_w, -1.0, 300.0..=1200.0, |s, v| s.audio_mixer_w = v, &view).right(px(self.sizes.audio_mixer_w - 3.0)))
    }

    /// Splitter for a side panel whose width is `size`.
    fn vsplit(
        &self,
        id: &'static str,
        size: f32,
        grow: f32,
        range: std::ops::RangeInclusive<f32>,
        set: fn(&mut PanelSizes, f32),
        view: &Entity<Self>,
    ) -> gpui::Div {
        let view = view.clone();
        div().absolute().top_0().h_full().w(px(6.0)).child(splitter(id, true, size, grow, range, move |v, _, cx| {
            view.update(cx, |this, cx| {
                set(&mut this.sizes, v);
                cx.notify();
            })
        }))
    }
}

/// Fixed-width side panel column.
fn side(width: f32) -> gpui::Div {
    div().w(px(width)).flex_none().h_full()
}

/// A canvas that paints from the editor state: `f(view, painter, rect)`.
/// Paint does not redraw by itself; input handlers registered inside call
/// `view.update(cx, …)` and `cx.notify()`.
pub fn editor_canvas(view: &Entity<EditorView>, f: impl FnOnce(&mut EditorView, &mut Painter, Rect) + 'static) -> Canvas<()> {
    let view = view.clone();
    canvas(
        |_, _, _| (),
        move |b, (), window, cx| {
            view.update(cx, |this, cx| f(this, &mut Painter::new(window, cx), paint::rect(b)));
        },
    )
}

/// Pointer state while painting an [`interactive_canvas`].
#[derive(Clone, Copy, Debug)]
pub struct Pointer {
    /// The canvas is the topmost element under the mouse.
    pub hovered: bool,
    pub pos: Pos2,
}

impl Pointer {
    /// The mouse is over `r` (and nothing covers the canvas there).
    pub fn over(&self, r: Rect) -> bool {
        self.hovered && r.contains(self.pos)
    }
}

/// Mouse input for an [`interactive_canvas`]. `Down` and `Scroll` arrive
/// only over the canvas; `Move` and `Up` arrive everywhere (drags).
#[derive(Clone, Copy, Debug)]
pub enum CanvasEvent {
    Down {
        pos: Pos2,
        button: MouseButton,
        clicks: usize,
        #[allow(dead_code)] // same fields as the other events
        mods: Modifiers,
    },
    Move { pos: Pos2, pressed: Option<MouseButton>, mods: Modifiers, hovered: bool },
    Up { pos: Pos2, button: MouseButton, mods: Modifiers },
    /// Scroll `delta` in pixels (positive = content moves down/right).
    Scroll { pos: Pos2, delta: Vec2, mods: Modifiers },
}

type Handler = std::rc::Rc<dyn Fn(&mut EditorView, CanvasEvent, Rect, &mut Window, &mut Context<EditorView>) -> bool>;

/// A custom-drawn area: `paint(view, painter, rect, pointer)` draws from
/// the editor state; `input(view, event, rect, window, cx)` handles the
/// mouse and returns `true` when something changed (the window redraws).
pub fn interactive_canvas(
    view: &Entity<EditorView>,
    paint: impl FnOnce(&mut EditorView, &mut Painter, Rect, Pointer) + 'static,
    input: impl Fn(&mut EditorView, CanvasEvent, Rect, &mut Window, &mut Context<EditorView>) -> bool + 'static,
) -> Canvas<Hitbox> {
    let view = view.clone();
    let input: Handler = std::rc::Rc::new(input);
    canvas(
        |b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal),
        move |b, hitbox, window, cx| {
            let rect = paint::rect(b);
            let pointer = Pointer { hovered: hitbox.is_hovered(window), pos: paint::pos(window.mouse_position()) };
            view.update(cx, |this, cx| paint(this, &mut Painter::new(window, cx), rect, pointer));
            let send = {
                let view = view.clone();
                move |ev: CanvasEvent, input: &Handler, window: &mut Window, cx: &mut gpui::App| {
                    view.update(cx, |this, cx| {
                        if input(this, ev, rect, window, cx) {
                            cx.notify();
                        }
                    });
                }
            };
            let (s1, s2, s3, s4) = (send.clone(), send.clone(), send.clone(), send);
            let (i1, i2, i3, i4) = (input.clone(), input.clone(), input.clone(), input);
            let (h1, h2, h3) = (hitbox.clone(), hitbox.clone(), hitbox);
            window.on_mouse_event(move |ev: &MouseDownEvent, phase, window, cx| {
                if phase.bubble() && h1.is_hovered(window) {
                    s1(CanvasEvent::Down { pos: paint::pos(ev.position), button: ev.button, clicks: ev.click_count, mods: ev.modifiers }, &i1, window, cx);
                }
            });
            window.on_mouse_event(move |ev: &MouseMoveEvent, phase, window, cx| {
                if phase.bubble() {
                    let hovered = h2.is_hovered(window);
                    s2(CanvasEvent::Move { pos: paint::pos(ev.position), pressed: ev.pressed_button, mods: ev.modifiers, hovered }, &i2, window, cx);
                }
            });
            window.on_mouse_event(move |ev: &MouseUpEvent, phase, window, cx| {
                if phase.bubble() {
                    s3(CanvasEvent::Up { pos: paint::pos(ev.position), button: ev.button, mods: ev.modifiers }, &i3, window, cx);
                }
            });
            window.on_mouse_event(move |ev: &ScrollEvent, phase, window, cx| {
                if phase.bubble() && h3.is_hovered(window) {
                    let d = ev.delta.pixel_delta(px(20.0));
                    s4(CanvasEvent::Scroll { pos: paint::pos(ev.position), delta: Vec2::new(d.x.into(), d.y.into()), mods: ev.modifiers }, &i4, window, cx);
                }
            });
        },
    )
}

impl crate::gx::settings::SettingsHost for EditorView {
    fn prefs(&self) -> &crate::prefs::Prefs {
        &self.e.prefs
    }
    fn prefs_mut(&mut self) -> &mut crate::prefs::Prefs {
        &mut self.e.prefs
    }
    fn settings_page(&mut self) -> &mut usize {
        &mut self.e.settings_page
    }
    fn close_settings(&mut self) {
        self.e.settings_open = false;
    }
    fn engine(&self) -> Option<&splice_engine::Engine> {
        Some(&self.e.engine)
    }
}
