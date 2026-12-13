//! Source and program viewers with transport controls (GPUI version of
//! `crate::editor::viewer`). TODO(gpui-port): port.

use super::{placeholder, EditorView};
use gpui::{prelude::*, Context, Window};

/// Source and program viewer side by side (Edit page).
pub fn show_dual(_v: &mut EditorView, _window: &mut Window, _cx: &mut Context<EditorView>) -> impl IntoElement {
    placeholder("Viewers")
}

/// One viewer: the source viewer (`source`) or the program viewer.
pub fn show_single(_v: &mut EditorView, _window: &mut Window, _cx: &mut Context<EditorView>, source: bool) -> impl IntoElement {
    placeholder(if source { "Source Viewer" } else { "Program Viewer" })
}
