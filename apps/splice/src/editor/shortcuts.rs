use super::{Editor, Tool};
use egui::{Key, Modifiers};

/// What a keyboard shortcut does; both frontends map their keys to these.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Shortcut {
    PlayPause,
    Stop,
    ShuttleForward,
    ShuttleBackward,
    FrameBack,
    FrameForward,
    SecondBack,
    SecondForward,
    PreviousCut,
    NextCut,
    Start,
    End,
    SelectTool,
    BladeTool,
    ToggleSnapping,
    ToggleMarker,
    Split,
    RippleDelete,
    Delete,
    Redo,
    Undo,
    SaveAs,
    Save,
    Import,
    SelectAll,
    ClearSelection,
    MarkIn,
    MarkOut,
    Insert,
    Append,
    ZoomIn,
    ZoomOut,
}

/// Industry-standard NLE shortcuts.
pub fn handle(e: &mut Editor, ctx: &egui::Context) {
    if ctx.egui_wants_keyboard_input() {
        return;
    }
    let pressed = |k: Key, m: Modifiers| ctx.input_mut(|i| i.consume_key(m, k));
    let none = Modifiers::NONE;
    let cmd = Modifiers::COMMAND;
    let shift = Modifiers::SHIFT;
    use Shortcut as S;
    if pressed(Key::Space, none) {
        e.run_shortcut(S::PlayPause);
    }
    if pressed(Key::K, none) {
        e.run_shortcut(S::Stop);
    }
    if pressed(Key::L, none) {
        e.run_shortcut(S::ShuttleForward);
    }
    if pressed(Key::J, none) {
        e.run_shortcut(S::ShuttleBackward);
    }
    // Shift first: `consume_key` ignores an extra Shift, so the plain arrow
    // checks would also take Shift+Arrow.
    if pressed(Key::ArrowLeft, shift) {
        e.run_shortcut(S::SecondBack);
    }
    if pressed(Key::ArrowRight, shift) {
        e.run_shortcut(S::SecondForward);
    }
    if pressed(Key::ArrowLeft, none) {
        e.run_shortcut(S::FrameBack);
    }
    if pressed(Key::ArrowRight, none) {
        e.run_shortcut(S::FrameForward);
    }
    if pressed(Key::ArrowUp, none) {
        e.run_shortcut(S::PreviousCut);
    }
    if pressed(Key::ArrowDown, none) {
        e.run_shortcut(S::NextCut);
    }
    if pressed(Key::Home, none) {
        e.run_shortcut(S::Start);
    }
    if pressed(Key::End, none) {
        e.run_shortcut(S::End);
    }
    if pressed(Key::A, none) {
        e.run_shortcut(S::SelectTool);
    }
    if pressed(Key::B, none) {
        e.run_shortcut(S::BladeTool);
    }
    if pressed(Key::N, none) {
        e.run_shortcut(S::ToggleSnapping);
    }
    if pressed(Key::M, none) {
        e.run_shortcut(S::ToggleMarker);
    }
    if pressed(Key::B, cmd) || pressed(Key::Backslash, cmd) {
        e.run_shortcut(S::Split);
    }
    if pressed(Key::Delete, shift) || pressed(Key::Backspace, shift) {
        e.run_shortcut(S::RippleDelete);
    }
    if pressed(Key::Delete, none) || pressed(Key::Backspace, none) {
        e.run_shortcut(S::Delete);
    }
    if pressed(Key::Z, cmd | shift) || pressed(Key::Y, cmd) {
        e.run_shortcut(S::Redo);
    }
    if pressed(Key::Z, cmd) {
        e.run_shortcut(S::Undo);
    }
    if pressed(Key::S, cmd | shift) {
        e.run_shortcut(S::SaveAs);
    } else if pressed(Key::S, cmd) {
        e.run_shortcut(S::Save);
    }
    if pressed(Key::I, cmd) {
        e.run_shortcut(S::Import);
    }
    if pressed(Key::A, cmd) {
        e.run_shortcut(S::SelectAll);
    }
    if pressed(Key::Escape, none) {
        e.run_shortcut(S::ClearSelection);
    }
    if pressed(Key::I, none) {
        e.run_shortcut(S::MarkIn);
    }
    if pressed(Key::O, none) {
        e.run_shortcut(S::MarkOut);
    }
    if pressed(Key::F9, none) {
        e.run_shortcut(S::Insert);
    }
    if pressed(Key::F12, none) || pressed(Key::E, shift) {
        e.run_shortcut(S::Append);
    }
    if pressed(Key::Equals, cmd) || pressed(Key::Plus, cmd) {
        e.run_shortcut(S::ZoomIn);
    }
    if pressed(Key::Minus, cmd) {
        e.run_shortcut(S::ZoomOut);
    }
}

