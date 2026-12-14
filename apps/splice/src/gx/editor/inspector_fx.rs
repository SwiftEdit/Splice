//! Inspector, Video tab: colour correction with looks (filters) and the
//! list of video effects with their parameters (GPUI version of
//! `crate::editor::inspector_fx`).

use super::animate::Spec;
use super::inspector::{section, Col};
use super::EditorView;
use crate::editor::Editor;
use gpui::{anchored, deferred, div, prelude::*, px, AnyElement, Context, Div, MouseButton, MouseDownEvent, Pixels, Point};
use splice_core::{Clip, ClipId, ColorAdjust, Fx, FxKind, Look, LookKind};
use splice_ui::gp::controls::{combo, MenuItem};
use splice_ui::gp::widgets::{button, checkbox, label, prop_row, selectable, separator, tooltip, FontExt};
use splice_ui::gp::{fonts, theme};
use splice_ui::icons;

/// An open effects menu (Add Effect or the right-click menu of an effect).
#[derive(Clone, Copy)]
pub enum FxMenu {
    /// Add Effect; `group` = the hovered group whose effects are shown.
    Add { clip: ClipId, pos: Point<Pixels>, group: Option<usize> },
    /// Context menu of effect `index`.
    Effect { clip: ClipId, index: usize, pos: Point<Pixels> },
}

fn set_clip(e: &mut Editor, id: ClipId, label: &str, live: bool, f: impl FnOnce(&mut Clip)) {
    let apply = |tl: &mut splice_core::Timeline| {
        if let Some(c) = tl.clip_mut(id) {
            f(c);
        }
    };
    if live {
        e.edit_live(label, apply);
    } else {
        e.edit(label, apply);
    }
}

pub fn color_section(v: &mut EditorView, cx: &mut Context<EditorView>, col: &mut Col, clip: &Clip) {
    let id = clip.id;
    section(v, cx, col, "Color", clip.look.is_some() || !clip.color.is_neutral(), |_, cx, col| {
        let current = clip.look.map(|l| l.kind.name()).unwrap_or("None");
        let (look, view) = (clip.look, cx.entity());
        let filter = combo(("look", id.0 as usize), current, move || {
            let pick = |l: Option<LookKind>| {
                let view = view.clone();
                move |_: &mut gpui::Window, cx: &mut gpui::App| {
                    view.update(cx, |this, cx| {
                        let amount = look.map(|l| l.amount).unwrap_or(1.0);
                        set_clip(&mut this.e, id, "Filter", false, |c| c.look = l.map(|kind| Look { kind, amount }));
                        cx.notify();
                    })
                }
            };
            let mut items = vec![MenuItem::item("None", look.is_none(), pick(None))];
            for (group, looks) in LookKind::GROUPS {
                items.push(MenuItem::Heading((*group).into()));
                for l in looks.iter().copied() {
                    items.push(MenuItem::item(l.name(), look.map(|c| c.kind) == Some(l), pick(Some(l))));
                }
            }
            items
        })
        .width(190.0);
        col.add(prop_row("Filter", filter));
        if let Some(look) = clip.look {
            let s = Spec::new(0.0, 1.0, 2, "").slider(cx, ("look-amount", id.0 as usize), look.amount as f64, move |this, a| {
                set_clip(&mut this.e, id, "Filter Strength", true, |c| c.look = Some(Look { amount: a as f32, ..look }));
            });
            col.add(prop_row("Strength", s));
        }
        col.space(4.0);
        type Field = fn(&mut ColorAdjust) -> &mut f32;
        let rows: [(&'static str, Field, f64, f64); 10] = [
            ("Exposure", |c| &mut c.exposure, -3.0, 3.0),
            ("Contrast", |c| &mut c.contrast, -1.0, 1.0),
            ("Saturation", |c| &mut c.saturation, -1.0, 1.0),
            ("Vibrance", |c| &mut c.vibrance, -1.0, 1.0),
            ("Temperature", |c| &mut c.temperature, -1.0, 1.0),
            ("Tint", |c| &mut c.tint, -1.0, 1.0),
            ("Highlights", |c| &mut c.highlights, -1.0, 1.0),
            ("Shadows", |c| &mut c.shadows, -1.0, 1.0),
            ("Fade", |c| &mut c.fade, 0.0, 1.0),
            ("Hue", |c| &mut c.hue, -180.0, 180.0),
        ];
        for (name, field, lo, hi) in rows {
            let mut c = clip.color;
            let value = *field(&mut c) as f64;
            let s = Spec::new(lo, hi, 2, "").slider(cx, gpui::ElementId::Name(format!("color-{name}-{}", id.0).into()), value, move |this, x| {
                let mut c = c;
                *field(&mut c) = x as f32;
                set_clip(&mut this.e, id, "Color", true, |cl| cl.color = c);
            });
            col.add(prop_row(name, s));
        }
        if !clip.color.is_neutral() || clip.look.is_some() {
            col.add(div().flex().child(button("color-reset", format!("{}  Reset Color", icons::ROTATE)).on_click(cx.listener(move |this, _, _, cx| {
                set_clip(&mut this.e, id, "Reset Color", false, |cl| {
                    cl.color = ColorAdjust::default();
                    cl.look = None;
                });
                cx.notify();
            }))));
        }
    });
}

pub fn fx_section(v: &mut EditorView, cx: &mut Context<EditorView>, col: &mut Col, clip: &Clip) {
    let id = clip.id;
    section(v, cx, col, "Effects", !clip.fx.is_empty(), |_, cx, col| {
        for (i, fx) in clip.fx.iter().enumerate() {
            effect_rows(cx, col, id, i, fx, clip.fx.len());
        }
        if clip.fx.is_empty() {
            col.add(div().font_id(&fonts::regular(11.0)).text_color(theme::TEXT_FAINT).child("Drag an effect from the Effects Library onto the clip, or add one here."));
        }
        col.space(4.0);
        let add = button("fx-add", format!("{}  Add Effect", icons::PLUS)).on_mouse_down(
            MouseButton::Left,
            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                this.fx_menu = Some(FxMenu::Add { clip: id, pos: ev.position, group: None });
                cx.notify();
            }),
        );
        col.add(div().flex().child(add));
    });
}

