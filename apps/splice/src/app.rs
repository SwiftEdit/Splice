use crate::autopilot::Autopilot;
use crate::editor::{Editor, EditorRequest};
use crate::settings::AppSettings;
use crate::splash::{BootReport, Splash};
use crate::welcome::{Welcome, WelcomeAction};
use egui::{ViewportCommand, Vec2};
use splice_core::{ChannelLayout, Project, Timeline, TrackKind};
use std::path::PathBuf;

pub enum Stage {
    Splash(Splash),
    Welcome(Welcome),
    Editor(Box<Editor>),
}

pub struct SpliceApp {
    pub stage: Stage,
    pub settings: AppSettings,
    boot: BootReport,
    autopilot: Option<Autopilot>,
    /// Preferences changed but not written yet (waits for the mouse release).
    prefs_dirty: bool,
}

impl SpliceApp {
    pub fn new(cc: &eframe::CreationContext<'_>) -> Self {
        splice_ui::setup(&cc.egui_ctx);
        Self { stage: Stage::Splash(Splash::new()), settings: AppSettings::load(), boot: BootReport::default(), autopilot: Autopilot::from_env(), prefs_dirty: false }
    }

    pub fn goto_welcome(&mut self, ctx: &egui::Context) {
        self.stage = Stage::Welcome(Welcome::new(demo_dir(), boot_info(&self.boot)));
        ctx.set_zoom_factor(1.0);
        resize_window(ctx, crate::welcome::SIZE.into(), false);
    }

    pub fn open_editor(&mut self, ctx: &egui::Context, project: Project, demo: Option<PathBuf>) {
        if let Some(path) = &project.path {
            self.settings.touch_recent(&project.name, path.clone());
        }
        let editor = Editor::new(project, &self.settings, demo);
        self.stage = Stage::Editor(Box::new(editor));
        let size = window_size_override();
        resize_window(ctx, size.unwrap_or(Vec2::new(1680.0, 980.0)), true);
        if size.is_none() && self.settings.prefs.open_maximized {
            ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
        }
        ctx.send_viewport_cmd(ViewportCommand::Title("Splice".into()));
    }

    fn handle_welcome(&mut self, ctx: &egui::Context, action: WelcomeAction) {
        match action {
            WelcomeAction::New(spec) => self.open_editor(ctx, project_from_spec(spec), None),
            WelcomeAction::Open(path) => self.open_path(ctx, path),
            WelcomeAction::OpenDialog => {
                if let Some(path) = pick_project_file() {
                    self.open_path(ctx, path);
                }
            }
            WelcomeAction::Demo(dir) => self.open_editor(ctx, demo_project(), Some(dir)),
        }
    }

    fn open_path(&mut self, ctx: &egui::Context, path: PathBuf) {
        if let Some((p, note)) = load_project(&path, &mut self.settings) {
            self.open_editor(ctx, p, None);
            if let (Stage::Editor(e), Some(note)) = (&mut self.stage, note) {
                e.toast(note);
            }
        }
    }
}

impl eframe::App for SpliceApp {
    fn ui(&mut self, ui: &mut egui::Ui, _frame: &mut eframe::Frame) {
        let ctx = ui.ctx().clone();
        let mut next: Option<Box<dyn FnOnce(&mut SpliceApp)>> = None;
        match &mut self.stage {
            Stage::Splash(s) => {
                let finished = s.tick();
                crate::splash_egui::ui(s, ui);
                if let Some(report) = finished {
                    self.boot = report;
                    let c = ctx.clone();
                    next = Some(Box::new(move |app| {
                        app.goto_welcome(&c);
                        // `splice <project.splice>` (file association / "Open with")
                        if let Some(path) = cli_project() {
                            app.open_path(&c, path);
                        }
                    }));
                }
            }
            Stage::Welcome(w) => {
                let before = self.settings.prefs.clone();
                let action = w.ui(ui, &mut self.settings);
                if self.settings.prefs != before {
                    self.prefs_dirty = true;
                }
                if self.prefs_dirty && !ctx.input(|i| i.pointer.any_down()) {
                    self.settings.save();
                    self.prefs_dirty = false;
                }
                if let Some(action) = action {
                    let c = ctx.clone();
                    next = Some(Box::new(move |app| app.handle_welcome(&c, action)));
                }
            }
            Stage::Editor(e) => {
                if ctx.zoom_factor() != e.prefs.ui_scale {
                    ctx.set_zoom_factor(e.prefs.ui_scale);
                }
                e.ui(ui);
                if e.prefs != self.settings.prefs {
                    e.apply_prefs(&self.settings.prefs);
                    self.settings.prefs = e.prefs.clone();
                    self.prefs_dirty = true;
                }
                if self.prefs_dirty && !ctx.input(|i| i.pointer.any_down()) {
                    self.settings.save();
                    self.prefs_dirty = false;
                }
                match e.take_request() {
                    Some(EditorRequest::CloseProject) => {
                        let c = ctx.clone();
                        next = Some(Box::new(move |app| app.goto_welcome(&c)));
                    }
                    Some(EditorRequest::Saved(name, path)) => self.settings.touch_recent(&name, path),
                    None => {}
                }
            }
        }
        if let Some(f) = next {
            f(self);
        }
        if let Some(mut ap) = self.autopilot.take() {
            let keep = ap.tick(self, &ctx);
            if keep {
                self.autopilot = Some(ap);
            }
        }
    }
}

