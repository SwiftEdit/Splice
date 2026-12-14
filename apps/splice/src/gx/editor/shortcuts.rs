//! Keyboard shortcuts of the editor (GPUI version of
//! `crate::editor::shortcuts`): the same keys run the same
//! [`Shortcut`]s through `Editor::run_shortcut`.

use super::EditorView;
use crate::editor::Shortcut;
use gpui::{Context, KeyDownEvent, Window};

/// One binding: GPUI key names, Ctrl (Cmd on macOS), Shift.
struct Bind {
    keys: &'static [&'static str],
    cmd: bool,
    shift: bool,
    run: Shortcut,
}

const fn b(keys: &'static [&'static str], cmd: bool, shift: bool, run: Shortcut) -> Bind {
    Bind { keys, cmd, shift, run }
}

/// In the order egui checks them.
const BINDINGS: &[Bind] = &[
    b(&["space"], false, false, Shortcut::PlayPause),
    b(&["k"], false, false, Shortcut::Stop),
    b(&["l"], false, false, Shortcut::ShuttleForward),
    b(&["j"], false, false, Shortcut::ShuttleBackward),
    b(&["left"], false, false, Shortcut::FrameBack),
    b(&["right"], false, false, Shortcut::FrameForward),
    b(&["left"], false, true, Shortcut::SecondBack),
    b(&["right"], false, true, Shortcut::SecondForward),
    b(&["up"], false, false, Shortcut::PreviousCut),
    b(&["down"], false, false, Shortcut::NextCut),
    b(&["home"], false, false, Shortcut::Start),
    b(&["end"], false, false, Shortcut::End),
    b(&["a"], false, false, Shortcut::SelectTool),
    b(&["b"], false, false, Shortcut::BladeTool),
    b(&["n"], false, false, Shortcut::ToggleSnapping),
    b(&["m"], false, false, Shortcut::ToggleMarker),
    b(&["b", "\\"], true, false, Shortcut::Split),
    b(&["delete", "backspace"], false, true, Shortcut::RippleDelete),
    b(&["delete", "backspace"], false, false, Shortcut::Delete),
    b(&["z"], true, true, Shortcut::Redo),
    b(&["y"], true, false, Shortcut::Redo),
    b(&["z"], true, false, Shortcut::Undo),
    b(&["s"], true, true, Shortcut::SaveAs),
    b(&["s"], true, false, Shortcut::Save),
    b(&["i"], true, false, Shortcut::Import),
    b(&["a"], true, false, Shortcut::SelectAll),
    b(&["escape"], false, false, Shortcut::ClearSelection),
    b(&["i"], false, false, Shortcut::MarkIn),
    b(&["o"], false, false, Shortcut::MarkOut),
    b(&["f9"], false, false, Shortcut::Insert),
    b(&["f12"], false, false, Shortcut::Append),
    b(&["e"], false, true, Shortcut::Append),
    b(&["=", "+"], true, false, Shortcut::ZoomIn),
    b(&["-"], true, false, Shortcut::ZoomOut),
];

/// Handles a key press on the editor window. Returns `true` if it was used.
pub fn key_down(v: &mut EditorView, ev: &KeyDownEvent, window: &mut Window, cx: &mut Context<EditorView>) -> bool {
    // egui skips shortcuts while a text field has the keyboard; here the
    // focus is then on that field instead of the editor root.
    if window.focused(cx).is_some() && !v.focus.is_focused(window) {
        return false;
    }
    let k = &ev.keystroke;
    let m = k.modifiers;
    let cmd = if cfg!(target_os = "macos") { m.platform } else { m.control };
    let key = k.key.to_ascii_lowercase();
    let key_is = |b: &Bind| b.keys.contains(&key.as_str());
    // Exact Shift first (so Shift+Left is "one second back"), then like
    // egui's `consume_key`: Ctrl must match, extra Shift / Alt are ignored.
    let found = BINDINGS
        .iter()
        .find(|b| key_is(b) && b.cmd == cmd && b.shift == m.shift)
        .or_else(|| BINDINGS.iter().find(|b| key_is(b) && b.cmd == cmd && (!b.shift || m.shift)));
    match found {
        Some(b) => {
            v.e.run_shortcut(b.run);
            true
        }
        None => false,
    }
}
