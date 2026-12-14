//! Timeline markers: named points in time (M toggles one at the playhead).

use serde::{Deserialize, Serialize};

#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub struct Marker {
    /// Timeline frame.
    pub frame: i64,
    pub name: String,
}

impl crate::Timeline {
    /// Adds a marker at `frame`, or removes the one that is there.
    pub fn toggle_marker(&mut self, frame: i64) {
        if let Some(i) = self.markers.iter().position(|m| m.frame == frame) {
            self.markers.remove(i);
        } else {
            let name = format!("Marker {}", self.markers.len() + 1);
            let at = self.markers.partition_point(|m| m.frame < frame);
            self.markers.insert(at, Marker { frame, name });
        }
    }
}
