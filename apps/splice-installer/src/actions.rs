//! What the buttons of the bottom bar say and do, shared by both frontends.

use crate::app::{Installer, Step};
use splice_ui::icons;

impl Installer {
    /// Text of the main (right-most) button.
    pub fn primary_label(&self) -> String {
        match self.step {
            Step::Installing if self.failed() => format!("{}  Retry", icons::ROTATE),
            Step::Welcome if self.is_update() => format!("{}  Update", icons::PACKAGE),
            Step::Components => format!("{}  Install", icons::PACKAGE),
            Step::Finished => format!("{}  Finish", icons::CHECK),
            _ => format!("Next  {}", icons::CHEVRON_RIGHT),
        }
    }

    pub fn primary_enabled(&self) -> bool {
        if self.failed() { !self.running } else { self.can_continue() }
    }

    /// Runs the main button: Retry, Finish (launches Splice if wanted) or
    /// Next. Returns `true` when the window should close.
    pub fn primary(&mut self) -> bool {
        if self.failed() {
            self.retry();
            false
        } else if self.step == Step::Finished {
            if self.choices.launch_after {
                self.launch();
            }
            true
        } else {
            self.next();
            false
        }
    }

    pub fn back_enabled(&self) -> bool {
        !matches!(self.step, Step::Welcome | Step::Installing | Step::Finished)
    }

    /// Cancel is hidden on the last page.
    pub fn cancel_shown(&self) -> bool {
        self.step != Step::Finished
    }

    /// Cancel is disabled while files are being copied.
    pub fn cancel_enabled(&self) -> bool {
        !(self.step == Step::Installing && !self.failed())
    }
}
