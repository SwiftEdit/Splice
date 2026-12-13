//! Timeline menus: clip / timeline / track context menus, the add-track
//! menu, the speaker menu, and a menu button with a tooltip.
//!
//! egui submenus ("Channel Format ⏵") open in place of their parent menu
//! at the same spot (the GPUI popup menu has no hover submenus).

use super::super::shared::layout_menu;
use super::super::EditorView;
use super::MenuKind;
use crate::editor::timeline::{headers as logic_headers, interact as logic};
use crate::layouts::Target;
use gpui::{anchored, deferred, div, prelude::*, px, AnyElement, App, ElementId, Entity, Window};
use splice_core::{ChannelLayout, TrackId, TrackKind};
use splice_ui::gp::controls::{menu_list, MenuItem};
use splice_ui::gp::widgets::with_tooltip;
use splice_ui::icons;
use std::rc::Rc;

const MENU_W: f32 = 180.0;

/// Runs `f` on the editor view and redraws.
fn act(view: &Entity<EditorView>, f: impl Fn(&mut EditorView) + 'static) -> impl Fn(&mut Window, &mut App) + 'static {
    let view = view.clone();
    move |_, cx| {
        view.update(cx, |this, cx| {
            f(this);
            cx.notify();
        })
    }
}

/// Opens `kind` as a (sub)menu at the mouse.
fn open(view: &Entity<EditorView>, kind: MenuKind) -> impl Fn(&mut Window, &mut App) + 'static {
    let view = view.clone();
    move |window, cx| {
        let pos = window.mouse_position();
        view.update(cx, |this, cx| {
            this.tl.open_menu(pos, kind);
            cx.notify();
        })
    }
}

fn submenu(label: String, action: impl Fn(&mut Window, &mut App) + 'static) -> MenuItem {
    MenuItem::command(label, icons::CHEVRON_RIGHT, action)
}

/// The open context menu, if any, at its position.
pub fn popup(v: &mut EditorView, view: &Entity<EditorView>) -> Option<AnyElement> {
    let menu = v.tl.menu.as_ref()?;
    let (pos, gen) = (menu.pos, v.tl.menu_gen);
    let items = match menu.kind {
        MenuKind::Tracks => tracks_menu(v, view),
        MenuKind::Track(id) => track_menu(v, view, id),
        MenuKind::ChannelFormat(id) => layout_menu(view, Target::Track(id), v.e.project.timeline.track(id).map(|t| t.layout)),
        MenuKind::Speaker(id) => {
            let current = v.e.project.timeline.track(id).and_then(|t| t.speaker);
            speaker_menu(view, id, current, v.e.project.timeline.master_layout)
        }
        MenuKind::NewTrackLayout => layout_menu(view, Target::NewTrack, None),
    };
    let close: Rc<dyn Fn(&mut Window, &mut App)> = {
        let view = view.clone();
        Rc::new(move |_, cx| {
            view.update(cx, |this, cx| {
                // A submenu opened by the pick has a newer generation: keep it.
                if this.tl.menu_gen == gen {
                    this.tl.menu = None;
                    cx.notify();
                }
            })
        })
    };
    let close_out = close.clone();
    let list = menu_list(items, MENU_W, close).on_mouse_down_out(move |_, window, cx| close_out(window, cx));
    Some(deferred(anchored().position(pos).snap_to_window().child(list)).with_priority(1).into_any_element())
}

/// Right click on the tracks: the clip menu, or the timeline menu on empty space.
fn tracks_menu(v: &EditorView, view: &Entity<EditorView>) -> Vec<MenuItem> {
    let e = &v.e;
    let Some(id) = e.tl_view.context_clip else {
        let mut items = vec![MenuItem::Heading("Timeline".into())];
        items.extend(add_track_items(view, e.project.timeline.master_layout));
        return items;
    };
    let Some(clip) = e.project.timeline.clip(id) else { return Vec::new() };
    let mut items = vec![
        MenuItem::Heading(clip.name.clone().into()),
        MenuItem::Separator,
        MenuItem::item(format!("{}  Split at Playhead", icons::BLADE), false, act(view, |v| v.e.split_at_playhead())),
        MenuItem::item(format!("{}  Delete", icons::TRASH), false, act(view, |v| v.e.delete_selection(false))),
        MenuItem::item(format!("{}  Ripple Delete", icons::TRASH), false, act(view, |v| v.e.delete_selection(true))),
        MenuItem::Separator,
        MenuItem::item(format!("{}  Cross Dissolve In (1 s)", icons::TRANSITION), false, act(view, move |v| logic::cross_dissolve(&mut v.e, id))),
    ];
    if clip.transition.is_some() {
        let f = act(view, move |v| crate::editor::inspector_video::set_transition(&mut v.e, id, None));
        items.push(MenuItem::item(format!("{}  Remove Transition", icons::CLOSE), false, f));
    }
    if clip.fade_in > 0 || clip.fade_out > 0 {
        items.push(MenuItem::item(format!("{}  Remove Fades", icons::CLOSE), false, act(view, move |v| v.e.set_fades(&[id], Some(0), Some(0)))));
    }
    let verb = if clip.enabled { "Disable" } else { "Enable" };
    items.push(MenuItem::item(format!("{}  {verb} Clip", icons::EYE), false, act(view, move |v| logic::toggle_enabled(&mut v.e, id))));
    if clip.link.is_some() {
        items.push(MenuItem::item(format!("{}  Unlink Audio/Video", icons::LINK), false, act(view, move |v| logic::unlink(&mut v.e, id))));
    } else if e.selection.len() > 1 {
        items.push(MenuItem::item(format!("{}  Link Selected", icons::LINK), false, act(view, |v| logic::link_selected(&mut v.e))));
    }
    let media = clip.media;
    items.push(MenuItem::item(
        format!("{}  Open in Source Viewer", icons::EYE),
        false,
        act(view, move |v| {
            let frame = v.e.project.timeline.clip(id).map(|c| c.source_in).unwrap_or(0);
            v.e.load_source(media);
            v.e.source.frame = frame;
        }),
    ));
    items
}

