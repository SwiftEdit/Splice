//! Edit commands: every timeline change goes through `edit`, which records
//! undo history and publishes the new snapshot to the playback engine.

use super::{Editor, EditorRequest};
use splice_core::ids::next_id;
use splice_core::{ChannelLayout, Clip, ClipId, MediaId, Timeline, TrackId, TrackKind};
use std::sync::Arc;
use std::time::{Duration, Instant};

impl Editor {
    /// Applies an edit as one undo step.
    pub fn edit(&mut self, label: &str, f: impl FnOnce(&mut Timeline)) {
        let before = self.project.timeline.clone();
        f(&mut self.project.timeline);
        if self.project.timeline != before {
            self.history.record(label, before);
            self.coalesce = None;
            self.publish();
        }
    }

    /// Like `edit`, but rapid repeats with the same label (slider drags)
    /// merge into a single undo step.
    pub fn edit_live(&mut self, label: &str, f: impl FnOnce(&mut Timeline)) {
        let before = self.project.timeline.clone();
        f(&mut self.project.timeline);
        if self.project.timeline == before {
            return;
        }
        let merge = self.coalesce.as_ref().is_some_and(|(l, t)| l == label && t.elapsed() < Duration::from_millis(900));
        if !merge {
            self.history.record(label, before);
        }
        self.coalesce = Some((label.to_string(), Instant::now()));
        self.publish();
    }

    pub fn publish(&mut self) {
        self.engine.set_timeline(Arc::new(self.project.timeline.clone()));
        self.dirty = true;
    }

    pub fn undo(&mut self) {
        if let Some((label, tl)) = self.history.undo(self.project.timeline.clone()) {
            self.project.timeline = tl;
            self.publish();
            self.toast(format!("Undo: {label}"));
        }
    }

    pub fn redo(&mut self) {
        if let Some((label, tl)) = self.history.redo(self.project.timeline.clone()) {
            self.project.timeline = tl;
            self.publish();
            self.toast(format!("Redo: {label}"));
        }
    }

    pub fn playhead(&self) -> i64 {
        self.engine.playhead()
    }

    pub fn split_at_playhead(&mut self) {
        let f = self.playhead();
        let sel = self.selection.clone();
        let use_sel: Vec<ClipId> = sel.into_iter().filter(|id| self.project.timeline.clip(*id).is_some_and(|c| c.contains(f))).collect();
        self.edit("Split", |tl| {
            tl.split_at(f, &use_sel);
        });
    }

    pub fn delete_selection(&mut self, ripple: bool) {
        if self.selection.is_empty() {
            return;
        }
        let ids = if self.linked_selection { self.project.timeline.with_links(&self.selection) } else { self.selection.clone() };
        self.edit(if ripple { "Ripple Delete" } else { "Delete" }, |tl| tl.delete_clips(&ids, ripple));
        self.selection.clear();
    }

    pub fn add_track(&mut self, kind: TrackKind, layout: ChannelLayout) -> TrackId {
        let mut id = None;
        self.edit("Add Track", |tl| id = Some(tl.add_track(kind, layout)));
        let id = id.expect("track added");
        let label = self.project.timeline.track_label(id);
        self.toast(match kind {
            TrackKind::Video => format!("Added video track {label}"),
            TrackKind::Audio => format!("Added {} audio track {label}", layout.name()),
        });
        id
    }

    /// Places media on the timeline. Video goes to `target` (or V1), audio to
    /// a free track with a matching channel layout, created automatically
    /// when none exists (so a 5.1 file gets a 5.1 track).
    pub fn insert_media(&mut self, media: MediaId, target: Option<TrackId>, frame: i64, range: Option<(i64, i64)>) {
        let Some(info) = self.project.media(media).cloned() else { return };
        let rate = self.project.timeline.rate;
        let (src_in, len) = range.unwrap_or((0, info.default_frames(rate)));
        let len = len.max(1);
        let frame = frame.max(0);
        let link = (info.has_video() && info.has_audio()).then(next_id);
        let target_kind = target.and_then(|t| self.project.timeline.track(t)).map(|t| t.kind);
        let mut placed = Vec::new();
        let layout = info.audio_layout();
        self.edit("Insert Clip", |tl| {
            if info.has_video() && target_kind != Some(TrackKind::Audio) {
                let track = match target_kind {
                    Some(TrackKind::Video) => target.unwrap(),
                    _ => {
                        let first = tl.tracks_of(TrackKind::Video).next().map(|t| t.id);
                        match first {
                            Some(id) => id,
                            None => tl.add_track(TrackKind::Video, layout),
                        }
                    }
                };
                let mut c = Clip::new(media, track, &info.name, frame, len);
                c.source_in = src_in;
                c.link = link;
                placed.push(tl.place_clip(c));
            }
            let wants_audio = info.has_audio() && (target_kind != Some(TrackKind::Video) || link.is_some());
            // Speaker tracks: the file is split, each channel onto its speaker.
            let audio_target = target.and_then(|t| tl.track(t)).filter(|t| t.kind == TrackKind::Audio);
            let on_speaker = audio_target.is_none_or(|t| t.routed(tl.master_layout).is_some());
            let split = wants_audio && tl.uses_speaker_tracks() && on_speaker && !(layout.channels() == 1 && audio_target.is_some());
            if split {
                let mut c = Clip::new(media, TrackId::new(), &info.name, frame, len);
                c.source_in = src_in;
                c.link = link;
                placed.extend(tl.place_on_speakers(c, layout));
            } else if wants_audio {
                let track = match target_kind {
                    Some(TrackKind::Audio) => target.unwrap(),
                    _ => pick_audio_track(tl, layout, frame, frame + len),
                };
                let mut c = Clip::new(media, track, &info.name, frame, len);
                c.source_in = src_in;
                c.link = link;
                placed.push(tl.place_clip(c));
            }
        });
        self.selection = placed;
    }

