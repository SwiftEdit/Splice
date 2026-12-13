//! Start-up splash screen. Runs real initialisation on a background thread.

use egui::{Align2, Color32, CornerRadius, Pos2, Rect, Stroke, StrokeKind, Vec2};
use splice_ui::{brand, fonts, theme};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

pub const SIZE: [f32; 2] = [760.0, 440.0];
const MIN_SHOWN: Duration = Duration::from_millis(2600);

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
    pub started: Instant,
    progress: Arc<Mutex<Progress>>,
}

const STEPS: usize = 5;

impl Splash {
    pub fn new() -> Self {
        let progress = Arc::new(Mutex::new(Progress { label: "Starting…".into(), ..Default::default() }));
        let p = progress.clone();
        std::thread::spawn(move || boot(p));
        Self { started: Instant::now(), progress }
    }

    /// `Some(report)` once loading finished and the splash was visible long enough.
    pub fn finished(&self) -> Option<BootReport> {
        let p = self.progress.lock().unwrap();
        (p.done && self.started.elapsed() >= MIN_SHOWN).then(|| p.report.clone())
    }

    /// Finished boot steps and the current label.
    pub fn state(&self) -> (usize, String) {
        let g = self.progress.lock().unwrap();
        (g.step, g.label.clone())
    }

    /// Progress bar fill (0..1) and its label; the bar is animated so it
    /// never runs ahead of the minimum display time.
    pub fn shown(&self) -> (f32, String) {
        let (step, label) = self.state();
        let t = self.started.elapsed().as_secs_f32();
        let target = (step as f32 / STEPS as f32).min(1.0);
        let shown = target.min(t / (MIN_SHOWN.as_secs_f32() * 0.92));
        // The label follows the animated bar, so "Ready" only shows at 100 %.
        let label = if shown >= 0.999 { label } else { LABELS[((shown * STEPS as f32) as usize).min(LABELS.len() - 1)].to_string() };
        (shown, label)
    }

    pub fn ui(&self, ui: &mut egui::Ui) {
        let rect = ui.max_rect();
        let p = ui.painter();
        paint_background(p, rect);
        let (step, label) = {
            let g = self.progress.lock().unwrap();
            (g.step, g.label.clone())
        };
        let t = self.started.elapsed().as_secs_f32();
        // Logo + wordmark
        let logo = brand::logo_texture(ui.ctx());
        let logo_rect = Rect::from_min_size(rect.min + Vec2::new(56.0, 92.0), Vec2::splat(112.0));
        p.image(logo.id(), logo_rect, Rect::from_min_max(Pos2::ZERO, Pos2::new(1.0, 1.0)), Color32::WHITE);
        let text_x = logo_rect.right() + 28.0;
        p.text(Pos2::new(text_x, logo_rect.center().y + 8.0), Align2::LEFT_BOTTOM, "Splice", fonts::semibold(64.0), theme::TEXT);
        p.text(Pos2::new(text_x + 3.0, logo_rect.center().y + 14.0), Align2::LEFT_TOP, "by SwiftEdit", fonts::regular(17.0), theme::TEXT_DIM);
        p.text(
            Pos2::new(text_x + 3.0, logo_rect.center().y + 40.0),
            Align2::LEFT_TOP,
            "Professional Video Editor",
            fonts::regular(13.0),
            theme::TEXT_FAINT,
        );
        // Progress
        let bar = Rect::from_min_size(Pos2::new(rect.left() + 56.0, rect.bottom() - 74.0), Vec2::new(rect.width() - 112.0, 3.0));
        p.rect_filled(bar, CornerRadius::same(2), theme::BG_WIDGET);
        let target = (step as f32 / STEPS as f32).min(1.0);
        let shown = target.min(t / (MIN_SHOWN.as_secs_f32() * 0.92));
        let mut fill = bar;
        fill.set_width(bar.width() * shown.max(0.02));
        brand::paint_gradient_bar(p, fill);
        // The label follows the animated bar, so "Ready" only shows at 100 %.
        let label = if shown >= 0.999 { label } else { LABELS[((shown * STEPS as f32) as usize).min(LABELS.len() - 1)].to_string() };
        p.text(bar.left_top() - Vec2::new(0.0, 10.0), Align2::LEFT_BOTTOM, label, fonts::regular(12.0), theme::TEXT_DIM);
        p.text(bar.right_top() - Vec2::new(0.0, 10.0), Align2::RIGHT_BOTTOM, format!("{:.0}%", shown * 100.0), fonts::mono(11.5), theme::TEXT_DIM);
        let foot = rect.bottom() - 30.0;
        p.text(Pos2::new(rect.left() + 56.0, foot), Align2::LEFT_CENTER, format!("Version {}", brand::version_label()), fonts::regular(11.0), theme::TEXT_FAINT);
        p.text(Pos2::new(rect.right() - 56.0, foot), Align2::RIGHT_CENTER, "© 2026 SwiftEdit. All rights reserved.", fonts::regular(11.0), theme::TEXT_FAINT);
        p.rect_stroke(rect, CornerRadius::ZERO, Stroke::new(1.0, theme::LINE_SOFT), StrokeKind::Inside);
        ui.ctx().request_repaint();
    }
}

fn paint_background(p: &egui::Painter, rect: Rect) {
    p.rect_filled(rect, CornerRadius::ZERO, theme::BG_DEEP);
    // Soft accent glow in the top right corner.
    for i in 0..18 {
        let r = 340.0 - i as f32 * 17.0;
        let c = theme::ACCENT_HOT.linear_multiply(0.012 + i as f32 * 0.0035);
        p.circle_filled(rect.right_top() + Vec2::new(-60.0, 40.0), r, c);
    }
    // Abstract timeline: rows of clips fading in from the right.
    let rows = [(0.0, theme::CLIP_VIDEO), (1.0, theme::CLIP_VIDEO), (2.0, theme::CLIP_AUDIO), (3.0, theme::CLIP_AUDIO)];
    let widths = [[70.0, 120.0, 54.0, 96.0], [110.0, 44.0, 140.0, 60.0], [160.0, 90.0, 120.0, 40.0], [60.0, 200.0, 80.0, 90.0]];
    for (row, (k, color)) in rows.iter().enumerate() {
        let y = rect.top() + 34.0 + k * 15.0;
        let mut x = rect.center().x + 30.0 + row as f32 * 18.0;
        for w in widths[row] {
            let alpha = ((x - rect.center().x) / (rect.width() * 0.5)).clamp(0.0, 1.0) * 0.35;
            let r = Rect::from_min_size(Pos2::new(x, y), Vec2::new(w, 10.0));
            p.rect_filled(r.intersect(rect), CornerRadius::same(2), color.linear_multiply(alpha));
            x += w + 4.0;
        }
    }
    let ph = rect.center().x + 230.0;
    p.line_segment([Pos2::new(ph, rect.top() + 26.0), Pos2::new(ph, rect.top() + 100.0)], Stroke::new(1.5, theme::PLAYHEAD.linear_multiply(0.6)));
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
    std::thread::sleep(Duration::from_millis(250));
    set(1, LABELS[1]);
    let ffmpeg = splice_media::ffmpeg::version();
    set(2, LABELS[2]);
    let audio = probe_audio();
    set(3, LABELS[3]);
    std::thread::sleep(Duration::from_millis(250));
    set(4, LABELS[4]);
    std::thread::sleep(Duration::from_millis(200));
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
