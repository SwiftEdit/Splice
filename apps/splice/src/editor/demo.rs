//! Builds the demo project from the bundled sample media.

use super::effects::{AnimPreset, Effect};
use splice_core::{Transition, TransitionKind};
use super::generators::{self, Generator};
use super::{Editor, InspectorTab};
use splice_core::{ChannelLayout, MediaId, TrackKind};
use std::path::PathBuf;

pub struct DemoBuilder {
    expected: usize,
    pub assembled: bool,
}

const ORDER: [&str; 5] = ["Coast_Aerial_01", "Sunset_Drive_02", "Fractal_Dive_03", "Forest_Walk_05", "City_Lights_04"];

impl DemoBuilder {
    pub fn start(editor: &mut Editor, dir: PathBuf) -> Self {
        let mut files: Vec<PathBuf> = std::fs::read_dir(&dir)
            .map(|rd| rd.filter_map(|e| e.ok().map(|e| e.path())).filter(|p| p.is_file()).collect())
            .unwrap_or_default();
        files.sort();
        let mut expected = 0;
        for f in files {
            let bin = if f.extension().is_some_and(|e| e == "wav") { "Audio" } else { "Footage" };
            editor.assets.import_file(f, bin);
            expected += 1;
        }
        let (w, h) = (editor.project.timeline.width, editor.project.timeline.height);
        for (kind, text) in [(Generator::LowerThird, "Amalfi Coast  ·  Day One"), (Generator::Title, "SUMMER COAST")] {
            if let Some(p) = generators::render(kind, text, w, h) {
                editor.assets.import_file(p, "Graphics");
                expected += 1;
            }
        }
        Self { expected, assembled: false }
    }

    pub fn tick(&mut self, e: &mut Editor) {
        if self.assembled {
            return;
        }
        let all_ready = e.project.media.len() >= self.expected
            && e.project.media.iter().all(|m| {
                let a = e.assets.get(m.id);
                a.is_some_and(|a| (!m.has_audio() || a.audio_ready) && (!m.has_video() || a.video_ready))
            });
        if all_ready || (e.project.media.len() >= self.expected && !e.assets.busy()) {
            assemble(e);
            self.assembled = true;
        }
    }
}

fn find(e: &Editor, stem: &str) -> Option<MediaId> {
    e.project.media.iter().find(|m| m.path.file_stem().is_some_and(|s| s.to_string_lossy().starts_with(stem))).map(|m| m.id)
}

