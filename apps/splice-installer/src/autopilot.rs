//! Scripted run for documentation screenshots:
//! `SPLICE_INSTALLER_AUTOPILOT=<dir>` (+ `SPLICE_INSTALL_DIR` for the target).

use crate::app::{Installer, Step};
use std::path::PathBuf;
use std::time::{Duration, Instant};

pub struct Autopilot {
    out: PathBuf,
    shots: usize,
    since: Instant,
}

impl Autopilot {
    pub fn from_env() -> Option<Self> {
        let out = PathBuf::from(std::env::var_os("SPLICE_INSTALLER_AUTOPILOT")?);
        std::fs::create_dir_all(&out).ok()?;
        Some(Self { out, shots: 0, since: Instant::now() })
    }

    fn shot(&mut self, ctx: &egui::Context, name: &str) {
        let path = self.out.join(format!("setup-{}-{name}.png", self.shots + 1));
        self.shots += 1;
        self.since = Instant::now();
        ctx.request_screenshot(move |img| {
            let [w, h] = img.resolution();
            let bytes: Vec<u8> = img.pixels().iter().flat_map(|c| c.to_array()).collect();
            match image::save_buffer(&path, &bytes, w as u32, h as u32, image::ColorType::Rgba8) {
                Ok(()) => eprintln!("saved {}", path.display()),
                Err(e) => eprintln!("screenshot failed: {e}"),
            }
        });
    }

    /// Returns `false` when done. Each page is shown, captured, then advanced.
    pub fn tick(&mut self, app: &mut Installer, ctx: &egui::Context) -> bool {
        ctx.request_repaint();
        let wait = self.since.elapsed() >= Duration::from_millis(900);
        let shot_taken = self.shots > app.index();
        if !wait {
            return true;
        }
        if !shot_taken {
            if app.step == Step::License && !app.accepted {
                app.accepted = true;
                return true;
            }
            if app.step == Step::Installing && !app.can_continue() && !app.failed() {
                return true;
            }
            let name = format!("{:?}", app.step).to_lowercase();
            self.shot(ctx, &name);
            return true;
        }
        if app.step == Step::Finished {
            ctx.send_viewport_cmd(egui::ViewportCommand::Close);
            return false;
        }
        if !app.can_continue() {
            return true; // e.g. Splice is running: wait like a user would
        }
        app.next();
        if app.step == Step::Finished {
            app.choices.launch_after = false;
        }
        self.since = Instant::now();
        true
    }
}
