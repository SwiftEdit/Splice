//! "Speaker Layout" dialog (GPUI version of `crate::layouts::designer`).

use crate::layouts::{LayoutDesigner, Target};
use gpui::{AnyElement, Window};
use splice_core::ChannelLayout;

/// A layout applied with "Apply", if any.
pub fn take_result(_d: &mut LayoutDesigner) -> Option<(Target, ChannelLayout)> {
    None
}

/// The dialog while it is open.
pub fn render<T: 'static>(_d: &mut LayoutDesigner, _window: &mut Window, _cx: &mut gpui::Context<T>) -> Option<AnyElement> {
    None
}
