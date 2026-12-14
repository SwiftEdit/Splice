//! The main editing window.

mod animate;
pub(crate) mod assets;
mod commands;
mod curve;
pub(crate) mod compositor;
mod deliver;
pub mod demo;
pub(crate) mod effects;
mod effects_apply;
pub(crate) mod effects_preview;
pub mod encoders;
pub(crate) mod fx_worker;
pub(crate) mod fx_preview;
pub(crate) mod inspector_fx;
pub mod export;
pub mod export_settings;
pub mod render;
mod generators;
mod inspector;
pub(crate) mod inspector_video;
pub(crate) mod media_pool;
mod mixer;
mod package;
mod folder;
pub(crate) mod builtin;
pub(crate) mod rename;
pub(crate) mod project_export;
mod project_export_view;
pub mod prefs;
mod pagebar;
mod shortcuts;
mod surround_pad;
pub(crate) mod timeline;
mod topbar;
pub(crate) mod viewer;

pub use media_pool::elide;
pub use pagebar::Page;
pub use shortcuts::Shortcut;

use crate::settings::AppSettings;
use egui::{Frame, Panel};
use splice_core::history::History;
use splice_core::{ClipId, MediaId, Project};
use splice_engine::Engine;
use splice_ui::theme;
use std::path::PathBuf;
use std::sync::Arc;
use std::time::Instant;

pub enum EditorRequest {
    CloseProject,
    Saved(String, PathBuf),
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Tool {
    Select,
    Blade,
}

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum InspectorTab {
    Video,
    Audio,
    File,
}

pub struct Panels {
    pub pool: bool,
    pub effects: bool,
    pub inspector: bool,
    pub mixer: bool,
}

/// Source viewer state (media pool preview).
#[derive(Default)]
pub struct SourceMonitor {
    pub media: Option<MediaId>,
    /// Position inside the source, in timeline frames.
    pub frame: i64,
    pub mark_in: Option<i64>,
    pub mark_out: Option<i64>,
}

pub struct Editor {
    pub project: Project,
    pub engine: Engine,
    pub history: History,
    pub assets: assets::Assets,
    pub selection: Vec<ClipId>,
    pub source: SourceMonitor,
    pub tl_view: timeline::TimelineView,
    pub tool: Tool,
    pub linked_selection: bool,
    pub page: Page,
    pub show: Panels,
    pub inspector_tab: InspectorTab,
    /// Open state of inspector sections by title (missing = open).
    inspector_sections: std::collections::HashMap<String, bool>,
    pub meters: mixer::MeterDisplay,
    pub layers: compositor::LayerTextures,
    /// Background effects for the viewer (started on first use).
    pub fx: Option<fx_worker::FxWorker>,
    pub thumbs: fx_preview::Thumbs,
    pub deliver: deliver::DeliverState,
    pub designer: crate::layouts::LayoutDesigner,
    pub pool: media_pool::PoolState,
    pub effects_category: usize,
    pub demo: Option<demo::DemoBuilder>,
    /// Generated media waiting to be placed once imported: (file, track, frame).
    pub pending_place: Vec<(PathBuf, Option<splice_core::TrackId>, i64)>,
    toast: Option<(String, Instant)>,
    request: Option<EditorRequest>,
    coalesce: Option<(String, Instant)>,
    pub dirty: bool,
    package: Option<package::PackageJob>,
    builtin_job: Option<builtin::BuiltinJob>,
    /// The open "Export Project" dialog and a running export.
    pub export_dialog: Option<project_export::ExportDialog>,
    export_job: Option<project_export::ExportJob>,
    pub settings_open: bool,
    /// Name being edited in place: what, the text, and whether the field
    /// still has to take the focus (egui).
    pub(crate) renaming: Option<(rename::Rename, String, bool)>,
    pub settings_page: usize,
    /// User preferences; the app saves them when they change.
    pub prefs: crate::prefs::Prefs,
    last_autosave: Instant,
    /// `project.lock` of the open project folder.
    lock: Option<splice_core::format::lock::LockGuard>,
}

impl Editor {
    pub fn new(project: Project, settings: &AppSettings, demo_dir: Option<PathBuf>) -> Self {
        let engine = Engine::new(project.timeline.clone(), settings.prefs.engine());
        engine.set_scrub_audio(settings.prefs.scrub_audio);
        encoders::warm_up();
        let mut editor = Self {
            engine,
            history: History::default(),
            assets: assets::Assets::new(),
            selection: Vec::new(),
            source: SourceMonitor::default(),
            tl_view: timeline::TimelineView::default(),
            tool: Tool::Select,
            linked_selection: true,
            page: Page::Edit,
            show: Panels { pool: true, effects: true, inspector: true, mixer: true },
            inspector_tab: InspectorTab::Video,
            inspector_sections: Default::default(),
            meters: mixer::MeterDisplay::default(),
            layers: compositor::LayerTextures::default(),
            fx: None,
            thumbs: Default::default(),
            deliver: deliver::DeliverState::new(&project),
            designer: Default::default(),
            pool: media_pool::PoolState::default(),
            effects_category: 0,
            demo: None,
            pending_place: Vec::new(),
            toast: None,
            request: None,
            coalesce: None,
            dirty: false,
            package: None,
            builtin_job: None,
            renaming: None,
            export_dialog: None,
            export_job: None,
            settings_open: false,
            settings_page: 0,
            prefs: settings.prefs.clone(),
            last_autosave: Instant::now(),
            lock: None,
            project,
        };
        // Opened from a recovery copy: those changes are not saved yet.
        editor.dirty = editor.project.path.as_deref().is_some_and(|f| splice_core::format::backups::newer_than_saved(f).is_some());
        editor.claim_folder();
        for info in editor.project.media.clone() {
            editor.engine.add_media(info.clone(), None);
            editor.assets.prepare(info);
        }
        editor.engine.set_timeline(Arc::new(editor.project.timeline.clone()));
        if let Some(dir) = demo_dir {
            editor.demo = Some(demo::DemoBuilder::start(&mut editor, dir));
        }
        editor
    }