impl Editor {
    /// Runs the command of a keyboard shortcut.
    pub fn run_shortcut(&mut self, s: Shortcut) {
        let e = self;
        match s {
            Shortcut::PlayPause => e.engine.toggle(),
            Shortcut::Stop => e.engine.pause(),
            Shortcut::ShuttleForward => {
                let s = e.engine.speed();
                e.engine.shuttle(if e.engine.is_playing() && s > 0 { (s * 2).min(16) } else { 1 });
            }
            Shortcut::ShuttleBackward => {
                let s = e.engine.speed();
                e.engine.shuttle(if e.engine.is_playing() && s < 0 { (s * 2).max(-16) } else { -1 });
            }
            Shortcut::FrameBack => {
                e.engine.pause();
                e.engine.seek(e.playhead() - 1);
            }
            Shortcut::FrameForward => {
                e.engine.pause();
                e.engine.seek(e.playhead() + 1);
            }
            Shortcut::SecondBack => e.engine.seek(e.playhead() - e.project.timeline.rate.nominal()),
            Shortcut::SecondForward => e.engine.seek(e.playhead() + e.project.timeline.rate.nominal()),
            Shortcut::PreviousCut => {
                let pts = e.project.timeline.snap_points(&[]);
                let ph = e.playhead();
                if let Some(p) = pts.iter().rev().find(|p| **p < ph) {
                    e.engine.seek(*p);
                }
            }
            Shortcut::NextCut => {
                let pts = e.project.timeline.snap_points(&[]);
                let ph = e.playhead();
                if let Some(p) = pts.iter().find(|p| **p > ph) {
                    e.engine.seek(*p);
                }
            }
            Shortcut::Start => e.engine.seek(0),
            Shortcut::End => e.engine.seek(e.project.timeline.duration()),
            Shortcut::SelectTool => e.tool = Tool::Select,
            Shortcut::BladeTool => e.tool = Tool::Blade,
            Shortcut::ToggleSnapping => e.prefs.snapping = !e.prefs.snapping,
            Shortcut::ToggleMarker => {
                let at = e.playhead();
                e.edit("Marker", |tl| tl.toggle_marker(at));
            }
            Shortcut::Split => e.split_at_playhead(),
            Shortcut::RippleDelete => e.delete_selection(true),
            Shortcut::Delete => e.delete_selection(false),
            Shortcut::Redo => e.redo(),
            Shortcut::Undo => e.undo(),
            Shortcut::SaveAs => e.save(true),
            Shortcut::Save => e.save(false),
            Shortcut::Import => e.import_dialog(),
            Shortcut::SelectAll => e.selection = e.project.timeline.clips.iter().map(|c| c.id).collect(),
            Shortcut::ClearSelection => e.selection.clear(),
            Shortcut::MarkIn => e.source.mark_in = Some(e.source.frame),
            Shortcut::MarkOut => e.source.mark_out = Some(e.source.frame),
            Shortcut::Insert => {
                if let Some(m) = e.source.media {
                    let range = super::viewer::source_range(e);
                    let ph = e.playhead();
                    e.insert_media(m, None, ph, range);
                }
            }
            Shortcut::Append => {
                if let Some(m) = e.source.media {
                    let range = super::viewer::source_range(e);
                    e.append_media(m, range);
                }
            }
            Shortcut::ZoomIn => e.tl_view.zoom_by(1.25),
            Shortcut::ZoomOut => e.tl_view.zoom_by(0.8),
        }
    }
}
