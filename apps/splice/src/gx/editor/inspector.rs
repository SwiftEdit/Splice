//! Inspector: video / audio / file tabs (GPUI version of
//! `crate::editor::inspector`). TODO(gpui-port): port.

use super::{placeholder, EditorView};
use gpui::{prelude::*, Context, Window};

/// Inspector of the selected clip (Edit page).
pub fn show(_v: &mut EditorView, _window: &mut Window, _cx: &mut Context<EditorView>) -> impl IntoElement {
    placeholder("Inspector")
}

/// Inspector of the selected media file (Media page).
pub fn show_media(_v: &mut EditorView, _window: &mut Window, _cx: &mut Context<EditorView>) -> impl IntoElement {
    placeholder("Inspector")
}
