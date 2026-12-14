//! "New Project" dialog (GPUI version of `crate::new_project::view`).

use crate::layouts::{self, Target};
use crate::new_project::formats::{ASPECTS, RATES};
use crate::new_project::{NewProjectDialog, NewProjectSpec};
use gpui::{canvas, div, prelude::*, px, Context, Entity, HitboxBehavior, Window};
use splice_core::ChannelLayout;
use splice_ui::gp::controls::{combo, dialog_frame, drag_value, modal, MenuItem};
use splice_ui::gp::input::{InputEvent, TextInput};
use splice_ui::gp::paint::{self, Painter};
use splice_ui::gp::widgets::{button, checkbox, label, tooltip, FontExt};
use splice_ui::gp::{fonts, theme, vec2, Align2, Rect, Vec2};
use splice_ui::icons;

pub struct NewProjectView {
    pub dialog: NewProjectDialog,
    pub result: Option<NewProjectSpec>,
    name: Entity<TextInput>,
}

impl NewProjectView {
    pub fn new(_window: &mut Window, cx: &mut Context<Self>) -> Self {
        let dialog = NewProjectDialog::default();
        let name = cx.new(|cx| TextInput::new(cx, dialog.name.clone()).margin(8.0, 6.0));
        cx.subscribe(&name, |this, _, ev: &InputEvent, _| {
            if let InputEvent::Changed(t) = ev {
                this.dialog.name = t.clone();
            }
        })
        .detach();
        Self { dialog, result: None, name }
    }

    /// Screenshot preset (`NewProjectDialog::showcase`), name field included.
    pub fn showcase(&mut self, cx: &mut Context<Self>) {
        self.dialog.showcase();
        let name = self.dialog.name.clone();
        self.name.update(cx, |n, cx| n.set_text(name, cx));
        cx.notify();
    }

    fn close(&mut self, cx: &mut Context<Self>) {
        self.dialog.open = false;
        cx.notify();
    }
}

impl Render for NewProjectView {
    fn render(&mut self, window: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        if !self.dialog.open {
            return div().into_any_element();
        }
        if let Some((target, l)) = super::designer::take_result(&mut self.dialog.designer) {
            match target {
                Target::NewTrack => self.dialog.audio_layout = l,
                _ => self.dialog.set_master(l),
            }
        }
        let body = dialog_frame(22.0)
            .w(px(744.0))
            .flex()
            .flex_col()
            .gap(px(5.0))
            .font_id(&fonts::body())
            .text_color(theme::TEXT)
            .child(label("New Project", &fonts::semibold(20.0), theme::TEXT))
            .child(label("Resolution and frame rate are fixed per project. The audio master bus can be changed later.", &fonts::body(), theme::TEXT_FAINT))
            .child(div().h(px(9.0)))
            .child(heading("PROJECT NAME"))
            .child(self.name.clone())
            .child(self.format_section(cx))
            .child(self.rate_section(cx))
            .child(self.audio_section(cx))
            .child(div().h(px(13.0)))
            .child(
                div()
                    .flex()
                    .justify_end()
                    .gap(px(6.0))
                    .child(button("np-cancel", "Cancel").min_w(px(90.0)).h(px(34.0)).on_click(cx.listener(|this, _, _, cx| this.close(cx))))
                    .child(
                        button("np-create", format!("{}  Create Project", icons::PLUS))
                            .min_w(px(170.0))
                            .h(px(34.0))
                            .bg(theme::ACCENT)
                            .text_color(gpui::black())
                            .font_id(&fonts::semibold(13.5))
                            .on_click(cx.listener(|this, _, _, cx| {
                                this.result = Some(this.dialog.spec());
                                this.close(cx);
                            })),
                    ),
            );
        let designer = super::designer::render(&mut self.dialog.designer, window, cx);
        // Covers the window, so the modal (which fills its parent) centres
        // in the window instead of on its top edge.
        div()
            .absolute()
            .top_0()
            .left_0()
            .size_full()
            .child(modal("new-project", body, {
                let this = cx.entity().downgrade();
                move |_, cx| {
                    let _ = this.update(cx, |this, cx| {
                        if this.dialog.designer.open.is_none() {
                            this.close(cx)
                        }
                    });
                }
            }))
            .children(designer)
            .into_any_element()
    }
}

fn heading(text: &str) -> impl IntoElement {
    div().pt(px(7.0)).pb(px(2.0)).child(label(text.to_string(), &fonts::semibold(10.5), theme::TEXT_FAINT))
}

fn chip(id: impl Into<gpui::ElementId>, text: &str, on: bool) -> gpui::Stateful<gpui::Div> {
    let b = button(id, text.to_string()).h(px(26.0));
    if on {
        b.bg(theme::ACCENT).text_color(gpui::black())
    } else {
        b
    }
}

