//! Export renderer: draws every frame in Rust with the same geometry as the
//! viewer (transforms, keyframes, fades, transitions) and pipes the pictures
//! into FFmpeg, which encodes them together with the surround mix.

mod audio_only;
pub mod raster;
mod source;

use super::export::{audio_graph, encoder_args, ExportSettings};
use raster::Image;
use source::ClipSource;
use splice_core::geom::{clip_picture, resolve, Affine, Piece, Src};
use splice_core::{Clip, ClipId, Layer, Project, TrackKind};
use std::collections::HashMap;
use std::io::{Read, Write};
use std::process::Stdio;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct ExportJob {
    state: Arc<Mutex<(f32, String)>>,
    done: Arc<AtomicBool>,
    cancel: Arc<AtomicBool>,
}

impl ExportJob {
    pub fn progress(&self) -> (f32, String) {
        self.state.lock().unwrap().clone()
    }

    pub fn finished(&self) -> bool {
        self.done.load(Ordering::Relaxed)
    }

    pub fn cancel(&self) {
        self.cancel.store(true, Ordering::Relaxed);
    }
}

pub fn start(project: &Project, s: &ExportSettings) -> Result<ExportJob, String> {
    if project.timeline.duration() <= 0 {
        return Err("The timeline is empty".into());
    }
    let ffmpeg = splice_media::ffmpeg::ffmpeg_path().ok_or("FFmpeg not found")?.clone();
    let _ = std::fs::create_dir_all(&s.folder);
    let (project, s) = (project.clone(), s.clone());
    let state = Arc::new(Mutex::new((0.0, "Starting…".to_string())));
    let (done, cancel) = (Arc::new(AtomicBool::new(false)), Arc::new(AtomicBool::new(false)));
    let job = ExportJob { state: state.clone(), done: done.clone(), cancel: cancel.clone() };
    std::thread::Builder::new()
        .name("splice-export".into())
        .spawn(move || {
            let result = if s.audio_only { audio_only::run(&ffmpeg, &project, &s, &state, &cancel) } else { run(&ffmpeg, &project, &s, &state, &cancel) };
            *state.lock().unwrap() = match result {
                Ok(()) => (1.0, format!("Done: {}", s.output_path().display())),
                Err(e) => (0.0, e),
            };
            done.store(true, Ordering::Relaxed);
        })
        .map_err(|e| e.to_string())?;
    Ok(job)
}