    /// Appends media at the end of the timeline.
    pub fn append_media(&mut self, media: MediaId, range: Option<(i64, i64)>) {
        let end = self.project.timeline.duration();
        self.insert_media(media, None, end, range);
    }

    pub fn set_fades(&mut self, ids: &[ClipId], fade_in: Option<i64>, fade_out: Option<i64>) {
        let ids = self.project.timeline.with_links(ids);
        self.edit("Transition", |tl| {
            for id in &ids {
                if let Some(c) = tl.clip_mut(*id) {
                    if let Some(f) = fade_in {
                        c.fade_in = f.min(c.duration);
                    }
                    if let Some(f) = fade_out {
                        c.fade_out = f.min(c.duration);
                    }
                }
            }
        });
    }

    /// Renames the timeline (undoable). Empty names are ignored.
    pub fn rename_timeline(&mut self, name: &str) {
        let name = name.trim().to_string();
        if !name.is_empty() {
            self.edit("Rename Timeline", |tl| tl.name = name);
        }
    }

    /// Renames the project (the name inside the project; its folder keeps
    /// its name). Empty names are ignored.
    pub fn rename_project(&mut self, name: &str) {
        let name = name.trim();
        if !name.is_empty() && name != self.project.name {
            self.project.name = name.to_string();
            self.dirty = true;
        }
    }

    pub fn save(&mut self, save_as: bool) {
        // A project is a folder (Splice Project Format v2); the dialog asks
        // for its name and place.
        let folder = match (&self.project.path, save_as) {
            (Some(p), false) => Some(p.clone()),
            _ => {
                let dir = crate::settings::documents_dir();
                let _ = std::fs::create_dir_all(&dir);
                rfd::FileDialog::new().set_title("Save Project Folder").set_directory(dir).set_file_name(&self.project.name).save_file().map(|p| p.with_extension(""))
            }
        };
        if let Some(folder) = folder {
            self.write_project(folder);
        }
    }

    /// Writes the project folder `folder` and makes it the project's place.
    pub fn write_project(&mut self, folder: std::path::PathBuf) {
        match self.project.save(&folder) {
            Ok(()) => {
                self.dirty = false;
                self.toast(format!("Saved {}", folder.display()));
                self.request = Some(EditorRequest::Saved(self.project.name.clone(), folder));
            }
            Err(e) => self.toast(format!("Save failed: {e}")),
        }
    }

    pub fn close_project(&mut self) {
        self.engine.pause();
        self.request = Some(EditorRequest::CloseProject);
    }

    pub fn import_dialog(&mut self) {
        let files = rfd::FileDialog::new()
            .add_filter("Media", &["mp4", "mov", "mkv", "avi", "webm", "mxf", "m4v", "wav", "mp3", "aac", "flac", "ogg", "m4a", "png", "jpg", "jpeg", "tif", "tiff", "webp"])
            .pick_files();
        for f in files.unwrap_or_default() {
            self.assets.import_file(f, &self.pool.bin.clone());
        }
    }

    /// Opens media in the source viewer.
    pub fn load_source(&mut self, media: MediaId) {
        if self.source.media != Some(media) {
            self.source = super::SourceMonitor { media: Some(media), ..Default::default() };
        }
    }
}

fn pick_audio_track(tl: &mut Timeline, layout: ChannelLayout, start: i64, end: i64) -> TrackId {
    let free = |tl: &Timeline, id: TrackId| tl.clips_on(id).all(|c| !c.overlaps(start, end));
    let matching: Vec<TrackId> = tl.tracks_of(TrackKind::Audio).filter(|t| t.layout == layout && !t.locked).map(|t| t.id).collect();
    if let Some(id) = matching.iter().copied().find(|id| free(tl, *id)) {
        return id;
    }
    tl.add_track(TrackKind::Audio, layout)
}

impl Editor {
    /// Applies a layout chosen in a menu or designed in the speaker dialog.
    pub fn apply_layout(&mut self, target: crate::layouts::Target, layout: ChannelLayout) {
        use crate::layouts::Target;
        match target {
            Target::Track(id) => self.edit("Track Format", |tl| {
                if let Some(t) = tl.track_mut(id) {
                    t.layout = layout;
                    t.speaker = None;
                }
            }),
            Target::NewTrack => {
                self.add_track(TrackKind::Audio, layout);
            }
            Target::Master => self.edit("Master Format", |tl| {
                let speakers = tl.uses_speaker_tracks();
                tl.master_layout = layout;
                if speakers {
                    tl.sync_speaker_tracks();
                }
            }),
            Target::Export => self.deliver.settings.audio_layout = layout,
        }
        self.toast(format!("{} · {}", crate::layouts::display_name(layout), layout.badge()));
    }

    /// Runs the layout menu and routes the pick (or opens the designer).
    pub fn layout_menu(&mut self, ui: &mut egui::Ui, target: crate::layouts::Target, current: Option<ChannelLayout>) {
        match crate::layouts::menu(ui, current) {
            Some(crate::layouts::Pick::Layout(l)) => self.apply_layout(target, l),
            Some(crate::layouts::Pick::Custom) => self.designer.open(target, current.unwrap_or(ChannelLayout::Surround51)),
            None => {}
        }
    }
}