    pub fn take_request(&mut self) -> Option<EditorRequest> {
        self.request.take()
    }

    /// Whether the inspector section `title` is open (sections start open).
    pub fn section_open(&self, title: &str) -> bool {
        self.inspector_sections.get(title).copied().unwrap_or(true)
    }

    /// Opens or closes the inspector section `title`.
    pub fn set_section_open(&mut self, title: &str, open: bool) {
        self.inspector_sections.insert(title.to_string(), open);
    }

    pub fn toast(&mut self, msg: impl Into<String>) {
        self.toast = Some((msg.into(), Instant::now()));
    }

    /// Per-frame work that does not draw anything (both frontends):
    /// background imports, the demo builder, meters. `egui` is the egui
    /// context when egui draws the window.
    pub fn tick(&mut self, egui: Option<&egui::Context>) {
        let new_media = self.assets.poll(egui, &mut self.project, &self.engine);
        self.place_pending(&new_media);
        self.poll_builtins();
        self.claim_folder();
        if let Some(mut d) = self.demo.take() {
            d.tick(self);
            self.demo = Some(d);
        }
        self.meters.update(&self.engine);
    }

    /// Something is moving (playback, scrubbing, imports, demo build): draw
    /// every frame.
    pub fn animating(&self) -> bool {
        self.engine.is_playing() || self.engine.is_scrubbing() || self.assets.busy() || self.builtins_pending() || self.demo.as_ref().is_some_and(|d| !d.assembled)
    }

    /// Imports dropped files into the Master bin.
    pub fn import_dropped(&mut self, files: Vec<PathBuf>) {
        if !files.is_empty() {
            let n = files.len();
            for f in files {
                self.assets.import_file(f, "Master");
            }
            self.toast(format!("Importing {n} file(s)…"));
        }
    }

    /// Current toast message and its opacity (fades out after 3 s).
    pub fn toast_state(&mut self) -> Option<(String, f32)> {
        let (msg, at) = self.toast.as_ref()?;
        let age = at.elapsed().as_secs_f32();
        if age > 3.0 {
            self.toast = None;
            return None;
        }
        Some((msg.clone(), (3.0 - age).clamp(0.0, 1.0)))
    }

    pub fn ui(&mut self, ui: &mut egui::Ui) {
        let ctx = ui.ctx().clone();
        self.tick(Some(&ctx));
        shortcuts::handle(self, &ctx);
        self.handle_dropped_files(&ctx);

        Panel::top("topbar").exact_size(topbar::HEIGHT).frame(Frame::NONE.fill(theme::BG)).show(ui, |ui| topbar::show(self, ui));
        Panel::bottom("pagebar").exact_size(40.0).frame(Frame::NONE.fill(theme::BG)).show(ui, |ui| pagebar::show(self, ui));
        match self.page {
            Page::Edit => self.edit_page(ui),
            Page::Media => self.media_page(ui),
            Page::Audio => self.audio_page(ui),
            Page::Deliver => deliver::page(self, ui),
        }
        if let Some((target, layout)) = self.designer.show(&ctx) {
            self.apply_layout(target, layout);
        }
        self.package_ui(&ctx);
        self.export_dialog_ui(&ctx);
        self.settings_ui(&ctx);
        self.paint_toast(&ctx);
        self.autosave();
        splice_ui::window::resize_borders(ui);
        if self.engine.is_scrubbing() && !ctx.input(|i| i.pointer.any_down()) {
            self.engine.end_scrub();
        }
        if self.animating() {
            ctx.request_repaint();
        } else {
            ctx.request_repaint_after(std::time::Duration::from_millis(120));
        }
    }

