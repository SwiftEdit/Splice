//! The open project folder: its lock, cache and recovery copies.

use super::Editor;
use splice_core::format::{self, backups, document, lock::LockGuard};
use splice_media::cache::Cache;

impl Editor {
    /// Takes `project.lock` and points the cache at `Cache/` whenever the
    /// project gets (or changes) its folder (first save, Save As).
    pub(super) fn claim_folder(&mut self) {
        let Some(folder) = self.project.path.clone() else { return };
        if self.lock.as_ref().is_some_and(|l| l.folder() == folder) {
            return;
        }
        for dir in [format::MEDIA_DIR, format::BACKUPS_DIR, format::CACHE_DIR] {
            let _ = std::fs::create_dir_all(folder.join(dir));
        }
        self.lock = LockGuard::acquire(&folder).map_err(|e| log::warn!("project.lock: {e}")).ok();
        self.assets.cache = Some(Cache::new(folder.join(format::CACHE_DIR)));
    }

    /// Writes the library and a recovery copy of the unsaved timeline.
    pub fn write_recovery_copy(&mut self) {
        let Some(folder) = self.project.path.clone() else { return };
        let result = document::write_library(&self.project, &folder).and_then(|_| document::snapshot(&self.project)).and_then(|text| backups::write(&folder, &text).map_err(format::Error::Io));
        if let Err(e) = result {
            log::warn!("recovery copy: {e}");
        }
    }
}

impl Drop for Editor {
    /// Closing normally: unsaved changes were not wanted, so their recovery
    /// copies go; the lock goes with `self.lock`.
    fn drop(&mut self) {
        if let Some(folder) = &self.project.path {
            backups::discard_unsaved(folder);
        }
    }
}
