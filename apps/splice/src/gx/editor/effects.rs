//! Effects library: transitions, toolbox (GPUI version of
//! `crate::editor::effects`). TODO(gpui-port): port.

use super::{placeholder, EditorView};
use gpui::{prelude::*, Context, Window};

pub fn show(_v: &mut EditorView, _window: &mut Window, _cx: &mut Context<EditorView>) -> impl IntoElement {
    placeholder("Effects Library")
}
