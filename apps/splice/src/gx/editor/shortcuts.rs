//! Keyboard shortcuts of the editor (GPUI version of
//! `crate::editor::shortcuts`). TODO(gpui-port): port.

use super::EditorView;
use gpui::{Context, KeyDownEvent, Window};

/// Handles a key press on the editor window. Returns `true` if it was used.
pub fn key_down(_v: &mut EditorView, _ev: &KeyDownEvent, _window: &mut Window, _cx: &mut Context<EditorView>) -> bool {
    false
}