impl NewProjectView {
    fn format_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.dialog;
        let mut tiles = div().flex().gap(px(6.0));
        for (i, a) in ASPECTS.iter().enumerate() {
            tiles = tiles.child(aspect_tile(i, a.label, a.ratio, d.aspect == i).tooltip(tooltip(a.hint)).on_click(cx.listener(move |this, _, _, cx| {
                this.dialog.aspect = i;
                this.dialog.size = Some(ASPECTS[i].sizes.len().saturating_sub(1).min(1));
                cx.notify();
            })));
        }
        let mut sizes = div().flex().flex_wrap().items_center().gap(px(6.0));
        for (i, (text, w, h)) in ASPECTS[d.aspect].sizes.iter().enumerate() {
            sizes = sizes.child(chip(("np-size", i), text, d.size == Some(i)).tooltip(tooltip(format!("{w} × {h}"))).on_click(cx.listener(move |this, _, _, cx| {
                this.dialog.size = Some(i);
                cx.notify();
            })));
        }
        sizes = sizes.child(chip("np-custom", "Custom", d.size.is_none()).on_click(cx.listener(|this, _, _, cx| {
            this.dialog.custom = this.dialog.frame_size();
            this.dialog.size = None;
            cx.notify();
        })));
        if d.size.is_none() {
            let this = cx.entity().downgrade();
            let that = this.clone();
            sizes = sizes
                .child(drag_value("np-w", d.custom.0 as f64, 16.0..=16384.0, move |v, _, cx| {
                    let _ = this.update(cx, |t, cx| {
                        t.dialog.custom.0 = v as u32;
                        cx.notify();
                    });
                }).suffix(" px"))
                .child(label("×", &fonts::body(), theme::TEXT))
                .child(drag_value("np-h", d.custom.1 as f64, 16.0..=16384.0, move |v, _, cx| {
                    let _ = that.update(cx, |t, cx| {
                        t.dialog.custom.1 = v as u32;
                        cx.notify();
                    });
                }).suffix(" px"));
        }
        div()
            .flex()
            .flex_col()
            .gap(px(5.0))
            .child(heading("FORMAT"))
            .child(tiles)
            .child(label(ASPECTS[d.aspect].hint, &fonts::small(), theme::TEXT_FAINT))
            .child(heading("RESOLUTION"))
            .child(sizes)
    }

    fn rate_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let mut row = div().flex().flex_wrap().items_center().gap(px(6.0));
        for (i, (text, _, _)) in RATES.iter().enumerate() {
            row = row.child(chip(("np-rate", i), text, self.dialog.rate == i).on_click(cx.listener(move |this, _, _, cx| {
                this.dialog.rate = i;
                cx.notify();
            })));
        }
        row = row.child(label("fps", &fonts::body(), theme::TEXT_FAINT));
        div().flex().flex_col().gap(px(5.0)).child(heading("FRAME RATE")).child(row)
    }

    fn audio_section(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let d = &self.dialog;
        let this = cx.entity().downgrade();
        let set = move |f: Box<dyn Fn(&mut NewProjectDialog)>| {
            let this = this.clone();
            move |_: &mut Window, cx: &mut gpui::App| {
                let _ = this.update(cx, |t, cx| {
                    f(&mut t.dialog);
                    cx.notify();
                });
            }
        };
        let master = d.master;
        let master_combo = combo("np-master", format!("{}  ·  {}", layouts::display_name(master), master.badge()), {
            let set = set.clone();
            move || layout_items(Some(master), move |pick| Box::new(set(Box::new(move |d| apply_pick(d, Target::Master, pick)))))
        })
        .width(220.0);
        let speakers = button("np-speakers", format!("{}  Speakers…", icons::SPEAKERPHONE)).on_click(cx.listener(move |this, _, _, cx| {
            this.dialog.designer.open(Target::Master, this.dialog.master);
            cx.notify();
        }));
        let row_label = |t: &str| label(t.to_string(), &fonts::body(), theme::TEXT_DIM).w(px(84.0)).flex_none();
        let mut tracks = div().flex().items_center().gap(px(6.0)).child(
            drag_value("np-video", d.video_tracks as f64, 1.0..=8.0, {
                let set = set.clone();
                move |v, w, cx| set(Box::new(move |d| d.video_tracks = v as usize))(w, cx)
            })
            .suffix(" video"),
        );
        if d.speaker_tracks {
            tracks = tracks.child(label(format!("{} audio, one per speaker", d.master.channels()), &fonts::body(), theme::TEXT));
        } else {
            let al = d.audio_layout;
            tracks = tracks
                .child(
                    drag_value("np-audio", d.audio_tracks as f64, 0.0..=16.0, {
                        let set = set.clone();
                        move |v, w, cx| set(Box::new(move |d| d.audio_tracks = v as usize))(w, cx)
                    })
                    .suffix(" audio"),
                )
                .child(
                    combo("np-track-format", format!("{} each", al.badge()), {
                        let set = set.clone();
                        move || layout_items(Some(al), move |pick| Box::new(set(Box::new(move |d| apply_pick(d, Target::NewTrack, pick)))))
                    })
                    .width(96.0),
                );
        }
        let speaker_tracks = d.speaker_tracks;
        div()
            .flex()
            .flex_col()
            .gap(px(8.0))
            .child(heading("AUDIO"))
            .child(div().flex().items_center().gap(px(14.0)).child(row_label("Master bus")).child(div().flex().gap(px(6.0)).child(master_combo).child(speakers)))
            .child(div().flex().items_center().gap(px(14.0)).child(row_label("Starting tracks")).child(tracks))
            .child(
                div().flex().items_center().gap(px(14.0)).child(div().w(px(84.0))).child(
                    checkbox("np-speaker-tracks", speaker_tracks, "One audio track per speaker")
                        .tooltip(tooltip("Each track plays on exactly one speaker of the master format (L, R, C, LFE, Ls, Rs …). Files are split by channel onto these tracks."))
                        .on_click(cx.listener(|this, _, _, cx| {
                            this.dialog.speaker_tracks = !this.dialog.speaker_tracks;
                            cx.notify();
                        })),
                ),
            )
    }
}