/// Borderless window of `size`, centred. `resizable` also allows maximising
/// (the start window is fixed, the editor is not).
pub fn resize_window(ctx: &egui::Context, size: Vec2, resizable: bool) {
    ctx.send_viewport_cmd(ViewportCommand::Decorations(false));
    if !resizable {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(false));
    }
    ctx.send_viewport_cmd(ViewportCommand::Resizable(resizable));
    ctx.send_viewport_cmd(ViewportCommand::EnableButtons { close: true, minimized: true, maximize: resizable });
    let monitor = ctx.input(|i| i.viewport().monitor_size);
    let fits = monitor.is_none_or(|m| size.x <= m.x * 0.95 && size.y <= m.y * 0.92);
    let min = if resizable { Vec2::new(1000.0, 620.0).min(monitor.unwrap_or(Vec2::INFINITY) * 0.8) } else { size };
    ctx.send_viewport_cmd(ViewportCommand::MinInnerSize(min));
    let size = monitor.map(|m| size.min(m * 0.92)).unwrap_or(size);
    ctx.send_viewport_cmd(ViewportCommand::InnerSize(size));
    if let Some(monitor) = monitor {
        let pos = ((monitor - size) * 0.5).max(Vec2::ZERO);
        ctx.send_viewport_cmd(ViewportCommand::OuterPosition(pos.to_pos2()));
    }
    if resizable && !fits {
        ctx.send_viewport_cmd(ViewportCommand::Maximized(true));
    }
}

fn window_size_override() -> Option<Vec2> {
    let (w, h) = window_size_env()?;
    Some(Vec2::new(w, h))
}

/// `SPLICE_WINDOW_SIZE=WxH`: fixed editor window size (screenshots).
pub fn window_size_env() -> Option<(f32, f32)> {
    let v = std::env::var("SPLICE_WINDOW_SIZE").ok()?;
    let (w, h) = v.split_once('x')?;
    Some((w.parse().ok()?, h.parse().ok()?))
}

/// Rows of the "SYSTEM" box in the start window.
pub fn boot_info(boot: &BootReport) -> Vec<(String, String)> {
    vec![
        ("Media engine".to_string(), boot.ffmpeg.as_deref().map(ffmpeg_label).unwrap_or("FFmpeg not found".into())),
        ("Audio".to_string(), boot.audio_device.clone().map(|d| shorten(&d, 22)).unwrap_or("no device".into())),
        ("Version".to_string(), splice_ui::brand::version_label()),
    ]
}

/// A new, empty project as chosen in the New Project dialog.
pub fn project_from_spec(spec: crate::new_project::NewProjectSpec) -> Project {
    let mut tl = Timeline::new("Timeline 1", spec.rate, spec.width, spec.height, spec.master);
    // Replace the default tracks with the ones chosen in the dialog.
    tl.tracks.clear();
    (0..spec.video_tracks).for_each(|_| {
        tl.add_track(TrackKind::Video, ChannelLayout::Stereo);
    });
    if spec.speaker_tracks {
        tl.add_speaker_tracks(spec.master);
    } else {
        (0..spec.audio_tracks).for_each(|_| {
            tl.add_track(TrackKind::Audio, spec.audio_layout);
        });
    }
    let mut project = Project::new(spec.name, tl);
    // A new project is a folder in Documents/Splice Projects from the start.
    let folder = splice_core::format::free_folder(&crate::settings::documents_dir(), &folder_name(&project.name));
    if let Err(e) = project.save(&folder) {
        log::warn!("could not create the project folder {}: {e}", folder.display());
    }
    project
}

