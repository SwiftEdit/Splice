use crate::Timeline;

/// Snapshot based undo/redo. Timelines are small (no pixels), so storing
/// full copies is simple and fast.
#[derive(Default)]
pub struct History {
    undo: Vec<(String, Timeline)>,
    redo: Vec<(String, Timeline)>,
}

const LIMIT: usize = 300;

impl History {
    /// Records the state *before* an edit.
    pub fn record(&mut self, label: impl Into<String>, before: Timeline) {
        self.undo.push((label.into(), before));
        if self.undo.len() > LIMIT {
            self.undo.remove(0);
        }
        self.redo.clear();
    }

    pub fn undo(&mut self, current: Timeline) -> Option<(String, Timeline)> {
        let (label, prev) = self.undo.pop()?;
        self.redo.push((label.clone(), current));
        Some((label, prev))
    }

    pub fn redo(&mut self, current: Timeline) -> Option<(String, Timeline)> {
        let (label, next) = self.redo.pop()?;
        self.undo.push((label.clone(), current));
        Some((label, next))
    }

    pub fn can_undo(&self) -> bool {
        !self.undo.is_empty()
    }

    pub fn can_redo(&self) -> bool {
        !self.redo.is_empty()
    }
}