#[derive(Clone, Copy)]
pub enum LayoutPick {
    Layout(ChannelLayout),
    Custom,
}

fn apply_pick(d: &mut NewProjectDialog, target: Target, pick: LayoutPick) {
    match (pick, target) {
        (LayoutPick::Layout(l), Target::NewTrack) => d.audio_layout = l,
        (LayoutPick::Layout(l), _) => d.set_master(l),
        (LayoutPick::Custom, t) => {
            let start = if t == Target::NewTrack { d.audio_layout } else { d.master };
            d.designer.open(t, start);
        }
    }
}

/// Items of the speaker layout menu (`crate::layouts::menu`): quick presets,
/// more presets, the user's own layouts and "Custom…".
pub fn layout_items(current: Option<ChannelLayout>, pick: impl Fn(LayoutPick) -> Box<dyn Fn(&mut Window, &mut gpui::App)> + 'static) -> Vec<MenuItem> {
    let mut items = Vec::new();
    let item = |l: ChannelLayout, name: &str, pick: &dyn Fn(LayoutPick) -> Box<dyn Fn(&mut Window, &mut gpui::App)>| {
        let f = pick(LayoutPick::Layout(l));
        MenuItem::item(format!("{name}  ·  {}", l.badge()), current == Some(l), move |w, cx| f(w, cx))
    };
    for (name, l) in splice_core::PRESETS.iter().filter(|p| ChannelLayout::ALL.contains(&p.1)) {
        items.push(item(*l, name, &pick));
    }
    items.push(MenuItem::Heading(format!("{}  MORE PRESETS", icons::SPEAKERPHONE).into()));
    for (name, l) in splice_core::PRESETS.iter().filter(|p| !ChannelLayout::ALL.contains(&p.1)) {
        items.push(item(*l, name, &pick));
    }
    let own = layouts::user_layouts();
    if !own.is_empty() {
        items.push(MenuItem::Separator);
        items.push(MenuItem::Heading("MY LAYOUTS".into()));
        for u in own {
            items.push(item(u.layout, &u.name, &pick));
        }
    }
    items.push(MenuItem::Separator);
    let f = pick(LayoutPick::Custom);
    items.push(MenuItem::item(format!("{}  Custom speaker layout…", icons::ADJUSTMENTS), false, move |w, cx| f(w, cx)));
    items
}

/// Tile with a rectangle in the frame's proportions.
fn aspect_tile(i: usize, text: &'static str, ratio: f32, on: bool) -> gpui::Stateful<gpui::Div> {
    div().id(("aspect", i)).w(px(90.0)).h(px(76.0)).flex_none().child(
        canvas(
            |b, window, _| window.insert_hitbox(b, HitboxBehavior::Normal),
            move |b, hitbox, window, cx| {
                let hovered = hitbox.is_hovered(window);
                let rect = paint::rect(b);
                let mut p = Painter::new(window, cx);
                let bg = if on { theme::BG_HOVER } else if hovered { theme::BG_HEADER } else { theme::BG_DEEP };
                p.rect_filled(rect, 7.0, bg);
                if on {
                    p.rect_stroke(rect, 7.0, 1.5, theme::ACCENT);
                }
                let max = Vec2::new(46.0, 34.0);
                let size = if ratio >= max.x / max.y { Vec2::new(max.x, max.x / ratio) } else { Vec2::new(max.y * ratio, max.y) };
                let shape = Rect::from_center_size(rect.center() - vec2(0.0, 9.0), size);
                p.rect_stroke(shape, 2.0, 1.5, if on { theme::ACCENT } else { theme::TEXT_DIM });
                p.text(rect.center_bottom() - vec2(0.0, 13.0), Align2::CENTER_CENTER, text, &fonts::semibold(12.0), if on { theme::TEXT } else { theme::TEXT_DIM });
            },
        )
        .size_full(),
    )
}
