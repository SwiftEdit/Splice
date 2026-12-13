use super::super::Editor;
use egui::{CornerRadius, Pos2, Rect, Sense, Ui, Vec2};
use splice_core::{ClipId, Timeline, TrackId, TrackKind};
use splice_ui::theme;

pub const TOOLBAR_H: f32 = 32.0;
pub const RULER_H: f32 = 30.0;
pub const SCROLLBAR_H: f32 = 10.0;
const GROUP_GAP: f32 = 6.0;

#[derive(Clone, Copy, Debug)]
pub struct Geometry {
    pub corner: Rect,
    pub ruler: Rect,
    pub headers: Rect,
    pub tracks: Rect,
    pub scrollbar: Rect,
}

#[derive(Clone, Copy, Debug)]
pub struct Row {
    pub track: TrackId,
    pub kind: TrackKind,
    /// Top relative to the tracks area (before vertical scroll).
    pub y: f32,
    pub h: f32,
}

impl Row {
    pub fn rect(&self, g: &Geometry, scroll_y: f32) -> Rect {
        Rect::from_min_size(Pos2::new(g.tracks.left(), g.tracks.top() + self.y - scroll_y), Vec2::new(g.tracks.width(), self.h))
    }
}

/// Video tracks top-down (highest first), then audio tracks. Heights come
/// from the settings.
pub fn rows(tl: &Timeline, prefs: &crate::prefs::Prefs) -> Vec<Row> {
    let (video_h, audio_h, surround_h) = (prefs.video_track_h.max(30.0), prefs.audio_track_h.max(30.0), prefs.surround_track_h.max(40.0));
    let mut out = Vec::new();
    let mut y = 2.0;
    let video: Vec<_> = tl.tracks_of(TrackKind::Video).collect();
    for t in video.iter().rev() {
        out.push(Row { track: t.id, kind: TrackKind::Video, y, h: video_h });
        y += video_h + 1.0;
    }
    y += GROUP_GAP;
    for t in tl.tracks_of(TrackKind::Audio) {
        let h = if t.layout.is_surround() && t.speaker.is_none() { surround_h } else { audio_h };
        out.push(Row { track: t.id, kind: TrackKind::Audio, y, h });
        y += h + 1.0;
    }
    out
}

pub fn content_height(rows: &[Row]) -> f32 {
    rows.last().map(|r| r.y + r.h + 40.0).unwrap_or(0.0)
}

/// Active drag on the timeline.
#[derive(Clone, Debug)]
pub enum Drag {
    Move { ids: Vec<ClipId>, anchor_x: f32, anchor_row: usize, delta: i64, row_delta: i32 },
    Trim { ids: Vec<ClipId>, start_edge: bool, edge: i64, delta: i64, anchor_x: f32 },
}

pub struct TimelineView {
    /// Pixels per frame.
    pub ppf: f32,
    pub scroll_x: f32,
    pub scroll_y: f32,
    pub drag: Option<Drag>,
    pub context_clip: Option<ClipId>,
    fitted: bool,
}

impl Default for TimelineView {
    fn default() -> Self {
        Self { ppf: 4.0, scroll_x: 0.0, scroll_y: 0.0, drag: None, context_clip: None, fitted: false }
    }
}

impl TimelineView {
    pub fn x(&self, frame: f64, left: f32) -> f32 {
        left + frame as f32 * self.ppf - self.scroll_x
    }

    pub fn frame_at(&self, x: f32, left: f32) -> f64 {
        ((x - left + self.scroll_x) / self.ppf) as f64
    }

    pub fn zoom_by(&mut self, f: f32) {
        self.ppf = (self.ppf * f).clamp(0.02, 60.0);
    }

    pub fn fit(&mut self, tl: &Timeline, width: f32) {
        let d = tl.duration().max(tl.rate.nominal() * 10) as f32;
        self.ppf = ((width - 40.0) / d).clamp(0.02, 60.0);
        self.scroll_x = 0.0;
    }