fn assemble(e: &mut Editor) {
    let rate = e.project.timeline.rate;
    let s = |secs: f64| rate.secs_to_frame(secs);
    // Main story on V1 with linked camera audio on A1.
    let mut at = 0;
    for (i, stem) in ORDER.iter().take(4).enumerate() {
        if let Some(id) = find(e, stem) {
            let len = [s(7.0), s(6.0), s(5.5), s(8.0)][i];
            e.insert_media(id, None, at, Some((s(1.0), len)));
            at += len;
        }
    }
    let v_tracks: Vec<_> = e.project.timeline.tracks_of(TrackKind::Video).map(|t| t.id).collect();
    let (v1, v2) = (v_tracks[0], v_tracks[1]);
    // Picture-in-picture on V2.
    if let Some(id) = find(e, "City_Lights_04") {
        e.insert_media(id, Some(v2), s(13.5), Some((0, s(5.0))));
        let pip = e.selection.clone();
        // The PIP shot plays silently: drop its camera audio.
        let tl = &e.project.timeline;
        let pip_audio: Vec<_> = pip.iter().copied().filter(|id| tl.clip(*id).and_then(|c| tl.track(c.track)).is_some_and(|t| t.kind == TrackKind::Audio)).collect();
        e.edit("Delete", |tl| tl.delete_clips(&pip_audio, false));
        e.edit("Transform", |tl| {
            for c in tl.clips_mut(&pip) {
                c.transform.zoom = 0.36;
                c.transform.x = 560.0;
                c.transform.y = 250.0;
                c.fade_in = s(0.5);
                c.fade_out = s(0.5);
            }
        });
    }
    // Graphics on a new V3.
    let v3 = e.add_track(TrackKind::Video, ChannelLayout::Stereo);
    if let Some(id) = find(e, "Splice_Lower_Third") {
        e.insert_media(id, Some(v2), s(1.5), Some((0, s(4.5))));
        let sel = e.selection.clone();
        super::effects::apply(e, Effect::Animate(AnimPreset::SlideInLeft), &sel, None);
        super::effects::apply(e, Effect::Animate(AnimPreset::FadeOut), &sel, None);
    }
    if let Some(id) = find(e, "Splice_Title") {
        e.insert_media(id, Some(v3), s(21.0), Some((0, s(4.0))));
        let sel = e.selection.clone();
        super::effects::apply(e, Effect::Animate(AnimPreset::PopIn), &sel, None);
    }
    // Voice over (mono), music (stereo) and a 5.1 ambience bed. The 5.1 file
    // automatically gets its own 5.1 track.
    if let Some(id) = find(e, "Voice_Over") {
        e.insert_media(id, None, s(2.0), Some((0, s(12.0))));
    }
    if let Some(id) = find(e, "Music_Score") {
        e.insert_media(id, None, 0, Some((0, at)));
    }
    if let Some(id) = find(e, "Ambience_5.1") {
        e.insert_media(id, None, s(6.0), Some((s(2.0), s(18.0))));
    }
    // Immersive 7.1.4 rain bed (height speakers) gets its own 7.1.4 track.
    if let Some(id) = find(e, "Rain_Atmos_7.1.4") {
        e.insert_media(id, None, s(12.0), Some((0, s(14.0))));
    }
    // Transitions between the V1 shots (their camera audio crossfades).
    let mut shots: Vec<_> = e.project.timeline.clips_on(v1).map(|c| (c.start, c.id)).collect();
    shots.sort();
    if let (Some(first), Some(last)) = (shots.first(), shots.last()) {
        e.set_fades(&[first.1], Some(s(0.8)), None);
        e.set_fades(&[last.1], None, Some(s(1.0)));
    }
    let kinds = [TransitionKind::BlurDissolve, TransitionKind::CubeLeft, TransitionKind::IrisRound];
    for (i, (_, id)) in shots.iter().skip(1).enumerate() {
        super::inspector_video::set_transition(e, *id, Some(Transition::new(kinds[i % kinds.len()], s(1.0))));
    }
    // A filter and a few effects on the shots.
    let ids: Vec<_> = shots.iter().map(|s| s.1).collect();
    e.edit("Effects", |tl| {
        use splice_core::{Fx, FxKind, Look, LookKind};
        for (i, c) in tl.clips_mut(&ids).enumerate() {
            match i {
                0 => c.look = Some(Look { kind: LookKind::GoldenHour, amount: 0.8 }),
                1 => {
                    c.look = Some(Look { kind: LookKind::TealOrange, amount: 0.9 });
                    c.fx = vec![Fx::with(FxKind::Vignette, &[0.55, 0.45]), Fx::with(FxKind::LightLeak, &[0.45, 0.3])];
                }
                3 => c.fx = vec![Fx::with(FxKind::FilmGrain, &[0.25, 1.5])],
                _ => {}
            }
        }
    });
    e.edit("Mix", |tl| {
        for t in tl.tracks.iter_mut().filter(|t| t.kind == TrackKind::Audio) {
            t.gain_db = match t.layout {
                ChannelLayout::Mono => -2.0,
                ChannelLayout::Surround51 => -4.0,
                _ => -6.0,
            };
        }
    });
    e.history = Default::default();
    e.selection.clear();
    e.engine.seek(s(3.0));
    e.toast("Demo project ready. Press Space to play.");
}

