//! "Export Project…": packs the project, its library and (by default) its
//! media into one `.spliceproj2` file on a worker thread, to move or
//! archive the project. Opening that file unpacks it into a new folder.

use super::Editor;
use splice_core::format::export::{self, Options, EXTENSION};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, AtomicU32, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

/// The "Export Project" dialog.
pub struct ExportDialog {
    /// Media files outside the project folder.
    pub linked: usize,
    pub options: Options,
}

pub struct ExportJob {
    dest: PathBuf,
    /// Progress in 1/10000.
    done: Arc<AtomicU32>,
    pub(super) cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<Result<Vec<PathBuf>, splice_core::format::Error>>>,
}

impl ExportDialog {
    /// The dialog's texts: intro, option label (None: nothing to choose),
    /// option hint.
    pub fn texts(&self, name: &str) -> (String, Option<String>, &'static str) {
        let intro = format!("Packs “{name}” into one .{EXTENSION} file, to move it to another computer or archive it.");
        let option = (self.linked > 0).then(|| format!("Include linked media ({} {})", self.linked, if self.linked == 1 { "file" } else { "files" }));
        let hint = if self.linked > 0 { "Copies media from outside the project folder into the file. Without it, the project needs the original files." } else { "All media is inside the project folder and is included." };
        (intro, option, hint)
    }
}

impl Editor {
    /// Opens the "Export Project" dialog.
    pub fn export_project_dialog(&mut self) {
        self.export_dialog = Some(ExportDialog { linked: export::linked_count(&self.project), options: Options::default() });
    }

    /// "Export…" in the dialog: asks where, then writes on a worker thread.
    pub fn start_project_export(&mut self) {
        let Some(dialog) = self.export_dialog.take() else { return };
        let dest = rfd::FileDialog::new()
            .set_directory(crate::settings::documents_dir())
            .set_file_name(format!("{}.{EXTENSION}", self.project.name))
            .add_filter("Exported Splice Project", &[EXTENSION])
            .save_file();
        let Some(dest) = dest else { return };
        let export = match export::prepare(&self.project, dialog.options) {
            Ok(e) => e,
            Err(e) => return self.toast(format!("Export failed: {e}")),
        };
        let done = Arc::new(AtomicU32::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let worker = {
            let (dest, done, cancel) = (dest.clone(), done.clone(), cancel.clone());
            std::thread::spawn(move || export.write(&dest, &|f| done.store((f * 10_000.0) as u32, Ordering::Relaxed), &|| cancel.load(Ordering::Relaxed)))
        };
        self.export_job = Some(ExportJob { dest, done, cancel, worker: Some(worker) });
    }

    /// Progress of a running export (0..=1, text); finishes it when done.
    pub(super) fn export_progress(&mut self) -> Option<(f32, String)> {
        let job = self.export_job.as_mut()?;
        if job.worker.as_ref().is_some_and(|w| w.is_finished()) {
            let result = job.worker.take().map(|w| w.join());
            let job = self.export_job.take()?;
            let name = job.dest.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            match result {
                _ if job.cancel.load(Ordering::Relaxed) => self.toast("Cancelled, nothing was exported"),
                Some(Ok(Ok(missing))) if missing.is_empty() => self.toast(format!("Exported {name}")),
                Some(Ok(Ok(missing))) => self.toast(format!("Exported {name}, but {} missing file(s) were left out", missing.len())),
                Some(Ok(Err(e))) => self.toast(format!("Export failed: {e}")),
                _ => self.toast("Export failed"),
            }
            return None;
        }
        let frac = job.done.load(Ordering::Relaxed) as f32 / 10_000.0;
        Some((frac, format!("Writing {}", super::elide(&job.dest.display().to_string(), 44))))
    }
}
