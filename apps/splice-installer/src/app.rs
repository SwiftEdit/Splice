//! Installer state machine: Welcome → License → Location → Components →
//! Installing → Finished.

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
}

impl Installer {
    pub fn new(cc: &eframe::CreationContext) -> Self {
        splice_ui::fonts::install(&cc.egui_ctx);
        splice_ui::theme::apply(&cc.egui_ctx);
        let dir = std::env::var_os("SPLICE_INSTALL_DIR").map(PathBuf::from).unwrap_or_else(default_dir);
        let payload = Payload::locate().map(Arc::new);
        let mut choices = Choices::default();
        if let Some(p) = &payload {
            choices.ffmpeg = p.has("bin/");
            choices.demo = p.has("demo-media/");
        }
        Self { step: Step::Welcome, accepted: false, dir, choices, payload, job: None, autopilot: crate::autopilot::Autopilot::from_env() }
    }

    pub fn index(&self) -> usize {
        STEPS.iter().position(|s| s.0 == self.step).unwrap_or(0)
    }

    pub fn can_continue(&self) -> bool {
        match self.step {
            Step::License => self.accepted,
            Step::Location => !self.dir.as_os_str().is_empty(),
            Step::Components => self.payload.is_some(),
            Step::Installing => self.job.as_ref().is_some_and(|j| j.lock().unwrap().finished),
            _ => true,
        }
    }

    pub fn next(&mut self) {
        let i = (self.index() + 1).min(STEPS.len() - 1);
        self.step = STEPS[i].0;
        if self.step == Step::Installing && self.job.is_none() {
            if let Some(p) = &self.payload {
                self.job = Some(crate::install::start(p.clone(), self.dir.clone(), &self.choices));
            }
        }
    }

    pub fn back(&mut self) {
        if matches!(self.step, Step::Installing | Step::Finished) {
            return;
        }
        self.step = STEPS[self.index().saturating_sub(1)].0;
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
        crate::chrome::show(self, ui);
        if self.step == Step::Installing {
            ui.ctx().request_repaint_after(std::time::Duration::from_millis(50));
        }
    }
}
