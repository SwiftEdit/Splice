//! Scripted walk-through for documentation screenshots, GPUI version of
//! `crate::autopilot`: the same steps and timing. GPUI cannot read back its
//! window, so each screenshot is announced on stderr as
//! `AUTOPILOT-SHOT <dir>/<name>` and taken by an external tool (e.g. a
//! script that captures the window when the line appears).

use super::editor::EditorView;
use super::welcome::WelcomeView;
use crate::editor::Page;
use gpui::{AnyWindowHandle, App, WeakEntity};
use std::path::PathBuf;
use std::time::{Duration, Instant};

/// Windows the autopilot drives.
#[derive(Default)]
pub struct Handles {
    pub splash: bool,
    pub welcome: Option<(AnyWindowHandle, WeakEntity<WelcomeView>)>,
    pub editor: Option<WeakEntity<EditorView>>,
}

pub struct Autopilot {
    out: PathBuf,
    step: usize,
    since: Instant,
}

impl Autopilot {
    pub fn from_env() -> Option<Self> {
        let out = PathBuf::from(std::env::var_os("SPLICE_AUTOPILOT")?);
        std::fs::create_dir_all(&out).ok()?;
        Some(Self { out, step: 0, since: Instant::now() })
    }

    fn waited(&self, ms: u64) -> bool {
        self.since.elapsed() >= Duration::from_millis(ms)
    }

    fn shot(&self, name: &str) {
        eprintln!("AUTOPILOT-SHOT {}", self.out.join(name).display());
    }

    fn next(&mut self) {
        self.step += 1;
        self.since = Instant::now();
    }
}

/// Starts the walk-through if `SPLICE_AUTOPILOT` is set.
pub fn start(cx: &mut App) {
    let Some(mut ap) = Autopilot::from_env() else { return };
    cx.spawn(async move |cx| loop {
        cx.background_executor().timer(Duration::from_millis(100)).await;
        let keep = cx.update(|cx| tick(&mut ap, cx));
        if !keep {
            break;
        }
    })
    .detach();
}

fn editor(cx: &App) -> Option<gpui::Entity<EditorView>> {
    cx.global::<super::Shell>().handles.editor.as_ref()?.upgrade()
}

