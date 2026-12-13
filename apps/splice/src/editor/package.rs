//! "Save Project with Media": copies every media file into a new project
//! folder (`<Name>/Media/…` + `<Name>.splice`) on a worker thread, so the
//! folder can be opened on another computer.

use super::Editor;
use splice_core::package::{self, CopyItem};
use splice_ui::{fonts, theme};
use std::io::{Read, Write};
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, AtomicU64, Ordering};
use std::sync::Arc;
use std::thread::JoinHandle;

pub struct PackageJob {
    folder: PathBuf,
    items: Vec<CopyItem>,
    missing: usize,
    total: u64,
    done: Arc<AtomicU64>,
    cancel: Arc<AtomicBool>,
    worker: Option<JoinHandle<std::io::Result<()>>>,
}

/// What the "Saving project with media" window shows.
pub struct PackageProgress {
    /// "Copying N files to <folder>".
    pub text: String,
    /// 0..=1.
    pub frac: f32,
}

impl Editor {
    pub fn save_with_media(&mut self) {
        let parent = rfd::FileDialog::new().set_title("Choose where to create the project folder").set_directory(crate::settings::documents_dir()).pick_folder();
        let Some(parent) = parent else { return };
        let folder = package::new_folder(&parent, &self.project.name);
        let (items, missing) = package::plan(&self.project, &folder);
        let total = items.iter().map(|i| i.bytes).sum();
        let done = Arc::new(AtomicU64::new(0));
        let cancel = Arc::new(AtomicBool::new(false));
        let worker = {
            let (items, done, cancel) = (items.clone(), done.clone(), cancel.clone());
            std::thread::spawn(move || copy_all(&items, &done, &cancel))
        };
        self.package = Some(PackageJob { folder, items, missing: missing.len(), total, done, cancel, worker: Some(worker) });
    }

    /// Finishes the job when the copy thread is done; otherwise returns
    /// what the progress window shows (`None` when nothing is copying).
    pub fn package_progress(&mut self) -> Option<PackageProgress> {
        let job = self.package.as_mut()?;
        if job.worker.as_ref().is_some_and(|w| w.is_finished()) {
            let result = job.worker.take().map(|w| w.join().unwrap_or_else(|_| Err(std::io::Error::other("copy thread panicked"))));
            let job = self.package.take().unwrap();
            self.finish_package(job, result.unwrap_or(Ok(())));
            return None;
        }
        let frac = if job.total == 0 { 1.0 } else { job.done.load(Ordering::Relaxed) as f32 / job.total as f32 };
        let text = format!("Copying {} files to {}", job.items.len(), super::elide(&job.folder.display().to_string(), 44));
        Some(PackageProgress { text, frac })
    }

    /// "Cancel" in the progress window.
    pub fn cancel_package(&self) {
        if let Some(job) = &self.package {
            job.cancel.store(true, Ordering::Relaxed);
        }
    }

    /// Progress window; finishes the job when the copy thread is done.
    pub fn package_ui(&mut self, ctx: &egui::Context) {
        let Some(progress) = self.package_progress() else { return };
        let mut cancel = false;
        egui::Modal::new(egui::Id::unique("package-modal")).show(ctx, |ui| {
            ui.set_width(420.0);
            ui.label(egui::RichText::new("Saving project with media").font(fonts::semibold(15.0)).color(theme::TEXT));
            ui.add_space(4.0);
            ui.label(egui::RichText::new(&progress.text).color(theme::TEXT_DIM));
            ui.add_space(10.0);
            ui.add(egui::ProgressBar::new(progress.frac).show_percentage().fill(theme::ACCENT));
            ui.add_space(10.0);
            ui.with_layout(egui::Layout::right_to_left(egui::Align::Center), |ui| {
                if ui.button("Cancel").clicked() {
                    cancel = true;
                }
            });
        });
        if cancel {
            self.cancel_package();
        }
        ctx.request_repaint_after(std::time::Duration::from_millis(100));
    }

    fn finish_package(&mut self, job: PackageJob, result: std::io::Result<()>) {
        if job.cancel.load(Ordering::Relaxed) {
            let _ = std::fs::remove_dir_all(&job.folder);
            self.toast("Cancelled, nothing was saved");
            return;
        }
        if let Err(e) = result {
            rfd::MessageDialog::new().set_title("Splice").set_description(format!("Could not copy the media:\n{e}")).show();
            return;
        }
        // The project now points at the copies.
        for m in &mut self.project.media {
            if let Some(item) = job.items.iter().find(|i| i.from == m.path) {
                m.path = item.to.clone();
            }
        }
        let file = job.folder.join(format!("{}.{}", folder_name(&job.folder), splice_core::project::PROJECT_EXTENSION));
        self.write_project(file);
        if job.missing > 0 {
            self.toast(format!("Saved, but {} missing file(s) could not be copied", job.missing));
        }
    }
}

fn folder_name(dir: &Path) -> String {
    dir.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| "Project".into())
}

fn copy_all(items: &[CopyItem], done: &AtomicU64, cancel: &AtomicBool) -> std::io::Result<()> {
    let mut buf = vec![0u8; 1 << 20];
    for item in items {
        if let Some(dir) = item.to.parent() {
            std::fs::create_dir_all(dir)?;
        }
        let mut src = std::fs::File::open(&item.from)?;
        let mut dst = std::fs::File::create(&item.to)?;
        loop {
            if cancel.load(Ordering::Relaxed) {
                return Ok(());
            }
            let n = src.read(&mut buf)?;
            if n == 0 {
                break;
            }
            dst.write_all(&buf[..n])?;
            done.fetch_add(n as u64, Ordering::Relaxed);
        }
    }
    Ok(())
}
