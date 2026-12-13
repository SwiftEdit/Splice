//! The timeline panel (GPUI version of `crate::editor::timeline`).
//! TODO(gpui-port): port.

use super::{placeholder, EditorView};
use gpui::{prelude::*, Context, Window};

pub fn show(_v: &mut EditorView, _window: &mut Window, _cx: &mut Context<EditorView>) -> impl IntoElement {
    placeholder("Timeline")
}