/// One step; `false` when finished.
fn tick(ap: &mut Autopilot, cx: &mut App) -> bool {
    let h = &cx.global::<super::Shell>().handles;
    let (splash, welcome) = (h.splash, h.welcome.clone());
    let ed = editor(cx);
    // Edits the editor state and redraws.
    let edit = |cx: &mut App, f: &dyn Fn(&mut EditorView)| {
        if let Some(e) = editor(cx) {
            e.update(cx, |v, cx| {
                f(v);
                cx.notify();
            });
        }
    };
    match ap.step {
        0 if splash && ap.waited(1500) => {
            ap.shot("01-splash.png");
            ap.next();
        }
        1 if welcome.is_some() && ap.waited(1500) => {
            if let Some((_, w)) = &welcome {
                let _ = w.update(cx, |w, cx| {
                    w.autopilot_demo_dir();
                    cx.notify();
                });
            }
            ap.shot("02-start.png");
            ap.next();
        }
        2 if ap.waited(400) && ap.since.elapsed() < Duration::from_millis(500) => {
            if let Some((_, w)) = &welcome {
                let _ = w.update(cx, |w, cx| w.autopilot_showcase(cx));
            }
        }
        2 if ap.waited(1400) => {
            ap.shot("03-new-project.png");
            ap.next();
        }
        3 if ap.waited(600) => {
            if let Some((handle, w)) = welcome {
                let demo = w.update(cx, |w, cx| w.autopilot_close_dialog(cx)).ok().flatten();
                if let Some(dir) = demo {
                    super::open_editor(cx, crate::app::demo_project(), Some(dir));
                    let _ = handle.update(cx, |_, window, _| window.remove_window());
                }
            }
            ap.next();
        }
        4 if ed.as_ref().is_some_and(|e| e.read(cx).e.demo_ready()) && ap.waited(2500) => {
            edit(cx, &|v| v.e.autopilot_prepare_edit());
            ap.next();
        }
        5 if ap.waited(2600) => {
            ap.shot("04-editor.png");
            ap.next();
        }
        6 if ap.waited(500) => {
            edit(cx, &|v| v.e.autopilot_select_surround());
            ap.next();
        }
        7 if ap.waited(1400) => {
            ap.shot("05-surround-panner.png");
            ap.next();
        }
        8 if ap.waited(400) => {
            edit(cx, &|v| {
                v.e.page = Page::Audio;
                let f = v.e.project.timeline.rate.secs_to_frame(21.4);
                v.e.engine.seek(f);
            });
            ap.next();
        }
        9 if ap.waited(1800) => {
            ap.shot("06-audio-page.png");
            ap.next();
        }
        10 if ap.waited(400) => {
            edit(cx, &|v| v.e.page = Page::Deliver);
            ap.next();
        }
        11 if ap.waited(1200) => {
            ap.shot("07-deliver.png");
            ap.next();
        }
        12 if ap.waited(400) => {
            // Custom immersive layout with two subwoofers and six height speakers.
            let custom = splice_core::ChannelLayout::of(&["FL", "FR", "FC", "LFE", "BL", "BR", "SL", "SR", "LFE2", "TFL", "TFR", "TSL", "TSR", "TBL", "TBR"]);
            crate::layouts::save_user("Studio 7.2.6", custom);
            edit(cx, &|v| {
                v.e.page = Page::Audio;
                v.e.designer.open(crate::layouts::Target::Master, custom);
            });
            ap.next();
        }
        13 if ap.waited(1200) => {
            ap.shot("08-speaker-layout.png");
            ap.next();
        }
        14 if ap.waited(400) => {
            let page = std::env::var("SPLICE_SETTINGS_PAGE").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
            edit(cx, &|v| {
                v.e.designer = Default::default();
                v.e.page = Page::Edit;
                v.e.settings_open = true;
                v.e.settings_page = page;
            });
            ap.next();
        }
        15 if ap.waited(1000) => {
            ap.shot("09-settings.png");
            ap.next();
        }
        16 if ap.waited(400) => {
            edit(cx, &|v| {
                v.e.settings_open = false;
                v.e.page = Page::Media;
            });
            ap.next();
        }
        17 if ap.waited(1200) => {
            ap.shot("10-media-page.png");
            ap.next();
        }
        18 if ap.waited(400) => {
            edit(cx, &|v| {
                v.e.page = Page::Edit;
                crate::editor::demo::show_transition(&mut v.e);
            });
            ap.next();
        }
        19 if ap.waited(1500) => {
            ap.shot("11-transitions.png");
            ap.next();
        }
        20 if ap.waited(400) => {
            edit(cx, &|v| crate::editor::demo::show_keyframes(&mut v.e));
            ap.next();
        }
        21 if ap.waited(1500) => {
            ap.shot("12-keyframes.png");
            ap.next();
        }
        22 if ap.waited(400) => {
            edit(cx, &|v| crate::editor::demo::show_effects(&mut v.e, "Cinematic"));
            ap.next();
        }
        23 if ap.waited(2500) => {
            ap.shot("13-effects.png");
            ap.next();
        }
        24 if ap.waited(400) => {
            edit(cx, &|v| crate::editor::demo::show_effects(&mut v.e, "Retro & Glitch"));
            ap.next();
        }
        25 if ap.waited(2500) => {
            ap.shot("14-video-effects.png");
            ap.next();
        }
        26 if ap.waited(1500) => {
            eprintln!("AUTOPILOT-DONE");
            cx.quit();
            return false;
        }
        _ => {}
    }
    true
}
