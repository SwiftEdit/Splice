use super::{Editor, Tool};
use egui::{Key, Modifiers};

/// Industry-standard NLE shortcuts.
pub fn handle(e: &mut Editor, ctx: &egui::Context) {
    if ctx.egui_wants_keyboard_input() {
        return;
    }
    let pressed = |k: Key, m: Modifiers| ctx.input_mut(|i| i.consume_key(m, k));
    let none = Modifiers::NONE;
    let cmd = Modifiers::COMMAND;
    let shift = Modifiers::SHIFT;
    if pressed(Key::Space, none) {
        e.engine.toggle();
    }
    if pressed(Key::K, none) {
        e.engine.pause();
    }
    if pressed(Key::L, none) {
        let s = e.engine.speed();
        e.engine.shuttle(if e.engine.is_playing() && s > 0 { (s * 2).min(16) } else { 1 });
    }
    if pressed(Key::J, none) {
        let s = e.engine.speed();
        e.engine.shuttle(if e.engine.is_playing() && s < 0 { (s * 2).max(-16) } else { -1 });
    }
    if pressed(Key::ArrowLeft, none) {
        e.engine.pause();
        e.engine.seek(e.playhead() - 1);
    }
    if pressed(Key::ArrowRight, none) {
        e.engine.pause();
        e.engine.seek(e.playhead() + 1);
    }
    if pressed(Key::ArrowLeft, shift) {
        e.engine.seek(e.playhead() - e.project.timeline.rate.nominal());
    }
    if pressed(Key::ArrowRight, shift) {
        e.engine.seek(e.playhead() + e.project.timeline.rate.nominal());
    }
    if pressed(Key::ArrowUp, none) {
        let pts = e.project.timeline.snap_points(&[]);
        let ph = e.playhead();
        if let Some(p) = pts.iter().rev().find(|p| **p < ph) {
            e.engine.seek(*p);
        }
    }
    if pressed(Key::ArrowDown, none) {
        let pts = e.project.timeline.snap_points(&[]);
        let ph = e.playhead();
        if let Some(p) = pts.iter().find(|p| **p > ph) {
            e.engine.seek(*p);
        }
    }
    if pressed(Key::Home, none) {
        e.engine.seek(0);
    }
    if pressed(Key::End, none) {
        e.engine.seek(e.project.timeline.duration());
    }
    if pressed(Key::A, none) {
        e.tool = Tool::Select;
    }
    if pressed(Key::B, none) {
        e.tool = Tool::Blade;
    }
    if pressed(Key::N, none) {
        e.prefs.snapping = !e.prefs.snapping;
    }
    if pressed(Key::B, cmd) || pressed(Key::Backslash, cmd) {
        e.split_at_playhead();
    }
    if pressed(Key::Delete, shift) || pressed(Key::Backspace, shift) {
        e.delete_selection(true);
    }
    if pressed(Key::Delete, none) || pressed(Key::Backspace, none) {
        e.delete_selection(false);
    }
    if pressed(Key::Z, cmd | shift) || pressed(Key::Y, cmd) {
        e.redo();
    }
    if pressed(Key::Z, cmd) {
        e.undo();
    }
    if pressed(Key::S, cmd | shift) {
        e.save(true);
    } else if pressed(Key::S, cmd) {
        e.save(false);
    }
    if pressed(Key::I, cmd) {
        e.import_dialog();
    }
    if pressed(Key::A, cmd) {
        e.selection = e.project.timeline.clips.iter().map(|c| c.id).collect();
    }
    if pressed(Key::Escape, none) {
        e.selection.clear();
    }
    if pressed(Key::I, none) {
        e.source.mark_in = Some(e.source.frame);
    }
    if pressed(Key::O, none) {
        e.source.mark_out = Some(e.source.frame);
    }
    if pressed(Key::F9, none) {
        if let Some(m) = e.source.media {
            let range = super::viewer::source_range(e);
            let ph = e.playhead();
            e.insert_media(m, None, ph, range);
        }
    }
    if pressed(Key::F12, none) || pressed(Key::E, shift) {
        if let Some(m) = e.source.media {
            let range = super::viewer::source_range(e);
            e.append_media(m, range);
        }
    }
    if pressed(Key::Equals, cmd) || pressed(Key::Plus, cmd) {
        e.tl_view.zoom_by(1.25);
    }
    if pressed(Key::Minus, cmd) {
        e.tl_view.zoom_by(0.8);
    }
}
