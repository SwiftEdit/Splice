//! Inspector: properties of the selected clip, or timeline settings
//! (GPUI version of `crate::editor::inspector`).

use super::animate::{self, Spec};
use super::{inspector_video, shared, surround_pad, EditorView};
use crate::editor::InspectorTab;
use crate::layouts::Target;
use gpui::{div, prelude::*, px, AnyElement, App, Context, Div, ElementId, Window};
use splice_core::{ChannelLayout, Clip, ClipAudio, ClipId, MediaId, Param, Timecode, TrackKind};
use splice_ui::gp::controls::combo;
use splice_ui::gp::widgets::{button, checkbox, label, label_fit, prop_row, section_header, selectable, tooltip, FontExt};
use splice_ui::gp::{fonts, theme};
use splice_ui::icons;
use std::rc::Rc;

/// Inspector body: widgets stacked with egui's 5 px item spacing.
#[derive(Default)]
pub struct Col(Vec<AnyElement>);

impl Col {
    /// Adds a widget (and the item spacing below it).
    pub fn add(&mut self, el: impl IntoElement) {
        self.0.push(div().flex_none().pb(px(5.0)).child(el).into_any_element());
    }

    /// egui `add_space`.
    pub fn space(&mut self, h: f32) {
        self.0.push(div().flex_none().h(px(h)).into_any_element());
    }

    fn scroll(self, id: &'static str) -> impl IntoElement {
        div().id(id).flex_1().min_h_0().overflow_y_scroll().child(div().flex().flex_col().w_full().children(self.0))
    }
}

