//! Effects library: transitions, animations, titles, generators, effects.
//! Drag an item onto a clip (transitions: onto a cut), or double-click to
//! apply it to the selection. Transitions and animations preview themselves
//! when the mouse is over them.

use super::generators::Generator;
use super::Editor;
use egui::{Align2, CornerRadius, Pos2, Rect, Sense, Ui, Vec2};
use splice_core::{FxKind, LookKind, TransitionKind};
use splice_ui::{fonts, icons, theme};

pub use super::effects_apply::apply;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum AnimPreset {
    FadeIn,
    ZoomIn,
    PopIn,
    SlideInLeft,
    SlideInRight,
    RiseUp,
    SpinIn,
    BounceIn,
    FadeOut,
    ZoomOut,
    SlideOutLeft,
    SlideOutRight,
    DropOut,
    KenBurnsIn,
    KenBurnsOut,
}

impl AnimPreset {
    const ALL: [(AnimPreset, &'static str, &'static str); 15] = [
        (AnimPreset::FadeIn, "Fade In", "Smoothly from transparent"),
        (AnimPreset::ZoomIn, "Zoom In", "Grows in while fading in"),
        (AnimPreset::PopIn, "Pop In", "Grows from nothing and overshoots"),
        (AnimPreset::SlideInLeft, "Slide In from Left", "Enters from the left edge"),
        (AnimPreset::SlideInRight, "Slide In from Right", "Enters from the right edge"),
        (AnimPreset::RiseUp, "Rise Up", "Moves up into place and fades in"),
        (AnimPreset::SpinIn, "Spin In", "Turns and grows into place"),
        (AnimPreset::BounceIn, "Drop In", "Falls into place and bounces"),
        (AnimPreset::FadeOut, "Fade Out", "Smoothly to transparent"),
        (AnimPreset::ZoomOut, "Zoom Out", "Shrinks while fading out"),
        (AnimPreset::SlideOutLeft, "Slide Out to Left", "Leaves over the left edge"),
        (AnimPreset::SlideOutRight, "Slide Out to Right", "Leaves over the right edge"),
        (AnimPreset::DropOut, "Sink Out", "Moves down and fades out"),
        (AnimPreset::KenBurnsIn, "Slow Zoom In", "Zooms in gently over the whole clip"),
        (AnimPreset::KenBurnsOut, "Slow Zoom Out", "Zooms out gently over the whole clip"),
    ];

    pub fn name(self) -> &'static str {
        Self::ALL.iter().find(|a| a.0 == self).map(|a| a.1).unwrap_or("Animation")
    }
}

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    Transition(TransitionKind),
    Filter(LookKind),
    Video(FxKind),
    Animate(AnimPreset),
    /// Audio fade (in, out).
    AudioFade(bool, bool),
    Generate(Generator),
    PictureInPicture,
    FlipH,
    FlipV,
    HalfOpacity,
    RearSurround,
    LfeBoost,
    CenterDialog,
}

#[derive(Clone, Copy, Debug)]
pub struct DragEffect(pub Effect);

fn fx_groups() -> impl Iterator<Item = &'static (&'static str, &'static [FxKind])> {
    FxKind::GROUPS.iter().filter(|g| !g.0.is_empty())
}

