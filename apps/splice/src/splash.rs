//! Start-up splash (FADE's design in Splice colours): the flight through
//! the tunnel of clips, the Splice mark, a running timecode, the current
//! boot step and a thin progress bar. Real initialisation runs on a
//! background thread; this module holds the state both frontends draw.

use splice_ui::tunnel::{self, atmosphere::Layer, Scene, Shape, SPEED_IDLE, SPEED_LOADING};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant, SystemTime, UNIX_EPOCH};

pub const SIZE: [f32; 2] = [816.0, 480.0];
/// Window pixels per scene unit.
pub const UNIT: f32 = SIZE[0] / tunnel::W;
/// Shown at least this long, so the animation is seen.
const MIN_SHOWN: Duration = Duration::from_secs(4);
/// "Ready" with a full bar stays this long.
const READY_HOLD: Duration = Duration::from_millis(350);

#[derive(Clone, Default)]
pub struct BootReport {
    pub ffmpeg: Option<String>,
    pub audio_device: Option<String>,
}

#[derive(Default)]
struct Progress {
    step: usize,
    label: String,
    done: bool,
    report: BootReport,
}

pub struct Splash {
    started: Instant,
    progress: Arc<Mutex<Progress>>,
    scene: Scene,
    /// Vignette, grain and the fade behind the status line.
    pub atmosphere: Arc<Layer>,
    last_tick: Option<Instant>,
    /// Progress bar fill, eased towards the finished steps.
    shown: f32,
    ready_since: Option<Instant>,
}

const STEPS: usize = 5;

impl Splash {
    pub fn new() -> Self {
        let progress = Arc::new(Mutex::new(Progress { label: LABELS[0].into(), ..Default::default() }));
        let p = progress.clone();
        std::thread::spawn(move || boot(p));
        let seed = SystemTime::now().duration_since(UNIX_EPOCH).map_or(1, |d| d.as_secs() ^ u64::from(d.subsec_nanos()));
        Self {
            started: Instant::now(),
            progress,
            scene: Scene::new(seed),
            atmosphere: Arc::new(tunnel::atmosphere::render(seed ^ 0x9e37_79b9_7f4a_7c15)),
            last_tick: None,
            shown: 0.0,
            ready_since: None,
        }
    }

    /// Advances the animation one frame; `Some(report)` once loading
    /// finished, the bar is full and the splash was visible long enough.
    pub fn tick(&mut self) -> Option<BootReport> {
        let now = Instant::now();
        let dt = self.last_tick.map_or(0.0, |l| now.saturating_duration_since(l).as_secs_f32()).min(0.05);
        self.last_tick = Some(now);
        let (step, done, report) = {
            let g = self.progress.lock().unwrap();
            (g.step, g.done, g.report.clone())
        };
        self.scene.advance(dt, if done { SPEED_IDLE } else { SPEED_LOADING });
        let target = (step as f32 / STEPS as f32).min(1.0);
        self.shown += (target - self.shown) * (1.0 - (-dt * 7.0).exp());
        if target - self.shown < 0.002 {
            self.shown = target;
        }
        if !done || self.shown < 1.0 {
            return None;
        }
        let since = *self.ready_since.get_or_insert(now);
        (now.duration_since(since) >= READY_HOLD && now.duration_since(self.started) >= MIN_SHOWN).then_some(report)
    }

    /// The tunnel, in scene units (`tunnel::W` × `tunnel::H`).
    pub fn shapes(&self) -> Vec<Shape> {
        self.scene.shapes()
    }

    /// Progress bar fill, 0..=1.
    pub fn shown(&self) -> f32 {
        self.shown
    }

    /// The current boot step, or "Ready".
    pub fn status(&self) -> String {
        let g = self.progress.lock().unwrap();
        if g.done { "Ready".into() } else { g.label.clone() }
    }

    /// Running timecode at 30 fps since the splash opened.
    pub fn timecode(&self) -> String {
        timecode(self.started.elapsed())
    }
}

fn timecode(elapsed: Duration) -> String {
    let frames = elapsed.as_millis() * 30 / 1000;
    format!("{:02}:{:02}:{:02}:{:02}", frames / 108_000, frames / 1800 % 60, frames / 30 % 60, frames % 30)
}

/// Where the overlay goes (window pixels from the top left): the mark,
/// name and timecode row, the status row and the bar.
pub struct Layout {
    pub mark: [f32; 4],
    pub name_x: f32,
    pub top_y: f32,
    pub right_x: f32,
    pub status_y: f32,
    pub bar: [f32; 4],
}

pub fn layout(width: f32, height: f32) -> Layout {
    let u = |v: f32| v * UNIT;
    let (left, right) = (u(22.0), width - u(22.0));
    let top_y = u(20.0) + u(12.0);
    let bar_y = height - u(10.0) - u(2.0);
    Layout {
        mark: [left, top_y - u(12.0), u(24.0), u(24.0)],
        name_x: left + u(24.0) + u(8.0),
        top_y,
        right_x: right,
        status_y: bar_y - u(7.0) - u(8.0),
        bar: [left, bar_y, right - left, u(2.0)],
    }
}

const LABELS: [&str; 5] = [
    "Loading interface…",
    "Checking FFmpeg media backend…",
    "Probing audio devices…",
    "Allocating playback cache…",
    "Loading speaker layouts and recent projects…",
];

fn boot(p: Arc<Mutex<Progress>>) {
    let set = |step: usize, label: &str| {
        let mut g = p.lock().unwrap();
        g.step = step;
        g.label = label.to_string();
    };
    set(0, LABELS[0]);
    set(1, LABELS[1]);
    let ffmpeg = splice_media::ffmpeg::version();
    set(2, LABELS[2]);
    let audio = probe_audio();
    set(3, LABELS[3]);
    set(4, LABELS[4]);
    let mut g = p.lock().unwrap();
    g.step = STEPS;
    g.label = "Ready".into();
    g.report = BootReport { ffmpeg, audio_device: audio };
    g.done = true;
}

fn probe_audio() -> Option<String> {
    use cpal::traits::{DeviceTrait, HostTrait};
    let device = cpal::default_host().default_output_device()?;
    let name = device.description().ok()?.name().to_string();
    let ch = device.default_output_config().ok()?.channels();
    Some(format!("{name} ({ch} ch)"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn timecode_counts_frames() {
        assert_eq!(timecode(Duration::ZERO), "00:00:00:00");
        assert_eq!(timecode(Duration::from_millis(2_667)), "00:00:02:20");
        assert_eq!(timecode(Duration::from_secs(3_661)), "01:01:01:00");
    }
}