fn effect_rows(cx: &mut Context<EditorView>, col: &mut Col, id: ClipId, i: usize, fx: &Fx, count: usize) {
    col.space(3.0);
    let enabled = fx.enabled;
    let on = checkbox(("fx-on", i), enabled, "").tooltip(tooltip("Effect on or off")).on_click(cx.listener(move |this, _, _, cx| {
        set_clip(&mut this.e, id, "Effect On/Off", false, |c| c.fx[i].enabled = !enabled);
        cx.notify();
    }));
    let small = |key: &'static str, icon: &'static str, tip: &'static str| button((key, i), icon).px(px(4.0)).py(px(0.0)).min_h(px(16.0)).tooltip(tooltip(tip));
    let mut right = div().flex().items_center().gap(px(6.0));
    if i + 1 < count {
        right = right.child(small("fx-down", icons::CHEVRON_DOWN, "Move down (applied later)").on_click(cx.listener(move |this, _, _, cx| {
            set_clip(&mut this.e, id, "Move Effect", false, |c| c.fx.swap(i, i + 1));
            cx.notify();
        })));
    }
    right = right.child(small("fx-remove", icons::TRASH, "Remove").on_click(cx.listener(move |this, _, _, cx| {
        set_clip(&mut this.e, id, "Remove Effect", false, |c| {
            c.fx.remove(i);
        });
        cx.notify();
    })));
    let header = div()
        .id(("fx-header", i))
        .flex()
        .items_center()
        .gap(px(6.0))
        .child(on)
        .child(label(fx.kind.name(), &fonts::semibold(12.0), if fx.enabled { theme::TEXT } else { theme::TEXT_FAINT }))
        .child(div().flex_1())
        .child(right)
        .on_mouse_down(
            MouseButton::Right,
            cx.listener(move |this, ev: &MouseDownEvent, _, cx| {
                this.fx_menu = Some(FxMenu::Effect { clip: id, index: i, pos: ev.position });
                cx.notify();
            }),
        );
    col.add(header);
    for (k, spec) in fx.kind.params().iter().enumerate() {
        let decimals = if spec.step > 0.0 { 0 } else { 2 };
        let s = Spec::new(spec.min as f64, spec.max as f64, decimals, "").slider(cx, gpui::ElementId::Name(format!("fx-{}-{i}-{k}", id.0).into()), fx.params[k] as f64, move |this, x| {
            set_clip(&mut this.e, id, "Effect", true, |c| c.fx[i].params[k] = x as f32);
        });
        let s = if enabled { s } else { div().opacity(0.5).child(s).into_any_element() };
        col.add(prop_row(spec.name, s));
    }
}

