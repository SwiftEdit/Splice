//! Renaming the timeline and the project by double-clicking their names
//! (egui; GPUI uses `splice_ui::gp::controls::editable_label`).

use super::Editor;
use egui::{Rect, Response, TextEdit, Ui};

#[derive(Clone, Copy, PartialEq, Eq, Debug)]
pub enum Rename {
    Timeline,
    Project,
}

impl Editor {
    /// Starts renaming `which` when `resp` was double-clicked.
    pub(crate) fn rename_on_double_click(&mut self, resp: &Response, which: Rename) {
        if resp.double_clicked() {
            let name = match which {
                Rename::Timeline => self.project.timeline.name.clone(),
                Rename::Project => self.project.name.clone(),
            };
            self.renaming = Some((which, name, true));
        }
    }

    /// Whether `which` is being renamed (its label is replaced by a field).
    pub(crate) fn is_renaming(&self, which: Rename) -> bool {
        self.renaming.as_ref().is_some_and(|r| r.0 == which)
    }

    /// The text field over `rect` while `which` is being renamed. Enter or
    /// a click elsewhere keeps the new name, Escape the old one.
    pub(crate) fn rename_field(&mut self, ui: &mut Ui, which: Rename, rect: Rect) {
        let Some((w, text, first)) = &mut self.renaming else { return };
        if *w != which {
            return;
        }
        let resp = ui.put(rect, TextEdit::singleline(text).desired_width(rect.width()));
        if *first {
            resp.request_focus();
            *first = false;
            return;
        }
        if resp.lost_focus() {
            let cancel = ui.input(|i| i.key_pressed(egui::Key::Escape));
            let (which, name, _) = self.renaming.take().unwrap();
            if !cancel {
                match which {
                    Rename::Timeline => self.rename_timeline(&name),
                    Rename::Project => self.rename_project(&name),
                }
            }
        }
    }
}
