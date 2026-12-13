//! Deliver page: export settings and render queue (GPUI version of
//! `crate::editor::deliver`). TODO(gpui-port): port.

use super::{placeholder, EditorView};
use gpui::{prelude::*, Context, Window};

pub fn page(_v: &mut EditorView, _window: &mut Window, _cx: &mut Context<EditorView>) -> impl IntoElement {
    placeholder("Deliver")
}
