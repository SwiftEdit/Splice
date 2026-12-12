//! Effects library: transitions, titles, generators and presets.
//! Drag an item onto a clip (or an empty spot for titles/generators).

use super::generators::Generator;
use super::Editor;
use egui::{Align2, CornerRadius, Pos2, Rect, Sense, Ui, Vec2};
use splice_core::ClipId;
use splice_ui::{fonts, icons, theme};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Effect {
    FadeInOut,
    FadeIn,
    FadeOut,
    AudioFadeInOut,
    AudioFadeIn,
    AudioFadeOut,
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

const CATEGORIES: [(&str, &str); 6] = [
    (icons::TRANSITION, "Video Transitions"),
    (icons::WAVE, "Audio Transitions"),
    (icons::TITLE, "Titles"),
    (icons::SPARKLES, "Generators"),
    (icons::WAND, "Video Effects"),
    (icons::SPEAKER, "Surround FX"),
];

fn items(cat: usize) -> Vec<(Effect, &'static str, &'static str)> {
    use Effect::*;
    match cat {
        0 => vec![(FadeInOut, "Cross Dissolve", "Fade the clip in and out (1 s)"), (FadeIn, "Fade In", "Fade from black"), (FadeOut, "Fade Out", "Fade to black"), (FadeInOut, "Dip to Black", "Dip in and out")],
        1 => vec![(AudioFadeInOut, "Cross Fade +3 dB", "Audio fade in and out"), (AudioFadeIn, "Audio Fade In", "Ramp up from silence"), (AudioFadeOut, "Audio Fade Out", "Ramp down to silence")],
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
    ui.scope_builder(egui::UiBuilder::new().max_rect(side.shrink2(Vec2::new(6.0, 8.0))), |ui| {
        ui.label(egui::RichText::new("TOOLBOX").font(fonts::semibold(10.0)).color(theme::TEXT_FAINT));
        for (i, (icon, label)) in CATEGORIES.iter().enumerate() {
            let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 22.0), Sense::click());
            let active = e.effects_category == i;
            if active || resp.hovered() {
                ui.painter().rect_filled(r, CornerRadius::same(3), if active { theme::BG_WIDGET } else { theme::BG_HOVER });
            }
            let c = if active { theme::TEXT } else { theme::TEXT_DIM };
            ui.painter().text(r.left_center() + Vec2::new(6.0, 0.0), Align2::LEFT_CENTER, *icon, fonts::regular(13.0), if active { theme::ACCENT } else { c });
            ui.painter().text(r.left_center() + Vec2::new(24.0, 0.0), Align2::LEFT_CENTER, *label, fonts::regular(11.5), c);
            if resp.clicked() {
                e.effects_category = i;
            }
        }
    });
    let list = Rect::from_min_max(Pos2::new(side.right() + 1.0, body.top()), body.max).shrink(8.0);
    ui.scope_builder(egui::UiBuilder::new().max_rect(list), |ui| {
        ui.label(egui::RichText::new(CATEGORIES[e.effects_category].1).font(fonts::semibold(11.5)).color(theme::TEXT_DIM));
        ui.add_space(4.0);
        egui::ScrollArea::vertical().auto_shrink(false).show(ui, |ui| {
            for (fx, name, desc) in items(e.effects_category) {
                let (r, resp) = ui.allocate_exact_size(Vec2::new(ui.available_width(), 34.0), Sense::click_and_drag());
                let p = ui.painter();
                p.rect_filled(r, CornerRadius::same(4), if resp.hovered() { theme::BG_HOVER } else { theme::BG_HEADER });
                let icon_r = Rect::from_min_size(r.min + Vec2::new(6.0, 6.0), Vec2::new(36.0, 22.0));
                p.rect_filled(icon_r, CornerRadius::same(3), theme::BG_DEEP);
                p.text(icon_r.center(), Align2::CENTER_CENTER, CATEGORIES[e.effects_category].0, fonts::regular(13.0), theme::ACCENT);
                p.text(Pos2::new(icon_r.right() + 10.0, r.top() + 11.0), Align2::LEFT_CENTER, name, fonts::regular(12.0), theme::TEXT);
                p.text(Pos2::new(icon_r.right() + 10.0, r.top() + 24.0), Align2::LEFT_CENTER, desc, fonts::regular(10.0), theme::TEXT_FAINT);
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
                resp.on_hover_text("Drag onto a clip, or double-click to apply to the selection");
            }
        });
    });
}

/// Applies an effect to clips. Generators are placed at `place` (track, frame).
pub fn apply(e: &mut Editor, fx: Effect, clips: &[ClipId], place: Option<(Option<splice_core::TrackId>, i64)>) {
    let sec = e.project.timeline.rate.nominal();
    let audio_only = |e: &Editor, ids: &[ClipId]| -> Vec<ClipId> {
        ids.iter()
            .copied()
            .filter(|id| {
                let tl = &e.project.timeline;
                tl.clip(*id).and_then(|c| tl.track(c.track)).is_some_and(|t| t.kind == splice_core::TrackKind::Audio)
            })
            .collect()
    };
    match fx {
        Effect::FadeInOut => e.set_fades(clips, Some(sec), Some(sec)),
        Effect::FadeIn => e.set_fades(clips, Some(sec), None),
        Effect::FadeOut => e.set_fades(clips, None, Some(sec)),
        Effect::AudioFadeInOut | Effect::AudioFadeIn | Effect::AudioFadeOut => {
            let ids = audio_only(e, &e.project.timeline.with_links(clips));
            let (fi, fo) = match fx {
                Effect::AudioFadeIn => (Some(sec), None),
                Effect::AudioFadeOut => (None, Some(sec)),
                _ => (Some(sec), Some(sec)),
            };
            e.edit("Audio Fade", |tl| {
                for c in tl.clips_mut(&ids) {
                    c.fade_in = fi.unwrap_or(c.fade_in).min(c.duration);
                    c.fade_out = fo.unwrap_or(c.fade_out).min(c.duration);
                }
            });
        }
        Effect::Generate(kind) => {
            let (w, h) = (e.project.timeline.width, e.project.timeline.height);
            let text = match kind {
                Generator::Title => "Your Title",
                _ => "Name  ·  Role",
            };
            match super::generators::render(kind, text, w, h) {
                Some(path) => {
                    let (track, frame) = place.unwrap_or((None, e.playhead()));
                    e.pending_place.push((path.clone(), track, frame));
                    e.assets.import_file(path, "Graphics");
                    e.toast(format!("{} added", kind.name()));
                }
                None => e.toast("Generator needs FFmpeg"),
            }
        }
        _ => {
            let ids = clips.to_vec();
            let (w, h) = (e.project.timeline.width as f32, e.project.timeline.height as f32);
            e.edit("Apply Effect", |tl| {
                for c in tl.clips_mut(&ids) {
                    match fx {
                        Effect::PictureInPicture => {
                            c.transform.zoom = 0.35;
                            c.transform.x = w * 0.3;
                            c.transform.y = h * 0.28;
                        }
                        Effect::FlipH => c.transform.flip_h = !c.transform.flip_h,
                        Effect::FlipV => c.transform.flip_v = !c.transform.flip_v,
                        Effect::HalfOpacity => c.transform.opacity = 0.5,
                        Effect::RearSurround => {
                            c.audio.pan.x = 0.0;
                            c.audio.pan.y = -0.9;
                        }
                        Effect::CenterDialog => c.audio.pan = Default::default(),
                        Effect::LfeBoost => c.audio.pan.lfe = 0.7,
                        _ => {}
                    }
                }
            });
        }
    }
}
