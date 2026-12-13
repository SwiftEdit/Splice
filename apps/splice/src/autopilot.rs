//! Scripted walk-through used to produce documentation screenshots.
//! Enabled with `SPLICE_AUTOPILOT=<output dir>` (plus `SPLICE_DEMO_MEDIA`).

use crate::app::{SpliceApp, Stage};
use crate::editor::Page;
use std::path::PathBuf;
use std::time::{Duration, Instant};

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

    fn shot(&self, ctx: &egui::Context, name: &str) {
        let path = self.out.join(name);
        ctx.request_screenshot(move |img| {
            let [w, h] = img.resolution();
            let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
            if let Err(e) = image::save_buffer(&path, &bytes, w as u32, h as u32, image::ColorType::Rgba8) {
                eprintln!("screenshot failed: {e}");
            } else {
                eprintln!("saved {}", path.display());
            }
        });
    }

    fn next(&mut self) {
        self.step += 1;
        self.since = Instant::now();
    }

    fn waited(&self, ms: u64) -> bool {
        self.since.elapsed() >= Duration::from_millis(ms)
    }

    /// Returns `false` when finished.
    pub fn tick(&mut self, app: &mut SpliceApp, ctx: &egui::Context) -> bool {
        ctx.request_repaint();
        match (self.step, &mut app.stage) {
            (0, Stage::Splash(_)) if self.waited(1500) => {
                self.shot(ctx, "01-splash.png");
                self.next();
            }
            (1, Stage::Welcome(w)) if self.waited(1500) => {
                w.demo_dir = w.demo_dir.take().or_else(|| std::env::var_os("SPLICE_DEMO_MEDIA").map(PathBuf::from));
                self.shot(ctx, "02-start.png");
                self.next();
            }
            (2, Stage::Welcome(w)) if self.waited(400) && !w.new_project.open => {
                w.new_project.showcase();
            }
            (2, Stage::Welcome(w)) if self.waited(1400) => {
                self.shot(ctx, "03-new-project.png");
                self.next();
            }
            (3, Stage::Welcome(w)) if self.waited(600) => {
                w.new_project.open = false;
                if let Some(d) = w.demo_dir.clone() {
                    let tl = splice_core::Timeline::new("Summer Coast Edit", splice_core::FrameRate::FPS_25, 1920, 1080, splice_core::ChannelLayout::Surround714);
                    app.open_editor(ctx, splice_core::Project::new("Splice Demo", tl), Some(d));
                }
                self.next();
            }
            (4, Stage::Editor(e)) if e.demo_ready() && self.waited(2500) => {
                e.autopilot_prepare_edit();
                self.next();
            }
            (5, Stage::Editor(_)) if self.waited(2600) => {
                self.shot(ctx, "04-editor.png");
                self.next();
            }
            (6, Stage::Editor(e)) if self.waited(500) => {
                e.autopilot_select_surround();
                self.next();
            }
            (7, Stage::Editor(_)) if self.waited(1400) => {
                self.shot(ctx, "05-surround-panner.png");
                self.next();
            }
            (8, Stage::Editor(e)) if self.waited(400) => {
                e.page = Page::Audio;
                e.engine.seek(e.project.timeline.rate.secs_to_frame(21.4));
                self.next();
            }
            (9, Stage::Editor(_)) if self.waited(1800) => {
                self.shot(ctx, "06-audio-page.png");
                self.next();
            }
            (10, Stage::Editor(e)) if self.waited(400) => {
                e.page = Page::Deliver;
                self.next();
            }
            (11, Stage::Editor(_)) if self.waited(1200) => {
                self.shot(ctx, "07-deliver.png");
                self.next();
            }
            (12, Stage::Editor(e)) if std::env::var_os("SPLICE_AUTOPILOT_RENDER").is_some() && e.deliver.job.is_none() => {
                // Optional: really render the demo (7.1.4 → 12-channel PCM in MOV).
                e.engine.pause();
                e.deliver.settings.folder = self.out.join("render");
                match crate::editor::render::start(&e.project, &e.deliver.settings) {
                    Ok(job) => e.deliver.job = Some(job),
                    Err(err) => eprintln!("render failed to start: {err}"),
                }
            }
            (12, Stage::Editor(e)) if e.deliver.job.as_ref().is_some_and(|j| !j.finished()) => {}
            (12, Stage::Editor(e)) if self.waited(400) => {
                if let Some(j) = &e.deliver.job {
                    eprintln!("render: {}", j.progress().1);
                }
                // Custom immersive layout with two subwoofers and six height speakers.
                let custom = splice_core::ChannelLayout::of(&[
                    "FL", "FR", "FC", "LFE", "BL", "BR", "SL", "SR", "LFE2", "TFL", "TFR", "TSL", "TSR", "TBL", "TBR",
                ]);
                crate::layouts::save_user("Studio 7.2.6", custom);
                e.page = Page::Audio;
                e.designer.open(crate::layouts::Target::Master, custom);
                self.next();
            }
            (13, Stage::Editor(_)) if self.waited(1200) => {
                self.shot(ctx, "08-speaker-layout.png");
                self.next();
            }
            (14, Stage::Editor(e)) if self.waited(400) => {
                e.designer = Default::default();
                e.page = Page::Edit;
                e.settings_open = true;
                e.settings_page = std::env::var("SPLICE_SETTINGS_PAGE").ok().and_then(|v| v.parse().ok()).unwrap_or(2);
                self.next();
            }
            (15, Stage::Editor(_)) if self.waited(1000) => {
                self.shot(ctx, "09-settings.png");
                self.next();
            }
            (16, Stage::Editor(e)) if self.waited(400) => {
                e.settings_open = false;
                e.page = Page::Media;
                self.next();
            }
            (17, Stage::Editor(_)) if self.waited(1200) => {
                self.shot(ctx, "10-media-page.png");
                self.next();
            }
            (18, Stage::Editor(e)) if self.waited(400) => {
                e.page = Page::Edit;
                crate::editor::demo::show_transition(e, ctx);
                self.next();
            }
            (19, Stage::Editor(_)) if self.waited(1500) => {
                self.shot(ctx, "11-transitions.png");
                self.next();
            }
            (20, Stage::Editor(e)) if self.waited(400) => {
                crate::editor::demo::show_keyframes(e, ctx);
                self.next();
            }
            (21, Stage::Editor(_)) if self.waited(1500) => {
                self.shot(ctx, "12-keyframes.png");
                self.next();
            }
            (22, Stage::Editor(e)) if self.waited(400) => {
                crate::editor::demo::show_effects(e, ctx, "Cinematic");
                self.next();
            }
            (23, Stage::Editor(_)) if self.waited(2500) => {
                self.shot(ctx, "13-effects.png");
                self.next();
            }
            (24, Stage::Editor(e)) if self.waited(400) => {
                crate::editor::demo::show_effects(e, ctx, "Retro & Glitch");
                self.next();
            }
            (25, Stage::Editor(_)) if self.waited(2500) => {
                self.shot(ctx, "14-video-effects.png");
                self.next();
            }
            (26, _) if self.waited(1500) => {
                ctx.send_viewport_cmd(egui::ViewportCommand::Close);
                return false;
            }
            _ => {}
        }
        true
    }
}