/// Sidebar headings and the category index they start at.
pub(crate) fn headings() -> [(usize, &'static str); 4] {
    let t = TransitionKind::GROUPS.len();
    let f = t + LookKind::GROUPS.len();
    [(0, "TRANSITIONS"), (t, "FILTERS"), (f, "EFFECTS"), (f + fx_groups().count(), "TOOLBOX")]
}

/// Sidebar: transitions, filters, effects, then the toolbox.
pub(crate) fn categories() -> Vec<(&'static str, &'static str)> {
    let mut v: Vec<_> = TransitionKind::GROUPS.iter().map(|(g, _)| (icons::TRANSITION, *g)).collect();
    v.extend(LookKind::GROUPS.iter().map(|(g, _)| (icons::PALETTE, *g)));
    v.extend(fx_groups().map(|(g, _)| (icons::SPARKLES, *g)));
    v.extend([(icons::KEYFRAMES, "Animations"), (icons::WAVE, "Audio Fades"), (icons::TITLE, "Titles"), (icons::SPARKLES, "Generators"), (icons::WAND, "Video Effects"), (icons::SPEAKER, "Surround FX")]);
    v
}

/// Index of the library category called `name`.
pub fn category_index(name: &str) -> Option<usize> {
    categories().iter().position(|c| c.1 == name)
}

pub(crate) fn items(cat: usize) -> Vec<(Effect, &'static str, &'static str)> {
    use Effect::*;
    let groups = TransitionKind::GROUPS;
    if let Some((_, kinds)) = groups.get(cat) {
        return kinds.iter().map(|k| (Transition(*k), k.name(), k.description())).collect();
    }
    let cat = cat - groups.len();
    if let Some((_, looks)) = LookKind::GROUPS.get(cat) {
        return looks.iter().map(|l| (Filter(*l), l.name(), "Colour look, strength in the Inspector")).collect();
    }
    let cat = cat - LookKind::GROUPS.len();
    if let Some((_, kinds)) = fx_groups().nth(cat) {
        return kinds.iter().map(|k| (Video(*k), k.name(), k.description())).collect();
    }
    match cat - fx_groups().count() {
        0 => AnimPreset::ALL.iter().map(|(a, n, d)| (Animate(*a), *n, *d)).collect(),
        1 => vec![(AudioFade(true, true), "Fade In and Out", "Smooth fade at both ends (1 s)"), (AudioFade(true, false), "Fade In", "Smooth fade from silence"), (AudioFade(false, true), "Fade Out", "Smooth fade to silence")],
        2 => vec![(Generate(Generator::Title), "Title", "Centered title"), (Generate(Generator::LowerThird), "Lower Third", "Name bar with accent")],
        3 => vec![(Generate(Generator::SolidColor), "Solid Color", "Full-frame color"), (Generate(Generator::Bars), "SMPTE Color Bars", "Reference bars")],
        4 => vec![(PictureInPicture, "Picture in Picture", "Scale to 35 % top-right"), (FlipH, "Flip Horizontal", "Mirror the image"), (FlipV, "Flip Vertical", "Upside down"), (HalfOpacity, "Opacity 50 %", "Blend with layers below")],
        _ => vec![(RearSurround, "Pan to Rear Surround", "Move sound behind the listener"), (CenterDialog, "Center Dialog", "Lock to the center speaker"), (LfeBoost, "LFE Send +", "Feed the subwoofer")],
    }
}

pub fn show(e: &mut Editor, ui: &mut Ui) {
    // egui panels remember the size their content used: claim the whole panel.
    ui.expand_to_include_rect(ui.max_rect());
    let full = ui.max_rect();
    let header = Rect::from_min_size(full.min, Vec2::new(full.width(), 30.0));
    let p = ui.painter();
    p.rect_filled(header, CornerRadius::ZERO, theme::BG_HEADER);
    p.text(header.left_center() + Vec2::new(10.0, 0.0), Align2::LEFT_CENTER, format!("{}  Effects Library", icons::WAND), fonts::semibold(12.0), theme::TEXT);
    let body = Rect::from_min_max(Pos2::new(full.left(), header.bottom()), full.max);
    let side = Rect::from_min_size(body.min, Vec2::new(150.0, body.height()));
    ui.painter().rect_filled(side, CornerRadius::ZERO, theme::BG);
    let cats = categories();
    e.effects_category = e.effects_category.min(cats.len() - 1);
    ui.scope_builder(egui::UiBuilder::new().max_rect(side.shrink2(Vec2::new(6.0, 8.0))), |ui| {
        egui::ScrollArea::vertical().id_salt("fx-cats").auto_shrink(false).show(ui, |ui| {
            for (i, (icon, label)) in cats.iter().enumerate() {
                if let Some((_, h)) = headings().iter().find(|h| h.0 == i) {
                    if i > 0 {
                        ui.add_space(6.0);
                    }
                    ui.label(egui::RichText::new(*h).font(fonts::semibold(10.0)).color(theme::TEXT_FAINT));
                }
                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
                let active = e.effects_category == i;
                if active || resp.hovered() {
                    ui.painter().rect_filled(r, CornerRadius::same(3), if active { theme::BG_WIDGET } else { theme::BG_HOVER });
                }
                let c = if active { theme::TEXT } else { theme::TEXT_DIM };
                ui.painter().text(r.left_center() + Vec2::new(6.0, 0.0), Align2::LEFT_CENTER, *icon, fonts::regular(13.0), if active { theme::ACCENT } else { c });
                splice_ui::widgets::text_fit(ui.painter(), r.left_center() + Vec2::new(24.0, 0.0), Align2::LEFT_CENTER, *label, fonts::regular(11.5), c, r.width() - 28.0);
                if resp.clicked() {
                    e.effects_category = i;
                }
            }
        });
    });
    let list = Rect::from_min_max(Pos2::new(side.right() + 1.0, body.top()), body.max).shrink(8.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
        let cat = e.effects_category;
        let entries = items(cat);
        ui.label(egui::RichText::new(format!("{}  ·  {}", cats[cat].1, entries.len())).font(fonts::semibold(11.5)).color(theme::TEXT_DIM));
        ui.add_space(4.0);
        egui::ScrollArea::vertical().id_salt("fx-items").auto_shrink(false).show(ui, |ui| {
            for (fx, name, desc) in entries {
                item(e, ui, fx, name, desc, cats[cat].0);
            }
        });
    });
}