fn menu_frame() -> Div {
    div().flex().flex_col().min_w(px(150.0)).p(px(4.0)).bg(theme::BG_HEADER).border_1().border_color(theme::LINE_SOFT).rounded(px(6.0)).shadow_lg().occlude()
}

/// The open effects menu, if any (drawn above everything).
pub fn menu(v: &mut EditorView, cx: &mut Context<EditorView>) -> Option<AnyElement> {
    let m = v.fx_menu?;
    let close = |this: &mut EditorView| this.fx_menu = None;
    let (body, pos) = match m {
        FxMenu::Add { clip, pos, group } => {
            let mut main = menu_frame();
            let groups: Vec<_> = FxKind::GROUPS.iter().filter(|g| !g.0.is_empty()).collect();
            for (gi, (name, _)) in groups.iter().enumerate() {
                let row = selectable(("fx-group", gi), *name, group == Some(gi))
                    .w_full()
                    .child(div().flex_1())
                    .child(label(icons::CHEVRON_RIGHT, &fonts::regular(12.0), theme::TEXT_DIM))
                    .on_hover(cx.listener(move |this, hovered: &bool, _, cx| {
                        if let (true, Some(FxMenu::Add { group, .. })) = (*hovered, this.fx_menu.as_mut()) {
                            *group = Some(gi);
                            cx.notify();
                        }
                    }));
                main = main.child(row);
            }
            let mut outer = div().flex().items_start().child(main);
            if let Some((_, kinds)) = group.and_then(|g| groups.get(g)) {
                let mut sub = menu_frame().mt(px(4.0 + group.unwrap_or(0) as f32 * 24.0));
                for (k, kind) in kinds.iter().copied().enumerate() {
                    sub = sub.child(selectable(("fx-kind", k), kind.name(), false).w_full().tooltip(tooltip(kind.description())).on_click(cx.listener(move |this, _, _, cx| {
                        set_clip(&mut this.e, clip, "Add Effect", false, |c| c.fx.push(Fx::new(kind)));
                        close(this);
                        cx.notify();
                    })));
                }
                outer = outer.child(sub);
            }
            (outer, pos)
        }
        FxMenu::Effect { clip, index: i, pos } => {
            let entry = |key: &'static str, text: &'static str, f: fn(&mut Clip, usize)| {
                selectable(key, text, false).w_full().on_click(cx.listener(move |this, _, _, cx| {
                    set_clip(&mut this.e, clip, text_label(key), false, |c| {
                        if i < c.fx.len() {
                            f(c, i);
                        }
                    });
                    close(this);
                    cx.notify();
                }))
            };
            let mut main = menu_frame();
            if i > 0 {
                main = main.child(entry("fx-up", "Move Up", |c, i| c.fx.swap(i, i - 1)));
            }
            main = main
                .child(entry("fx-dup", "Duplicate", |c, i| {
                    let copy = c.fx[i];
                    c.fx.insert(i + 1, copy);
                }))
                .child(separator())
                .child(entry("fx-reset", "Reset Values", |c, i| c.fx[i] = Fx { enabled: c.fx[i].enabled, ..Fx::new(c.fx[i].kind) }));
            (div().child(main), pos)
        }
    };
    let body = body.on_mouse_down_out(cx.listener(move |this, _, _, cx| {
        close(this);
        cx.notify();
    }));
    Some(deferred(anchored().position(pos).snap_to_window().child(body)).with_priority(1).into_any_element())
}

/// Undo labels of the context menu entries (same as egui).
fn text_label(key: &str) -> &'static str {
    match key {
        "fx-up" => "Move Effect",
        "fx-dup" => "Duplicate Effect",
        _ => "Reset Effect",
    }
}
