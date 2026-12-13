//! Windows and dialogs over the editor: Settings, Save with Media,
//! Speaker Layout designer (GPUI versions of `crate::editor::prefs`,
//! `crate::editor::package`, `crate::layouts::designer`).
//! TODO(gpui-port): port.

use super::EditorView;
use gpui::{AnyElement, Context, Window};

/// Everything shown on top of the editor this frame.
pub fn show(_v: &mut EditorView, _window: &mut Window, _cx: &mut Context<EditorView>) -> Vec<AnyElement> {
    Vec::new()
}