/// Right click on a track header.
fn track_menu(v: &EditorView, view: &Entity<EditorView>, id: TrackId) -> Vec<MenuItem> {
    let tl = &v.e.project.timeline;
    let Some(track) = tl.track(id) else { return Vec::new() };
    let mut items = vec![MenuItem::Heading(format!("{} · {}", tl.track_label(id), track.name).into()), MenuItem::Separator];
    if track.kind == TrackKind::Audio {
        items.push(submenu(format!("{}  Channel Format", icons::SPEAKER), open(view, MenuKind::ChannelFormat(id))));
        items.push(submenu(format!("{}  Output Speaker", icons::SPEAKERPHONE), open(view, MenuKind::Speaker(id))));
    }
    items.extend(add_track_items(view, tl.master_layout));
    items.push(MenuItem::Separator);
    items.push(MenuItem::item(format!("{}  Delete Track", icons::TRASH), false, act(view, move |v| v.e.edit("Delete Track", |tl| tl.remove_track(id)))));
    items
}

/// All track kinds: adding a 5.1 or 7.1 track is one click.
pub fn add_track_items(view: &Entity<EditorView>, master: ChannelLayout) -> Vec<MenuItem> {
    let mut items = vec![
        MenuItem::item(format!("{}  Video Track", icons::MOVIE), false, act(view, |v| {
            v.e.add_track(TrackKind::Video, ChannelLayout::Stereo);
        })),
        MenuItem::Separator,
    ];
    for (l, icon) in [(ChannelLayout::Mono, icons::MIC), (ChannelLayout::Stereo, icons::VOLUME_2), (ChannelLayout::Surround51, icons::SPEAKER)] {
        items.push(MenuItem::item(format!("{icon}  Audio Track · {}", l.name()), false, act(view, move |v| {
            v.e.add_track(TrackKind::Audio, l);
        })));
    }
    items.push(submenu(format!("{}  Audio Track · other layout", icons::SPEAKERPHONE), open(view, MenuKind::NewTrackLayout)));
    items.push(MenuItem::Separator);
    let text = format!("{}  One Track per Speaker · {} ({} tracks)", icons::SPEAKER, master.badge(), master.channels());
    items.push(MenuItem::item(text, false, act(view, |v| logic_headers::add_speaker_tracks(&mut v.e))));
    items
}

/// Picks the single speaker a track plays on (or normal panning).
pub fn speaker_menu(view: &Entity<EditorView>, id: TrackId, current: Option<u8>, master: ChannelLayout) -> Vec<MenuItem> {
    let mut items = vec![MenuItem::item("Normal panning", current.is_none(), act(view, move |v| logic_headers::set_speaker(&mut v.e, id, None))), MenuItem::Separator];
    for sp in master.speakers() {
        let bit = sp.bit;
        items.push(MenuItem::item(format!("{}  ·  {}", sp.label, sp.name), current == Some(bit), act(view, move |v| logic_headers::set_speaker(&mut v.e, id, Some(bit)))));
    }
    items
}

#[derive(Default)]
struct Open(bool);

/// egui `Popup::menu` on a widget with a hover text: `trigger` (a div)
/// opens `items` below it. `drop` is the trigger height + gap.
#[derive(IntoElement)]
pub struct MenuTrigger {
    id: ElementId,
    trigger: gpui::Div,
    tip: String,
    drop: f32,
    items: Box<dyn FnOnce() -> Vec<MenuItem>>,
}

pub fn menu_trigger(id: impl Into<ElementId>, trigger: gpui::Div, tip: String, drop: f32, items: impl FnOnce() -> Vec<MenuItem> + 'static) -> MenuTrigger {
    MenuTrigger { id: id.into(), trigger, tip, drop, items: Box::new(items) }
}

impl RenderOnce for MenuTrigger {
    fn render(self, window: &mut Window, cx: &mut App) -> impl IntoElement {
        let open = window.use_keyed_state(self.id.clone(), cx, |_, _| Open(false));
        let is_open = open.read(cx).0;
        let (o1, o2) = (open.clone(), open);
        let trigger = with_tooltip(self.trigger.id(self.id.clone()), &self.tip).on_click(move |_, _, cx| {
            o1.update(cx, |o, cx| {
                o.0 = !o.0;
                cx.notify();
            })
        });
        let mut root = div().relative().flex_none().child(trigger);
        if is_open {
            let close: Rc<dyn Fn(&mut Window, &mut App)> = Rc::new(move |_, cx| {
                o2.update(cx, |o, cx| {
                    o.0 = false;
                    cx.notify();
                })
            });
            let close_out = close.clone();
            let menu = menu_list((self.items)(), MENU_W, close).on_mouse_down_out(move |_, window, cx| close_out(window, cx));
            root = root.child(deferred(anchored().snap_to_window().child(div().mt(px(self.drop)).child(menu))).with_priority(1));
        }
        root
    }
}