/// Slider / drag value callback that runs `f(view, value)` and redraws.
pub fn on_value(cx: &Context<EditorView>, f: impl Fn(&mut EditorView, f64) + 'static) -> impl Fn(f64, &mut Window, &mut App) + 'static {
    let view = cx.entity();
    move |x, _, cx| {
        view.update(cx, |this, cx| {
            f(this, x);
            cx.notify();
        })
    }
}

/// Collapsible section; its open state lives on the `Editor`.
pub fn section(v: &mut EditorView, cx: &mut Context<EditorView>, col: &mut Col, title: &'static str, enabled: bool, body: impl FnOnce(&mut EditorView, &mut Context<EditorView>, &mut Col)) {
    let open = v.e.section_open(title);
    col.add(section_header(ElementId::Name(format!("insp-sec-{title}").into()), title, open, enabled).on_click(cx.listener(move |this, _, _, cx| {
        let open = this.e.section_open(title);
        this.e.set_section_open(title, !open);
        cx.notify();
    })));
    if open {
        col.space(4.0);
        body(v, cx, col);
        col.space(6.0);
    }
}

/// Small dim text, wrapped, indented like the prop rows.
pub fn hint(col: &mut Col, text: impl Into<gpui::SharedString>, size: f32) {
    col.add(div().pl(px(12.0)).font_id(&fonts::regular(size)).text_color(theme::TEXT_DIM).child(text.into()));
}

/// Panel header with title on the left and the subject on the right.
fn header(title: &str, subject: &str) -> Div {
    div()
        .h(px(30.0))
        .flex_none()
        .flex()
        .items_center()
        .gap(px(16.0))
        .px(px(10.0))
        .bg(theme::BG_HEADER)
        .child(label(format!("{}  {title}", icons::ADJUST), &fonts::semibold(12.0), theme::TEXT))
        .child(div().flex_1().min_w_0().flex().justify_end().child(label_fit(subject.to_string(), &fonts::regular(11.0), theme::TEXT_DIM)))
}

fn panel(title: &str, subject: &str) -> Div {
    div().size_full().flex().flex_col().child(header(title, subject))
}

fn note(text: &'static str) -> Div {
    div().flex().justify_center().child(label(text, &fonts::body(), theme::TEXT_FAINT))
}

/// Media page: file details of the clip shown in the viewer.
pub fn show_media(v: &mut EditorView, _window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let e = &v.e;
    let media = e.source.media.or_else(|| e.selection.first().and_then(|id| e.project.timeline.clip(*id)).map(|c| c.media));
    let name = media.and_then(|m| e.project.media(m)).map(|m| m.name.clone()).unwrap_or_default();
    let mut col = Col::default();
    match media {
        Some(m) => file_tab(v, cx, &mut col, m),
        None => {
            col.space(20.0);
            col.add(note("Select a clip in the media pool"));
        }
    }
    panel("File Info", &name).child(div().mt(px(1.0)).flex_1().min_h_0().flex().flex_col().child(col.scroll("insp-media-scroll")))
}

/// Inspector of the selected clip (Edit page).
pub fn show(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>) -> impl IntoElement {
    let clip = v.e.selection.first().and_then(|id| v.e.project.timeline.clip(*id)).cloned();
    let title = clip.as_ref().map(|c| c.name.clone()).unwrap_or_else(|| v.e.project.timeline.name.clone());
    let mut body = div().mt(px(1.0)).flex_1().min_h_0().flex().flex_col();
    let mut col = Col::default();
    match clip {
        None => timeline_settings(v, cx, &mut col),
        Some(clip) => {
            let is_audio = v.e.project.timeline.track(clip.track).is_some_and(|t| t.kind == TrackKind::Audio);
            body = body.child(tabs(v, cx, is_audio));
            match v.e.inspector_tab {
                InspectorTab::Video if !is_audio => inspector_video::video_tab(v, window, cx, &mut col, &clip),
                InspectorTab::File => file_tab(v, cx, &mut col, clip.media),
                _ => audio_tab(v, window, cx, &mut col, &clip),
            }
        }
    }
    panel("Inspector", &title).child(body.child(col.scroll("insp-scroll")))
}

fn tabs(v: &mut EditorView, cx: &mut Context<EditorView>, is_audio: bool) -> Div {
    if is_audio && v.e.inspector_tab == InspectorTab::Video {
        v.e.inspector_tab = InspectorTab::Audio;
    }
    let list: &[(InspectorTab, &str)] =
        if is_audio { &[(InspectorTab::Audio, "Audio"), (InspectorTab::File, "File")] } else { &[(InspectorTab::Video, "Video"), (InspectorTab::Audio, "Audio"), (InspectorTab::File, "File")] };
    let mut row = div().flex_none().flex().items_center().gap(px(6.0)).pl(px(8.0)).mb(px(7.0));
    for (i, (tab, text)) in list.iter().enumerate() {
        let tab = *tab;
        row = row.child(selectable(("insp-tab", i), *text, v.e.inspector_tab == tab).on_click(cx.listener(move |this, _, _, cx| {
            this.e.inspector_tab = tab;
            cx.notify();
        })));
    }
    row
}

/// Sets the audio settings of all `ids` (a clip and its linked audio) to
/// the first one's settings changed by `f`.
fn edit_audio(v: &mut EditorView, ids: &[ClipId], f: impl FnOnce(&mut ClipAudio)) {
    let Some(mut a) = ids.first().and_then(|id| v.e.project.timeline.clip(*id)).map(|c| c.audio) else { return };
    f(&mut a);
    v.e.edit_live("Audio", |tl| {
        for c in tl.clips_mut(ids) {
            c.audio = a;
        }
    });
}

fn pan_slider(cx: &Context<EditorView>, ids: &Rc<Vec<ClipId>>, id: &'static str, value: f32, lo: f64, hi: f64, set: fn(&mut ClipAudio, f32)) -> AnyElement {
    let ids = ids.clone();
    Spec::new(lo, hi, 2, "").slider(cx, id, value as f64, move |this, x| edit_audio(this, &ids, |a| set(a, x as f32)))
}

fn audio_tab(v: &mut EditorView, window: &mut Window, cx: &mut Context<EditorView>, col: &mut Col, clip: &Clip) {
    let tl = &v.e.project.timeline;
    let ids: Vec<ClipId> = tl.with_links(&[clip.id]).into_iter().filter(|id| tl.clip(*id).and_then(|c| tl.track(c.track)).is_some_and(|t| t.kind == TrackKind::Audio)).collect();
    let Some(audio_clip) = ids.first().and_then(|id| tl.clip(*id)).cloned() else {
        col.space(20.0);
        col.add(note("This clip has no audio"));
        return;
    };
    let track_layout = tl.track(audio_clip.track).map(|t| t.layout).unwrap_or(ChannelLayout::Stereo);
    let routed = tl.track(audio_clip.track).and_then(|t| t.routed(tl.master_layout));
    let src_layout = v.e.project.media(audio_clip.media).map(|m| m.audio_layout()).unwrap_or(ChannelLayout::Stereo);
    let master = tl.master_layout;
    let a = audio_clip.audio;
    let ids = Rc::new(ids);
    let ids2 = ids.clone();
    section(v, cx, col, "Volume", a.gain_db != 0.0 || a.muted, |v, cx, col| {
        animate::row(v, cx, col, &audio_clip, Param::Volume, "Gain", Spec::new(-60.0, 12.0, 1, " dB"));
        let mute = checkbox("insp-mute", a.muted, "").on_click(cx.listener(move |this, _, _, cx| {
            edit_audio(this, &ids2, |a| a.muted = !a.muted);
            cx.notify();
        }));
        col.add(prop_row("Mute", mute));
    });
    let pan_target = if track_layout.is_surround() { track_layout } else { master };
    if let Some(sp) = routed {
        section(v, cx, col, "Output", true, |_, _, col| {
            hint(col, format!("This track plays only on {} ({}). Change the speaker in the track header.", sp.name, sp.label), 11.0);
        });
    } else {
        section(v, cx, col, "Surround Panner", !a.pan.is_default(), |_, cx, col| {
            let text = format!("{} source  →  {} bus ({})", src_layout.badge(), crate::layouts::display_name(pan_target), pan_target.badge());
            col.add(label(text, &fonts::regular(10.5), theme::TEXT_DIM).pl(px(12.0)));
            col.space(4.0);
            col.add(div().px(px(12.0)).child(surround_pad::show(window, cx, ids.clone(), src_layout, pan_target)));
            col.space(4.0);
            col.add(prop_row("Left / Right", pan_slider(cx, &ids, "insp-pan-x", a.pan.x, -1.0, 1.0, |a, x| a.pan.x = x)));
            col.add(prop_row("Back / Front", pan_slider(cx, &ids, "insp-pan-y", a.pan.y, -1.0, 1.0, |a, x| a.pan.y = x)));
            if pan_target.has_height() {
                col.add(prop_row("Height (top)", pan_slider(cx, &ids, "insp-pan-z", a.pan.z, 0.0, 1.0, |a, x| a.pan.z = x)));
            }
            if src_layout == ChannelLayout::Stereo {
                col.add(prop_row("Width", pan_slider(cx, &ids, "insp-pan-width", a.pan.width, 0.0, 1.0, |a, x| a.pan.width = x)));
            }
            let lfe_label = if pan_target.lfe_indices().len() > 1 { "Sub / LFE (×2)" } else { "Sub / LFE Send" };
            let ids = ids.clone();
            let lfe = Spec::new(0.0, 100.0, 0, " %").slider(cx, "insp-pan-lfe", (a.pan.lfe * 100.0) as f64, move |this, x| edit_audio(this, &ids, |a| a.pan.lfe = x as f32 / 100.0));
            col.add(prop_row(lfe_label, lfe));
        });
    }
    if audio_clip.anim.is_animated(Param::Volume) {
        section(v, cx, col, "Volume Animation", true, |v, cx, col| animate::motion_section(v, window, cx, col, &audio_clip, &[Param::Volume]));
    }
    inspector_video::fade_section(v, cx, col, &audio_clip);
    inspector_video::transition_section(v, window, cx, col, &audio_clip);
}

fn file_tab(v: &mut EditorView, cx: &mut Context<EditorView>, col: &mut Col, media: MediaId) {
    let Some(m) = v.e.project.media(media).cloned() else { return };
    section(v, cx, col, "File", true, |_, _, col| {
        let mut i = 0usize;
        let mut row = |col: &mut Col, k: &str, val: String| {
            i += 1;
            let value = div().id(("insp-file", i)).flex_1().min_w_0().flex().child(label_fit(val.clone(), &fonts::body(), theme::TEXT)).tooltip(tooltip(val));
            col.add(prop_row(k, value));
        };
        row(col, "Name", m.name.clone());
        row(col, "Location", m.path.parent().map(|p| p.display().to_string()).unwrap_or_default());
        row(col, "Duration", Timecode::duration(m.duration));
        row(col, "Size", format!("{:.1} MB", m.file_size as f64 / 1_048_576.0));
        if m.has_video() {
            row(col, "Resolution", m.resolution_label());
            row(col, "Frame rate", m.fps.map(|f| format!("{} fps", f.label())).unwrap_or("unknown".into()));
            row(col, "Video codec", m.video_codec.clone());
        }
        if m.has_audio() {
            row(col, "Audio", format!("{} ({} ch)", m.audio_layout().name(), m.audio_channels));
            row(col, "Audio codec", m.audio_codec.clone());
        }
    });
}

fn timeline_settings(v: &mut EditorView, cx: &mut Context<EditorView>, col: &mut Col) {
    let tl = v.e.project.timeline.clone();
    let text = |s: String| label(s, &fonts::body(), theme::TEXT);
    section(v, cx, col, "Timeline", true, |_, _, col| {
        col.add(prop_row("Resolution", text(format!("{} × {}", tl.width, tl.height))));
        col.add(prop_row("Frame rate", text(format!("{} fps", tl.rate.label()))));
        col.add(prop_row("Duration", text(Timecode::format(tl.duration(), tl.rate, 0))));
        col.add(prop_row("Tracks", text(format!("{} video · {} audio", tl.tracks_of(TrackKind::Video).count(), tl.tracks_of(TrackKind::Audio).count()))));
    });
    section(v, cx, col, "Master Bus", true, |_, cx, col| {
        let layout = tl.master_layout;
        let view = cx.entity();
        let format = combo("master-layout", format!("{}  ·  {}", crate::layouts::display_name(layout), layout.badge()), move || shared::layout_menu(&view, Target::Master, Some(layout)));
        col.add(prop_row("Format", div().min_w(px(100.0)).child(format)));
        let design = button("insp-design", format!("{}  Design layout…", icons::SPEAKERPHONE)).on_click(cx.listener(move |this, _, _, cx| {
            this.e.designer.open(Target::Master, layout);
            cx.notify();
        }));
        col.add(prop_row("Speakers", design));
        let gain = Spec::new(-60.0, 12.0, 1, " dB").slider(cx, "insp-master-gain", tl.master_gain_db as f64, |this, g| this.e.edit_live("Master Gain", |tl| tl.master_gain_db = g as f32));
        col.add(prop_row("Gain", gain));
    });
}
