//! Background import: probe → decode audio + waveform → filmstrip thumbnails.

use egui::{ColorImage, TextureHandle, TextureOptions};
use splice_core::{MediaId, MediaInfo, Project};
use splice_engine::Engine;
use splice_media::cache::Cache;
use splice_media::{AudioBuffer, Filmstrip, VideoFrame, Waveform};
use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::mpsc::{channel, Receiver, Sender};
use std::sync::{Arc, Mutex};

pub const STRIP_SIZE: (u32, u32) = (128, 72);

#[derive(Default)]
pub struct MediaAssets {
    /// Filmstrip tiles as decoded pixels (any frontend).
    pub frames: Vec<VideoFrame>,
    /// The same tiles as egui textures (egui frontend only, else empty).
    pub strip: Vec<TextureHandle>,
    pub strip_interval: f64,
    pub waveform: Option<Arc<Waveform>>,
    pub audio_ready: bool,
    pub video_ready: bool,
}

impl MediaAssets {
    pub fn thumb(&self) -> Option<&TextureHandle> {
        self.strip.get(self.strip.len() / 3)
    }

    /// Filmstrip tile closest to a source time.
    pub fn strip_at(&self, secs: f64) -> Option<&TextureHandle> {
        self.strip.get(self.strip_index(secs)?)
    }

    /// Index of the filmstrip tile closest to a source time.
    pub fn strip_index(&self, secs: f64) -> Option<usize> {
        if self.frames.is_empty() {
            return None;
        }
        let i = if self.strip_interval > 0.0 { (secs / self.strip_interval).max(0.0) as usize } else { 0 };
        Some(i.min(self.frames.len() - 1))
    }
}

enum Event {
    Probed(MediaInfo, String),
    Failed(PathBuf, String),
    /// A cached waveform, before the audio is decoded.
    Wave(MediaId, Arc<Waveform>),
    Audio(MediaId, Arc<AudioBuffer>, Arc<Waveform>),
    Strip(MediaId, Filmstrip),
    Done,
}

enum Job {
    Import(PathBuf, String),
    Prepare(MediaInfo, Option<Cache>),
}

pub struct Assets {
    pub map: HashMap<MediaId, MediaAssets>,
    jobs: Sender<Job>,
    events: Receiver<Event>,
    pending: usize,
    pub errors: Vec<String>,
    /// The project's `Cache/` (none before the first save).
    pub cache: Option<Cache>,
}

impl Assets {
    pub fn new() -> Self {
        let (job_tx, job_rx) = channel::<Job>();
        let (ev_tx, ev_rx) = channel::<Event>();
        let job_rx = Arc::new(Mutex::new(job_rx));
        for i in 0..3 {
            let rx = job_rx.clone();
            let tx = ev_tx.clone();
            std::thread::Builder::new()
                .name(format!("splice-import-{i}"))
                .spawn(move || loop {
                    let job = { rx.lock().unwrap().recv() };
                    match job {
                        Ok(job) => run(job, &tx),
                        Err(_) => break,
                    }
                })
                .expect("import thread");
        }
        Self { map: HashMap::new(), jobs: job_tx, events: ev_rx, pending: 0, errors: Vec::new(), cache: None }
    }

    pub fn import_file(&mut self, path: PathBuf, bin: &str) {
        self.pending += 1;
        let _ = self.jobs.send(Job::Import(path, bin.to_string()));
    }

    pub fn prepare(&mut self, info: MediaInfo) {
        self.pending += 1;
        self.map.entry(info.id).or_default();
        let _ = self.jobs.send(Job::Prepare(info, self.cache.clone()));
    }

    pub fn busy(&self) -> bool {
        self.pending > 0
    }

    pub fn get(&self, id: MediaId) -> Option<&MediaAssets> {
        self.map.get(&id)
    }