pub fn prepare_screenshot(e: &mut Editor) {
    let rate = e.project.timeline.rate;
    let frame = rate.secs_to_frame(15.2);
    e.engine.seek(frame);
    let v2 = e.project.timeline.tracks_of(TrackKind::Video).nth(1).map(|t| t.id);
    if let Some(c) = v2.and_then(|t| e.project.timeline.clip_at(t, frame)) {
        e.selection = vec![c.id];
        e.load_source(c.media);
        e.source.frame = rate.secs_to_frame(2.0);
    }
    e.inspector_tab = InspectorTab::Video;
    e.engine.play();
}

pub fn select_surround(e: &mut Editor) {
    e.engine.pause();
    let clip = e
        .project
        .timeline
        .clips
        .iter()
        .find(|c| e.project.timeline.track(c.track).is_some_and(|t| t.layout == ChannelLayout::Mono && t.kind == TrackKind::Audio))
        .cloned();
    if let Some(c) = clip {
        e.selection = vec![c.id];
        e.edit("Pan", |tl| {
            if let Some(c) = tl.clip_mut(c.id) {
                c.audio.pan.x = -0.55;
                c.audio.pan.y = -0.35;
                c.audio.pan.z = 0.7;
                c.audio.pan.lfe = 0.2;
            }
        });
    }
    e.inspector_tab = InspectorTab::Audio;
    e.engine.seek(e.project.timeline.rate.secs_to_frame(14.8));
    e.engine.play();
}


/// Screenshot: a transition selected, the Wipes in the library.
pub fn show_transition(e: &mut Editor, ctx: &egui::Context) {
    e.engine.pause();
    let tl = &e.project.timeline;
    let clip = tl.clips.iter().find(|c| c.transition.is_some_and(|t| t.kind == TransitionKind::IrisRound)).cloned();
    if let Some(c) = clip {
        e.selection = vec![c.id];
        e.engine.seek(c.start + 3);
    }
    e.effects_category = 1;
    e.inspector_tab = InspectorTab::Video;
    for (s, open) in [("Transform", false), ("Composite", false), ("Color", false), ("Effects", false), ("Animation", false), ("Fades", false), ("Transition In", true)] {
        super::inspector::set_section_open(ctx, s, open);
    }
}

/// Screenshot: the title's keyframes and their curve, the animations list.
pub fn show_keyframes(e: &mut Editor, ctx: &egui::Context) {
    let tl = &e.project.timeline;
    let clip = tl.clips.iter().find(|c| c.name.starts_with("Splice_Title")).cloned();
    if let Some(c) = clip {
        e.selection = vec![c.id];
        e.engine.seek(c.start + 6);
    }
    e.effects_category = library_index("Animations");
    for (s, open) in [("Transform", true), ("Composite", false), ("Color", false), ("Effects", false), ("Animation", true), ("Fades", false), ("Transition In", false)] {
        super::inspector::set_section_open(ctx, s, open);
    }
}

fn library_index(name: &str) -> usize {
    super::effects::category_index(name).unwrap_or(0)
}

/// Screenshot: a clip with a filter and effects, the filters list.
pub fn show_effects(e: &mut Editor, ctx: &egui::Context, category: &str) {
    let tl = &e.project.timeline;
    let clip = tl.clips.iter().find(|c| c.fx.len() >= 2).cloned();
    if let Some(c) = clip {
        e.selection = vec![c.id];
        e.engine.seek(c.start + c.duration / 2);
    }
    e.effects_category = library_index(category);
    e.inspector_tab = InspectorTab::Video;
    let color = category != "Retro & Glitch";
    for (s, open) in [("Transform", false), ("Composite", false), ("Color", color), ("Effects", !color), ("Animation", false), ("Fades", false), ("Transition In", false)] {
        super::inspector::set_section_open(ctx, s, open);
    }
}