/// `name` without characters that folder names can't have.
fn folder_name(name: &str) -> String {
    let clean: String = name.chars().map(|c| if r#"<>:"/\|?*"#.contains(c) || c.is_control() { '_' } else { c }).collect();
    let clean = clean.trim().trim_end_matches('.').to_string();
    if clean.is_empty() { "Untitled".into() } else { clean }
}

/// The "Splice Demo" project (its media is built by `editor::demo`).
pub fn demo_project() -> Project {
    let tl = Timeline::new("Summer Coast Edit", splice_core::FrameRate::FPS_25, 1920, 1080, splice_core::ChannelLayout::Surround714);
    Project::new("Splice Demo", tl)
}

/// Asks for a project: the `project.ron` of a project folder, a Splice 1
/// `.splice` file or an exported `.spliceproj2`.
pub fn pick_project_file() -> Option<PathBuf> {
    use splice_core::format::{export, LEGACY_EXTENSION};
    rfd::FileDialog::new().set_title("Open Project").add_filter("Splice Project", &["ron", LEGACY_EXTENSION, export::EXTENSION]).pick_file()
}

/// Opens a project for editing (a Splice 1 file is upgraded into a project
/// folder next to it, an exported project unpacked next to it) and keeps
/// Recent Projects pointing at what was opened. Returns the project and a
/// message for the editor, or shows why it could not be opened.
pub fn load_project(path: &std::path::Path, settings: &mut AppSettings) -> Option<(Project, Option<String>)> {
    match splice_core::format::open(path) {
        Ok(o) => {
            let folder = o.project.path.clone().unwrap_or_default();
            let shown = |p: &std::path::Path| p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
            let note = if o.recovered.is_some() {
                Some("Splice closed without saving last time. Your unsaved changes were restored; save to keep them.".to_string())
            } else if let Some(host) = &o.open_elsewhere {
                Some(format!("This project is also open on “{host}”. Changes saved there and here overwrite each other."))
            } else if o.upgraded_from.is_some() {
                settings.forget_recent(path);
                Some(format!("Upgraded to Splice Project Format v2 in “{}”. The old file was kept.", shown(&folder)))
            } else {
                o.unpacked_from.as_ref().map(|_| format!("Unpacked into “{}”", shown(&folder)))
            };
            Some((o.project, note))
        }
        Err(e) => {
            log::error!("could not open {}: {e}", path.display());
            // On its own thread: a native message box run from inside a
            // GPUI update would re-enter GPUI and panic.
            let text = format!("Could not open project:\n{e}");
            std::thread::spawn(move || rfd::MessageDialog::new().set_title("Splice").set_description(text).show());
            None
        }
    }
}

/// The project given on the command line (file association / "Open with"):
/// a file or a project folder.
pub fn cli_project() -> Option<PathBuf> {
    std::env::args_os().nth(1).map(PathBuf::from).filter(|p| p.exists())
}

/// Sample media for the "Splice Demo" project (development and screenshots
/// only, see `scripts/make-demo-media.sh`).
pub fn demo_dir() -> Option<PathBuf> {
    std::env::var_os("SPLICE_DEMO_MEDIA").map(PathBuf::from).filter(|d| d.is_dir())
}

fn shorten(s: &str, n: usize) -> String {
    if s.chars().count() <= n {
        s.to_string()
    } else {
        format!("{}…", s.chars().take(n - 1).collect::<String>())
    }
}

/// "n9.1-34-g0cad0744d7-20261212" -> "FFmpeg 9.1"; git builds -> "FFmpeg (dev)".
fn ffmpeg_label(v: &str) -> String {
    let v = v.trim_start_matches('n');
    let release = v.split(['-', '+', '~']).next().unwrap_or("");
    if !release.is_empty() && release.chars().next().is_some_and(|c| c.is_ascii_digit()) {
        format!("FFmpeg {release}")
    } else {
        "FFmpeg (dev build)".into()
    }
}