    /// Applies finished background work. Returns ids of newly imported media.
    /// `ctx` is the egui context when egui draws the window (filmstrips then
    /// also become egui textures).
    pub fn poll(&mut self, ctx: Option<&egui::Context>, project: &mut Project, engine: &Engine) -> Vec<MediaId> {
        let mut new = Vec::new();
        while let Ok(ev) = self.events.try_recv() {
            match ev {
                Event::Probed(mut info, bin) => {
                    self.pending -= 1;
                    if project.media.iter().any(|m| m.path == info.path) {
                        continue;
                    }
                    info.bin = bin;
                    engine.add_media(info.clone(), None);
                    project.media.push(info.clone());
                    new.push(info.id);
                    self.prepare(info);
                }
                Event::Failed(path, err) => {
                    self.pending -= 1;
                    self.errors.push(format!("{}: {err}", path.display()));
                }
                Event::Wave(id, wave) => {
                    self.map.entry(id).or_default().waveform = Some(wave);
                }
                Event::Audio(id, buf, wave) => {
                    if let Some(info) = project.media(id) {
                        engine.add_media(info.clone(), Some(buf));
                    }
                    let a = self.map.entry(id).or_default();
                    a.waveform = Some(wave);
                    a.audio_ready = true;
                }
                Event::Strip(id, strip) => {
                    let a = self.map.entry(id).or_default();
                    a.strip_interval = strip.interval;
                    if let Some(ctx) = ctx {
                        a.strip = strip
                            .frames
                            .iter()
                            .enumerate()
                            .map(|(i, f)| {
                                let img = ColorImage::from_rgba_unmultiplied([f.width as usize, f.height as usize], &f.rgba);
                                ctx.load_texture(format!("strip-{}-{i}", id.0), img, TextureOptions::LINEAR)
                            })
                            .collect();
                    }
                    a.frames = strip.frames;
                    a.video_ready = true;
                }
                Event::Done => self.pending -= 1,
            }
        }
        new
    }
}

fn run(job: Job, tx: &Sender<Event>) {
    match job {
        Job::Import(path, bin) => match splice_media::probe(&path) {
            Ok(info) => {
                let _ = tx.send(Event::Probed(info, bin));
            }
            Err(e) => {
                let _ = tx.send(Event::Failed(path, e.to_string()));
            }
        },
        Job::Prepare(info, cache) => {
            let id = info.id.0;
            // Cached work first, so thumbnails and waveforms show at once.
            let cached_strip = info.has_video().then(|| cache.as_ref()?.filmstrip(id, &info.path)).flatten();
            let have_strip = cached_strip.is_some();
            if let Some(strip) = cached_strip {
                let _ = tx.send(Event::Strip(info.id, strip));
            }
            let cached_wave = info.has_audio().then(|| cache.as_ref()?.waveform(id, &info.path)).flatten().map(Arc::new);
            if let Some(w) = &cached_wave {
                let _ = tx.send(Event::Wave(info.id, w.clone()));
            }
            if info.has_audio() {
                let channels = info.audio_layout().channels();
                if let Ok(buf) = splice_media::decode_audio(&info.path, channels) {
                    let wave = cached_wave.unwrap_or_else(|| {
                        let w = Waveform::from_audio(&buf);
                        if let Some(c) = &cache {
                            c.store_waveform(id, &info.path, &w);
                        }
                        Arc::new(w)
                    });
                    let _ = tx.send(Event::Audio(info.id, Arc::new(buf), wave));
                }
            }
            if info.has_video() && !have_strip {
                let still = info.kind == splice_core::MediaKind::Image;
                let count = if still { 1 } else { ((info.duration / 1.0).ceil() as usize).clamp(1, 60) };
                let (w, h) = splice_media::proxy_size(info.width, info.height, STRIP_SIZE);
                if let Ok(strip) = splice_media::extract_filmstrip(&info.path, info.duration, still, count, (w, h)) {
                    if let Some(c) = &cache {
                        c.store_filmstrip(id, &info.path, &strip);
                    }
                    let _ = tx.send(Event::Strip(info.id, strip));
                }
            }
            let _ = tx.send(Event::Done);
        }
    }
}
