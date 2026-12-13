//! Media pool: bins, search, thumbnails (GPUI version of
//! `crate::editor::media_pool`). TODO(gpui-port): port.

use super::{placeholder, EditorView};
use gpui::{prelude::*, Context, Window};

pub fn show(_v: &mut EditorView, _window: &mut Window, _cx: &mut Context<EditorView>) -> impl IntoElement {
    placeholder("Media Pool")
}