fn run(ffmpeg: &std::path::Path, project: &Project, s: &ExportSettings, state: &Mutex<(f32, String)>, cancel: &AtomicBool) -> Result<(), String> {
    let tl = &project.timeline;
    let fps = tl.rate.as_f64();
    let (w, h) = (s.width as usize & !1, s.height as usize & !1);
    let total = tl.duration();
    let (inputs, graph) = audio_graph(project, s, 1)?;
    let mut args: Vec<String> = ["-hide_banner", "-y", "-nostdin", "-loglevel", "error"].map(String::from).to_vec();
    args.extend(["-f", "rawvideo", "-pix_fmt", "rgb24"].map(String::from));
    args.extend(["-s".into(), format!("{w}x{h}"), "-r".into(), format!("{fps}"), "-i".into(), "-".into()]);
    args.extend(inputs);
    args.extend(["-filter_complex".into(), graph, "-map".into(), "0:v".into(), "-map".into(), "[aout]".into()]);
    args.extend(encoder_args(s, fps, total));
    let mut child = std::process::Command::new(ffmpeg).args(&args).stdin(Stdio::piped()).stdout(Stdio::null()).stderr(Stdio::piped()).spawn().map_err(|e| format!("Failed: {e}"))?;
    let mut stdin = child.stdin.take().ok_or("no encoder input")?;
    let mut stderr = child.stderr.take().ok_or("no encoder log")?;
    let log = std::thread::spawn(move || {
        let mut text = String::new();
        let _ = stderr.read_to_string(&mut text);
        text
    });
    let mut sources: HashMap<ClipId, ClipSource> = HashMap::new();
    let mut frame = vec![0u8; w * h * 3];
    let tsize = (tl.width as f32, tl.height as f32);
    let out_scale = Affine::scale(w as f32 / tsize.0, h as f32 / tsize.1);
    let mut write_err = None;
    for f in 0..total {
        if cancel.load(Ordering::Relaxed) {
            drop(stdin);
            let _ = child.kill();
            let _ = child.wait();
            let _ = std::fs::remove_file(s.output_path());
            return Err("Render cancelled".into());
        }
        frame.fill(0);
        let ff = f as f64;
        let mut polys = Vec::new();
        let mut images: Vec<Arc<Vec<u8>>> = Vec::new();
        let mut owners: Vec<Option<(usize, usize, usize)>> = Vec::new();
        for track in tl.tracks_of(TrackKind::Video).filter(|t| t.enabled) {
            let (pieces, a, b, (fx_a, fx_b)) = match tl.layer_at(track.id, ff) {
                Some(Layer::Clip(c)) => (vec![Piece { src: Src::A, clip: None, m: Affine::IDENTITY, alpha: 1.0 }], Some(c), None, (vec![], vec![])),
                Some(Layer::Mix { a, b, kind, t }) => (splice_core::shapes::pieces(kind, t, tsize.0, tsize.1), a, Some(b), splice_core::transition_fx::source_fx(kind, t)),
                None => continue,
            };
            let mut pic = |c: Option<&Clip>, extra: Vec<splice_core::Fx>| {
                let c = c?;
                let info = project.media(c.media).filter(|m| m.has_video())?;
                let src = match sources.entry(c.id) {
                    std::collections::hash_map::Entry::Occupied(o) => o.into_mut(),
                    std::collections::hash_map::Entry::Vacant(v) => {
                        let (r0, r1) = tl.play_range(c);
                        let size = decode_size(c, info, (w, h));
                        v.insert(ClipSource::open(info, c.source_frame(r0), r1 - r0, fps, size).ok()?)
                    }
                };
                let mut img = src.frame(c.source_frame(f))?;
                let recipe = splice_fx::Recipe::for_clip(c, ff, fps, extra);
                if !recipe.is_empty() {
                    img = Arc::new(splice_fx::apply(&img, src.w, src.h, &recipe));
                }
                images.push(img);
                Some((clip_picture(c, info, tsize, ff), (images.len() - 1, src.w, src.h)))
            };
            let pa = pic(a, fx_a);
            let pb = pic(b, fx_b);
            for mut poly in resolve(&pieces, pa.as_ref().map(|p| &p.0), pb.as_ref().map(|p| &p.0), tsize) {
                poly.pts.iter_mut().for_each(|p| *p = out_scale.apply(*p));
                owners.push(match poly.src {
                    Src::A => pa.as_ref().map(|p| p.1),
                    Src::B => pb.as_ref().map(|p| p.1),
                    Src::Color(_) => None,
                });
                polys.push(poly);
            }
        }
        let drawn: Vec<_> = polys.into_iter().zip(&owners).map(|(p, o)| (p, o.map(|(i, iw, ih)| Image { w: iw, h: ih, rgba: &images[i] }))).collect();
        raster::draw(&mut frame, w, h, &drawn);
        // Decoders of clips that are over are closed right away.
        sources.retain(|id, _| tl.clip(*id).is_some_and(|c| tl.play_range(c).1 > f + 1));
        if let Err(e) = stdin.write_all(&frame) {
            write_err = Some(e);
            break;
        }
        if f % 5 == 0 {
            let p = f as f32 / total as f32;
            *state.lock().unwrap() = (p, format!("Rendering… {:.0} %", p * 100.0));
        }
    }
    drop(stdin);
    let ok = child.wait().map(|st| st.success()).unwrap_or(false);
    let text = log.join().unwrap_or_default();
    if ok && write_err.is_none() {
        Ok(())
    } else {
        Err(format!("Render failed: {}", text.lines().last().unwrap_or("the encoder stopped")))
    }
}

/// Decode size: the clip's fitted size in the output, enlarged for zoom.
fn decode_size(c: &Clip, info: &splice_core::MediaInfo, out: (usize, usize)) -> (usize, usize) {
    let (iw, ih) = (info.width.max(2) as f32, info.height.max(2) as f32);
    let zoom = c.max_zoom().clamp(0.05, 3.0).max(1.0);
    let fit = (out.0 as f32 / iw).min(out.1 as f32 / ih) * zoom;
    let even = |v: f32| ((v.round() as usize).max(2) + 1) & !1;
    (even(iw * fit).min(8192), even(ih * fit).min(8192))
}

#[cfg(test)]
mod tests;
