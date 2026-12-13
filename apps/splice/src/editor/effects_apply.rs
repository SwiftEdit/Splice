//! What the effects library items do when dropped on a clip.

use super::effects::{AnimPreset, Effect};
use super::generators::Generator;
use super::Editor;
use splice_core::{ClipId, Ease, Param, Transition, TrackId, TrackKind};

/// Applies an effect to clips. `place` is the drop position (track, frame).
pub fn apply(e: &mut Editor, fx: Effect, clips: &[ClipId], place: Option<(Option<TrackId>, i64)>) {
    let sec = e.project.timeline.rate.nominal();
    match fx {
        Effect::Transition(kind) => {
            for id in transition_targets(e, clips, place.map(|p| p.1)) {
                let tl = &e.project.timeline;
                let Some(b) = tl.clip(id) else { continue };
                let room = tl.clip_before(b).map(|a| a.duration).unwrap_or(i64::MAX).min(b.duration);
                super::inspector_video::set_transition(e, id, Some(Transition::new(kind, sec.min(room).max(2))));
            }
            e.toast(format!("{} added", kind.name()));
        }
        Effect::Filter(kind) => {
            let ids = video_clips(e, clips);
            e.edit("Filter", |tl| {
                for c in tl.clips_mut(&ids) {
                    c.look = Some(splice_core::Look { kind, amount: 1.0 });
                }
            });
            e.toast(format!("Filter {}: strength in the Inspector", kind.name()));
        }
        Effect::Video(kind) => {
            let ids = video_clips(e, clips);
            e.edit("Add Effect", |tl| {
                for c in tl.clips_mut(&ids) {
                    c.fx.push(splice_core::Fx::new(kind));
                }
            });
            e.toast(format!("{} added: adjust it in the Inspector", kind.name()));
        }
        Effect::AudioFade(fade_in, fade_out) => {
            let ids: Vec<ClipId> = e.project.timeline.with_links(clips).into_iter().filter(|id| is_audio(e, *id)).collect();
            e.edit("Audio Fade", |tl| {
                for c in tl.clips_mut(&ids) {
                    if fade_in {
                        (c.fade_in, c.fade_in_ease) = (sec.min(c.duration), Ease::InOut);
                    }
                    if fade_out {
                        (c.fade_out, c.fade_out_ease) = (sec.min(c.duration), Ease::InOut);
                    }
                }
            });
        }
        Effect::Animate(preset) => {
            let (w, h) = (e.project.timeline.width as f32, e.project.timeline.height as f32);
            let ids = clips.to_vec();
            e.edit(preset.name(), |tl| {
                for c in tl.clips_mut(&ids) {
                    preset.apply(c, sec, w, h);
                }
            });
            e.toast(format!("{}: edit the keyframes in the inspector", preset.name()));
        }
        Effect::Generate(kind) => {
            let (w, h) = (e.project.timeline.width, e.project.timeline.height);
            let text = if kind == Generator::Title { "Your Title" } else { "Name  ·  Role" };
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

fn is_audio(e: &Editor, id: ClipId) -> bool {
    let tl = &e.project.timeline;
    tl.clip(id).and_then(|c| tl.track(c.track)).is_some_and(|t| t.kind == TrackKind::Audio)
}

/// A transition dropped on the second half of a clip goes to the cut after it.
fn transition_targets(e: &Editor, clips: &[ClipId], frame: Option<i64>) -> Vec<ClipId> {
    let tl = &e.project.timeline;
    clips
        .iter()
        .filter_map(|id| {
            let c = tl.clip(*id)?;
            let late = frame.is_some_and(|f| f > c.start + c.duration / 2);
            let next = tl.clips_on(c.track).find(|n| n.start == c.end() && n.id != c.id);
            Some(match (late, next) {
                (true, Some(n)) => n.id,
                _ => c.id,
            })
        })
        .collect()
}

impl AnimPreset {
    /// Writes the preset's keyframes into a clip (relative to its values).
    pub fn apply(self, c: &mut splice_core::Clip, sec: i64, w: f32, h: f32) {
        use AnimPreset::*;
        let d = (sec * 2 / 3).clamp(2, c.duration.max(2) - 1);
        let end = c.duration - 1;
        let t = c.transform;
        let mut key = |p: Param, f: i64, v: f32, ease: Ease| {
            c.anim.set_key(p, f, v);
            c.anim.set_ease(p, f, ease);
        };
        match self {
            FadeIn => {
                key(Param::Opacity, 0, 0.0, Ease::InOut);
                key(Param::Opacity, d, t.opacity, Ease::InOut);
            }
            FadeOut => {
                key(Param::Opacity, end - d, t.opacity, Ease::InOut);
                key(Param::Opacity, end, 0.0, Ease::InOut);
            }
            ZoomIn => {
                key(Param::Zoom, 0, t.zoom * 0.6, Ease::Out);
                key(Param::Zoom, d, t.zoom, Ease::Out);
                key(Param::Opacity, 0, 0.0, Ease::Out);
                key(Param::Opacity, d, t.opacity, Ease::Out);
            }
            PopIn => {
                key(Param::Zoom, 0, 0.0, Ease::Back);
                key(Param::Zoom, d, t.zoom, Ease::Back);
            }
            SlideInLeft | SlideInRight => {
                let from = if self == SlideInLeft { -w } else { w };
                key(Param::X, 0, t.x + from, Ease::Out);
                key(Param::X, d, t.x, Ease::Out);
            }
            RiseUp => {
                key(Param::Y, 0, t.y - h * 0.25, Ease::Out);
                key(Param::Y, d, t.y, Ease::Out);
                key(Param::Opacity, 0, 0.0, Ease::Out);
                key(Param::Opacity, d, t.opacity, Ease::Out);
            }
            SpinIn => {
                key(Param::Rotation, 0, t.rotation - 180.0, Ease::Out);
                key(Param::Rotation, d, t.rotation, Ease::Out);
                key(Param::Zoom, 0, 0.0, Ease::Out);
                key(Param::Zoom, d, t.zoom, Ease::Out);
            }
            BounceIn => {
                key(Param::Y, 0, t.y + h, Ease::Bounce);
                key(Param::Y, d * 2, t.y, Ease::Bounce);
            }
            ZoomOut => {
                key(Param::Zoom, end - d, t.zoom, Ease::In);
                key(Param::Zoom, end, t.zoom * 0.6, Ease::In);
                key(Param::Opacity, end - d, t.opacity, Ease::In);
                key(Param::Opacity, end, 0.0, Ease::In);
            }
            SlideOutLeft | SlideOutRight => {
                let to = if self == SlideOutLeft { -w } else { w };
                key(Param::X, end - d, t.x, Ease::In);
                key(Param::X, end, t.x + to, Ease::In);
            }
            DropOut => {
                key(Param::Y, end - d, t.y, Ease::In);
                key(Param::Y, end, t.y - h * 0.25, Ease::In);
                key(Param::Opacity, end - d, t.opacity, Ease::In);
                key(Param::Opacity, end, 0.0, Ease::In);
            }
            KenBurnsIn | KenBurnsOut => {
                let (a, b) = if self == KenBurnsIn { (t.zoom, t.zoom * 1.15) } else { (t.zoom * 1.15, t.zoom) };
                key(Param::Zoom, 0, a, Ease::InOut);
                key(Param::Zoom, end, b, Ease::InOut);
            }
        }
    }
}

/// The video clips among `clips` (and their linked clips).
fn video_clips(e: &Editor, clips: &[ClipId]) -> Vec<ClipId> {
    e.project.timeline.with_links(clips).into_iter().filter(|id| !is_audio(e, *id)).collect()
}