    fn edit_page(&mut self, ui: &mut egui::Ui) {
        let h = ui.available_height();
        Panel::top("upper").resizable(true).default_size(h * 0.47).min_size(240.0).frame(Frame::NONE.fill(theme::LINE)).show(ui, |ui| {
            if self.show.pool {
                Panel::left("pool").resizable(true).default_size(430.0).min_size(260.0).frame(panel_frame()).show(ui, |ui| media_pool::show(self, ui));
            }
            if self.show.inspector {
                Panel::right("inspector").resizable(true).default_size(350.0).min_size(280.0).frame(panel_frame()).show(ui, |ui| inspector::show(self, ui));
            }
            egui::CentralPanel::default().frame(panel_frame()).show(ui, |ui| viewer::show_dual(self, ui));
        });
        egui::CentralPanel::default().frame(Frame::NONE.fill(theme::LINE)).show(ui, |ui| {
            if self.show.effects {
                Panel::left("effects").resizable(true).default_size(430.0).min_size(220.0).frame(panel_frame()).show(ui, |ui| effects::show(self, ui));
            }
            if self.show.mixer {
                Panel::right("mixer").resizable(true).default_size(350.0).min_size(200.0).frame(panel_frame()).show(ui, |ui| mixer::show(self, ui, false));
            }
            egui::CentralPanel::default().frame(panel_frame()).show(ui, |ui| timeline::show(self, ui));
        });
    }

    fn media_page(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().frame(Frame::NONE.fill(theme::LINE)).show(ui, |ui| {
            Panel::right("media-inspector").resizable(true).default_size(380.0).frame(panel_frame()).show(ui, |ui| inspector::show_media(self, ui));
            Panel::top("media-viewer").resizable(true).default_size(ui.available_height() * 0.5).frame(panel_frame()).show(ui, |ui| {
                viewer::show_single(self, ui, true)
            });
            egui::CentralPanel::default().frame(panel_frame()).show(ui, |ui| media_pool::show(self, ui));
        });
    }

    fn audio_page(&mut self, ui: &mut egui::Ui) {
        egui::CentralPanel::default().frame(Frame::NONE.fill(theme::LINE)).show(ui, |ui| {
            Panel::right("audio-mixer").resizable(true).default_size(620.0).min_size(300.0).frame(panel_frame()).show(ui, |ui| mixer::show(self, ui, true));
            Panel::top("audio-viewer").resizable(true).default_size(250.0).frame(panel_frame()).show(ui, |ui| viewer::show_single(self, ui, false));
            egui::CentralPanel::default().frame(panel_frame()).show(ui, |ui| timeline::show(self, ui));
        });
    }

    fn place_pending(&mut self, new_media: &[MediaId]) {
        for id in new_media {
            let Some(path) = self.project.media(*id).map(|m| m.path.clone()) else { continue };
            if let Some(i) = self.pending_place.iter().position(|(p, _, _)| *p == path) {
                let (_, track, frame) = self.pending_place.remove(i);
                self.insert_media(*id, track, frame, None);
            }
        }
    }

    fn handle_dropped_files(&mut self, ctx: &egui::Context) {
        let files: Vec<PathBuf> = ctx.input(|i| i.raw.dropped_files.iter().map(|f| f.path().to_path_buf()).filter(|p| !p.as_os_str().is_empty()).collect());
        self.import_dropped(files);
    }

    fn paint_toast(&mut self, ctx: &egui::Context) {
        let Some((msg, alpha)) = self.toast_state() else { return };
        egui::Area::new(egui::Id::unique("toast")).anchor(egui::Align2::CENTER_BOTTOM, egui::vec2(0.0, -56.0)).show(ctx, |ui| {
            Frame::popup(ui.style()).fill(theme::BG_HEADER.gamma_multiply(alpha)).show(ui, |ui| {
                ui.label(egui::RichText::new(msg).color(theme::TEXT.gamma_multiply(alpha)));
            });
        });
        ctx.request_repaint();
    }

    // ---- autopilot hooks (documentation screenshots) ----

    pub fn demo_ready(&self) -> bool {
        self.demo.as_ref().is_some_and(|d| d.assembled)
    }

    pub fn autopilot_prepare_edit(&mut self) {
        demo::prepare_screenshot(self);
    }

    pub fn autopilot_select_surround(&mut self) {
        demo::select_surround(self);
    }
}

pub fn panel_frame() -> Frame {
    Frame::NONE.fill(theme::BG_PANEL).outer_margin(egui::Margin::same(1))
}