    pub fn auto_fit(&mut self, tl: &Timeline, width: f32) {
        if !self.fitted && tl.duration() > 0 && width > 100.0 {
            self.fit(tl, width);
            self.fitted = true;
        }
    }

    pub fn follow_playhead(&mut self, ph: i64, playing: bool, width: f32) {
        let x = ph as f32 * self.ppf - self.scroll_x;
        if playing && (x > width - 30.0 || x < 0.0) {
            self.scroll_x = (ph as f32 * self.ppf - width * 0.1).max(0.0);
        }
    }

    pub fn handle_scroll(&mut self, ui: &Ui, g: &Geometry, rows: &[Row]) {
        let area = g.tracks.union(g.ruler).union(g.headers);
        let Some(pos) = ui.input(|i| i.pointer.hover_pos()).filter(|p| area.contains(*p)) else { return };
        let (scroll, zoom, mods) = ui.input(|i| (i.smooth_scroll_delta, i.zoom_delta(), i.modifiers));
        self.scroll_by(pos, scroll, zoom, mods.command, mods.shift, g, rows);
    }

    /// Wheel input over the timeline at `pos`: zoom (`zoom` factor, or
    /// command + vertical scroll), horizontal scroll (shift or sideways
    /// wheel) or vertical scroll. `scroll` is positive when content moves
    /// down / right.
    #[allow(clippy::too_many_arguments)]
    pub fn scroll_by(&mut self, pos: Pos2, scroll: Vec2, zoom: f32, command: bool, shift: bool, g: &Geometry, rows: &[Row]) {
        if zoom != 1.0 || (command && scroll.y != 0.0) {
            let f = if zoom != 1.0 { zoom } else { (scroll.y * 0.004).exp() };
            let anchor = self.frame_at(pos.x, g.tracks.left());
            self.zoom_by(f);
            self.scroll_x = (anchor as f32 * self.ppf - (pos.x - g.tracks.left())).max(0.0);
        } else if shift || scroll.x.abs() > scroll.y.abs() {
            let d = if scroll.x != 0.0 { scroll.x } else { scroll.y };
            self.scroll_x = (self.scroll_x - d).max(0.0);
        } else if scroll.y != 0.0 {
            let max = (content_height(rows) - g.tracks.height()).max(0.0);
            self.scroll_y = (self.scroll_y - scroll.y).clamp(0.0, max);
        }
    }

    /// Scrollbar thumb and the scrollable width in pixels.
    pub fn scroll_thumb(&self, tl: &Timeline, g: &Geometry) -> (Rect, f32) {
        let total = (tl.duration() as f32 * self.ppf + g.tracks.width() * 0.5).max(g.tracks.width());
        let frac = (g.tracks.width() / total).min(1.0);
        let w = (g.scrollbar.width() * frac).max(30.0);
        let x = g.scrollbar.left() + (self.scroll_x / total) * g.scrollbar.width();
        (Rect::from_min_size(Pos2::new(x, g.scrollbar.top() + 2.0), Vec2::new(w, g.scrollbar.height() - 4.0)), total)
    }
}

pub fn scrollbar(e: &mut Editor, ui: &mut Ui, g: &Geometry) {
    let p = ui.painter();
    p.rect_filled(g.scrollbar, CornerRadius::ZERO, theme::BG);
    let (thumb, total) = e.tl_view.scroll_thumb(&e.project.timeline, g);
    let resp = ui.interact(g.scrollbar, ui.scope_id().with("tl-scroll"), Sense::drag());
    p.rect_filled(thumb, CornerRadius::same(3), if resp.dragged() { theme::TEXT_DIM } else { theme::BG_HOVER });
    if resp.dragged() {
        e.tl_view.scroll_x = (e.tl_view.scroll_x + resp.drag_delta().x * total / g.scrollbar.width()).max(0.0);
    }
}
