//! Installer state machine: Welcome → License → Location → Components →
//! Installing → Finished. When Splice is already installed the setup becomes
//! an update: Welcome → Installing → Finished, same folder, same options.

use crate::components::{default_dir, Choices};
use crate::payload::Payload;
use std::path::PathBuf;
use std::sync::Arc;

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Step {
    Welcome,
    License,
    Location,
    Components,
    Installing,
    Finished,
}

pub const UPDATE_STEPS: [(Step, &str); 3] = [(Step::Welcome, "Welcome"), (Step::Installing, "Update"), (Step::Finished, "Finish")];

pub const STEPS: [(Step, &str); 6] = [
    (Step::Welcome, "Welcome"),
    (Step::License, "License"),
    (Step::Location, "Location"),
    (Step::Components, "Components"),
    (Step::Installing, "Install"),
    (Step::Finished, "Finish"),
];

pub struct Installer {
    pub step: Step,
    pub accepted: bool,
    pub dir: PathBuf,
    pub choices: Choices,
    pub payload: Option<Arc<Payload>>,
    pub job: Option<crate::install::Shared>,
    pub autopilot: Option<crate::autopilot::Autopilot>,
    /// Earlier installation that this setup updates.
    pub existing: Option<crate::existing::Existing>,
    /// Splice is running from the install folder: nothing can be replaced.
    pub running: bool,
    checked: std::time::Instant,
}

impl Installer {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        splice_ui::fonts::install(&cc.egui_ctx);
        splice_ui::theme::apply(&cc.egui_ctx);
        let mut app = Self::load();
        app.autopilot = crate::autopilot::Autopilot::from_env();
        app
    }

    /// Finds the payload and an earlier installation (no UI).
    pub fn load() -> Self {
        let override_dir = std::env::var_os("SPLICE_INSTALL_DIR").map(PathBuf::from);
        let existing = crate::existing::find(override_dir.as_deref());
        let dir = existing.as_ref().map(|e| e.dir.clone()).or(override_dir).unwrap_or_else(default_dir);
        let payload = Payload::locate().map(Arc::new);
        let mut choices = existing.as_ref().map(|e| e.choices()).unwrap_or_default();
        if let Some(p) = &payload {
            choices.ffmpeg &= p.has("bin/");
        }
        let running = crate::existing::is_running(&dir);
        Self { step: Step::Welcome, accepted: false, dir, choices, payload, job: None, autopilot: None, existing, running, checked: std::time::Instant::now() }
    }

    pub fn is_update(&self) -> bool {
        self.existing.is_some()
    }

    pub fn steps(&self) -> &'static [(Step, &'static str)] {
        if self.is_update() { &UPDATE_STEPS } else { &STEPS }
    }

    pub fn index(&self) -> usize {
        self.steps().iter().position(|s| s.0 == self.step).unwrap_or(0)
    }

    /// The install job ended with an error (Retry is offered).
    pub fn failed(&self) -> bool {
        self.job.as_ref().is_some_and(|j| {
            let s = j.lock().unwrap();
            s.finished && s.error.is_some()
        })
    }

    pub fn can_continue(&self) -> bool {
        let next_installs = self.steps().get(self.index() + 1).is_some_and(|s| s.0 == Step::Installing);
        if next_installs && (self.running || self.payload.is_none()) {
            return false;
        }
        match self.step {
            Step::License => self.accepted,
            Step::Location => !self.dir.as_os_str().is_empty(),
            Step::Installing => self.job.as_ref().is_some_and(|j| {
                let s = j.lock().unwrap();
                s.finished && s.error.is_none()
            }),
            _ => true,
        }
    }

    pub fn next(&mut self) {
        let steps = self.steps();
        let i = (self.index() + 1).min(steps.len() - 1);
        self.step = steps[i].0;
        if self.step == Step::Installing && self.job.is_none() {
            self.start_job();
        }
    }

    fn start_job(&mut self) {
        if let Some(p) = &self.payload {
            let old = self.existing.as_ref().map(|e| e.manifest.files.clone()).unwrap_or_default();
            self.job = Some(crate::install::start(p.clone(), self.dir.clone(), &self.choices, old));
        }
    }

    /// After a failed install: try again (once Splice is closed).
    pub fn retry(&mut self) {
        if !self.running {
            self.start_job();
        }
    }

    pub fn back(&mut self) {
        if matches!(self.step, Step::Installing | Step::Finished) {
            return;
        }
        self.step = self.steps()[self.index().saturating_sub(1)].0;
    }

    /// Re-checks once a second whether Splice is still running. Returns
    /// `true` while that matters: the caller redraws again in a second.
    pub fn poll_running(&mut self) -> bool {
        let relevant = matches!(self.step, Step::Welcome | Step::License | Step::Location | Step::Components) || self.failed();
        if relevant && self.checked.elapsed().as_millis() > 1000 {
            self.running = crate::existing::is_running(&self.dir);
            self.checked = std::time::Instant::now();
        }
        relevant
    }

    pub fn launch(&self) {
        let exe = self.dir.join(crate::components::EXE);
        let _ = std::process::Command::new(exe).current_dir(&self.dir).spawn();
    }
}

impl eframe::App for Installer {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        if let Some(mut a) = self.autopilot.take() {
            if a.tick(self, ui.ctx()) {
                self.autopilot = Some(a);
            }
        }
        if self.poll_running() {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(1000));
        }
        crate::chrome::show(self, ui);
        if self.step == Step::Installing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
}
