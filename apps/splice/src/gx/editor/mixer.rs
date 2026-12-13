//! Audio mixer: channel strips, meters, master (GPUI version of
//! `crate::editor::mixer`). TODO(gpui-port): port.

use super::{placeholder, EditorView};
use gpui::{prelude::*, Context, Window};

/// `full`: the wide mixer of the Audio page.
pub fn show(_v: &mut EditorView, _window: &mut Window, _cx: &mut Context<EditorView>, _full: bool) -> impl IntoElement {
    placeholder("Mixer")
}