fn item(e: &mut Editor, ui: &mut Ui, fx: Effect, name: &str, desc: &str, icon: &str) {
    let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 40.0), Sense::click_and_drag());
    let p = ui.painter().clone();
    p.rect_filled(r, CornerRadius::same(4), if resp.hovered() { theme::BG_HOVER } else { theme::BG_HEADER });
    let thumb = Rect::from_min_size(r.min + Vec2::new(5.0, 5.0), Vec2::new(54.0, 30.0));
    let t = if resp.hovered() {
        ui.ctx().request_repaint();
        let s = ui.input(|i| i.time) as f32 % 1.6;
        (s / 1.2).min(1.0)
    } else {
        0.42
    };
    let hovered = resp.hovered();
    if !super::fx_preview::paint(e, ui.ctx(), &p, thumb, fx, hovered) && !super::effects_preview::paint(&p, thumb, fx, t) {
        p.rect_filled(thumb, CornerRadius::same(3), theme::BG_DEEP);
        p.text(thumb.center(), Align2::CENTER_CENTER, icon, fonts::regular(13.0), theme::ACCENT);
    }
    let tx = thumb.right() + 10.0;
    splice_ui::widgets::text_fit(&p, Pos2::new(tx, r.top() + 13.0), Align2::LEFT_CENTER, name, fonts::regular(12.0), theme::TEXT, r.right() - tx - 6.0);
    splice_ui::widgets::text_fit(&p, Pos2::new(tx, r.top() + 28.0), Align2::LEFT_CENTER, desc, fonts::regular(10.0), theme::TEXT_FAINT, r.right() - tx - 6.0);
    if resp.drag_started() {
        resp.dnd_set_drag_payload(DragEffect(fx));
    }
    if resp.dragged() {
        ui.ctx().set_cursor_icon(egui::CursorIcon::Grabbing);
    }
    if resp.double_clicked() {
        let sel = e.selection.clone();
        apply(e, fx, &sel, None);
    }
    let tip = if matches!(fx, Effect::Transition(_)) { "Drag onto the cut between two clips, or double-click to add it to the selected clip" } else { "Drag onto a clip, or double-click to apply to the selection" };
    resp.on_hover_text(tip);
}
