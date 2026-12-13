//! Timeline render: translates the timeline into one FFmpeg filter graph
//! (video layers with transforms/fades + the full surround mix).

use splice_core::track::db_to_gain;
use splice_core::{ChannelLayout, MediaId, MediaKind, PanMatrix, Project, SurroundPan, Timeline, TrackKind};
use std::collections::HashMap;
use std::fmt::Write as _;
use std::io::{BufRead, BufReader};
use std::path::PathBuf;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};

pub struct Preset {
    pub name: &'static str,
    container: &'static str,
    video_codec: &'static str,
    audio_codec: &'static str,
    audio_kbps: u32,
    crf: u32,
    layout: Option<ChannelLayout>,
}

pub const PRESETS: [Preset; 4] = [
    Preset { name: "H.264 Master", container: "mp4", video_codec: "libx264", audio_codec: "aac", audio_kbps: 384, crf: 18, layout: None },
    Preset { name: "H.265 / HEVC", container: "mp4", video_codec: "libx265", audio_codec: "aac", audio_kbps: 384, crf: 22, layout: None },
    Preset { name: "ProRes 422", container: "mov", video_codec: "prores_ks", audio_codec: "pcm_s24le", audio_kbps: 0, crf: 18, layout: None },
    Preset { name: "YouTube", container: "mp4", video_codec: "libx264", audio_codec: "aac", audio_kbps: 320, crf: 20, layout: Some(ChannelLayout::Stereo) },
];

#[derive(Clone, Debug)]
pub struct ExportSettings {
    pub preset: usize,
    pub file_name: String,
    pub folder: PathBuf,
    pub container: String,
    pub video_codec: String,
    pub audio_codec: String,
    pub audio_kbps: u32,
    pub crf: u32,
    pub width: u32,
    pub height: u32,
    pub audio_layout: ChannelLayout,
}

impl ExportSettings {
    pub fn for_project(p: &Project) -> Self {
        let mut s = Self {
            preset: 0,
            file_name: p.name.clone(),
            folder: dirs::video_dir().unwrap_or_else(crate::settings::documents_dir),
            container: String::new(),
            video_codec: String::new(),
            audio_codec: String::new(),
            audio_kbps: 0,
            crf: 18,
            width: p.timeline.width,
            height: p.timeline.height,
            audio_layout: p.timeline.master_layout,
        };
        s.apply_preset(0);
        s.audio_layout = p.timeline.master_layout.max_stereo();
        s
    }

    pub fn apply_preset(&mut self, i: usize) {
        let p = &PRESETS[i];
        self.preset = i;
        self.container = p.container.into();
        self.video_codec = p.video_codec.into();
        self.audio_codec = p.audio_codec.into();
        self.audio_kbps = p.audio_kbps;
        self.crf = p.crf;
        if let Some(l) = p.layout {
            self.audio_layout = l;
        }
    }

    pub fn output_path(&self) -> PathBuf {
        self.folder.join(format!("{}.{}", self.file_name, self.audio_codec_for_layout().1))
    }

    /// AAC only carries the classic layouts; immersive / custom layouts are
    /// rendered as 24-bit PCM in a QuickTime container (any channel count).
    pub fn audio_codec_for_layout(&self) -> (String, String) {
        let l = self.audio_layout;
        let aac_ok = splice_core::PRESETS.iter().any(|p| p.1 == l) && !l.has_height();
        if self.audio_codec == "aac" && !aac_ok {
            ("pcm_s24le".into(), "mov".into())
        } else {
            (self.audio_codec.clone(), self.container.clone())
        }
    }
}

trait MaxStereo {
    fn max_stereo(self) -> ChannelLayout;
}

impl MaxStereo for ChannelLayout {
    fn max_stereo(self) -> ChannelLayout {
        if self == ChannelLayout::Mono {
            ChannelLayout::Stereo
        } else {
            self
        }
    }
}

fn ff_layout(l: ChannelLayout) -> String {
    l.ff_name()
}

fn pan_expr(out: ChannelLayout, m: &[Vec<f32>]) -> String {
    let mut s = format!("pan={}", ff_layout(out));
    for (d, row) in m.iter().enumerate() {
        let terms: Vec<String> = row.iter().enumerate().filter(|(_, g)| g.abs() > 1e-5).map(|(i, g)| format!("{g:.5}*c{i}")).collect();
        let _ = write!(s, "|c{d}={}", if terms.is_empty() { "0*c0".to_string() } else { terms.join("+") });
    }
    s
}

/// Builds the FFmpeg arguments for rendering `tl`.
pub fn build_args(project: &Project, s: &ExportSettings) -> Result<Vec<String>, String> {
    let tl: &Timeline = &project.timeline;
    let dur = tl.rate.frame_to_secs(tl.duration());
    if dur <= 0.0 {
        return Err("The timeline is empty".into());
    }
    let fps = tl.rate.as_f64();
    let secs = |f: i64| tl.rate.frame_to_secs(f);
    let mut inputs: Vec<String> = Vec::new();
    let mut index: HashMap<MediaId, usize> = HashMap::new();
    let mut input_of = |m: MediaId, inputs: &mut Vec<String>| -> Option<usize> {
        if let Some(i) = index.get(&m) {
            return Some(*i);
        }
        let info = project.media(m)?;
        if info.kind == MediaKind::Image {
            inputs.extend(["-loop".into(), "1".into(), "-framerate".into(), format!("{fps}")]);
        }
        inputs.extend(["-i".into(), info.path.to_string_lossy().to_string()]);
        let i = index.len();
        index.insert(m, i);
        Some(i)
    };
    let (w, h) = (s.width as f32, s.height as f32);
    let sx = w / tl.width as f32;
    let mut g = format!("color=c=black:s={}x{}:r={fps}:d={dur:.4},format=rgba[base0];", s.width, s.height);
    let mut base = 0;
    for track in tl.tracks_of(TrackKind::Video).filter(|t| t.enabled) {
        for c in tl.clips_on(track.id).filter(|c| c.enabled) {
            let Some(info) = project.media(c.media).filter(|m| m.has_video()) else { continue };
            let Some(i) = input_of(c.media, &mut inputs) else { continue };
            let t = &c.transform;
            let fit = (w / info.width as f32).min(h / info.height as f32) * t.zoom;
            let (cw, ch) = (((info.width as f32 * fit) as u32 / 2 * 2).max(2), ((info.height as f32 * fit) as u32 / 2 * 2).max(2));
            let (start, len) = (secs(c.start), secs(c.duration));
            let src = if info.kind == MediaKind::Image { 0.0 } else { secs(c.source_in) };
            let _ = write!(g, "[{i}:v]trim=start={src:.4}:duration={len:.4},setpts=PTS-STARTPTS,fps={fps},scale={cw}:{ch},format=rgba");
            if t.flip_h {
                g.push_str(",hflip");
            }
            if t.flip_v {
                g.push_str(",vflip");
            }
            if t.rotation != 0.0 {
                let a = t.rotation.to_radians();
                let _ = write!(g, ",rotate={a:.5}:c=none:ow=rotw({a:.5}):oh=roth({a:.5})");
            }
            if t.opacity < 1.0 {
                let _ = write!(g, ",colorchannelmixer=aa={:.4}", t.opacity);
            }
            if c.fade_in > 0 {
                let _ = write!(g, ",fade=t=in:st=0:d={:.4}:alpha=1", secs(c.fade_in));
            }
            if c.fade_out > 0 {
                let _ = write!(g, ",fade=t=out:st={:.4}:d={:.4}:alpha=1", len - secs(c.fade_out), secs(c.fade_out));
            }
            let _ = write!(g, ",setpts=PTS+{start:.4}/TB[v{base}];");
            let (x, y) = (t.x * sx, t.y * sx);
            let _ = write!(
                g,
                "[base{base}][v{base}]overlay=x=(W-w)/2+{x:.2}:y=(H-h)/2-{y:.2}:eof_action=pass:enable='between(t,{start:.4},{:.4})'[base{}];",
                start + len,
                base + 1
            );
            base += 1;
        }
    }
    let _ = write!(g, "[base{base}]format=yuv420p[vout];");
    // ---- audio ----
    let master = tl.master_layout;
    let solo = tl.any_solo();
    let mut streams = Vec::new();
    for track in tl.tracks_of(TrackKind::Audio).filter(|t| !t.muted && (!solo || t.solo)) {
        let bus = if track.layout.is_surround() { track.layout } else { master };
        let tm = PanMatrix::build(bus, master, &SurroundPan::default());
        for c in tl.clips_on(track.id).filter(|c| c.enabled && !c.audio.muted) {
            let Some(info) = project.media(c.media).filter(|m| m.has_audio()) else { continue };
            let Some(i) = input_of(c.media, &mut inputs) else { continue };
            let src_layout = info.audio_layout();
            let cm = PanMatrix::build(src_layout, bus, &c.audio.pan);
            let gain = db_to_gain(c.audio.gain_db) * db_to_gain(track.gain_db);
            let m: Vec<Vec<f32>> = (0..master.channels())
                .map(|d| (0..src_layout.channels()).map(|sc| (0..bus.channels()).map(|b| tm.get(d, b) * cm.get(b, sc)).sum::<f32>() * gain).collect())
                .collect();
            let (start, len) = (secs(c.start), secs(c.duration));
            let n = streams.len();
            let _ = write!(
                g,
                "[{i}:a]atrim=start={:.4}:duration={len:.4},asetpts=PTS-STARTPTS,aresample=48000,aformat=channel_layouts={},{}",
                secs(c.source_in),
                ff_layout(src_layout),
                pan_expr(master, &m)
            );
            if c.fade_in > 0 {
                let _ = write!(g, ",afade=t=in:st=0:d={:.4}", secs(c.fade_in));
            }
            if c.fade_out > 0 {
                let _ = write!(g, ",afade=t=out:st={:.4}:d={:.4}", len - secs(c.fade_out), secs(c.fade_out));
            }
            let _ = write!(g, ",adelay={}:all=1[a{n}];", (start * 1000.0).round() as i64);
            streams.push(format!("[a{n}]"));
        }
    }
    let out_layout = s.audio_layout;
    let fold = PanMatrix::build(master, out_layout, &SurroundPan::default());
    let fold_m: Vec<Vec<f32>> = (0..out_layout.channels()).map(|d| (0..master.channels()).map(|sc| fold.get(d, sc)).collect()).collect();
    let mg = db_to_gain(tl.master_gain_db);
    if streams.is_empty() {
        let _ = write!(g, "anullsrc=r=48000:cl={}:d={dur:.4}[aout]", ff_layout(out_layout));
    } else {
        let _ = write!(
            g,
            "{}amix=inputs={}:normalize=0:duration=longest,volume={mg:.5},{},apad,atrim=0:{dur:.4}[aout]",
            streams.join(""),
            streams.len(),
            pan_expr(out_layout, &fold_m)
        );
    }
    let mut args: Vec<String> = ["-hide_banner", "-y", "-nostdin", "-progress", "pipe:1", "-loglevel", "error"].map(String::from).to_vec();
    args.extend(inputs);
    args.extend(["-filter_complex".into(), g, "-map".into(), "[vout]".into(), "-map".into(), "[aout]".into()]);
    let encoder = super::encoders::effective(&s.video_codec);
    args.extend(["-r".into(), format!("{fps}"), "-c:v".into(), encoder.clone()]);
    match encoder.as_str() {
        "prores_ks" => args.extend(["-profile:v", "2", "-pix_fmt", "yuv422p10le"].map(String::from)),
        e => args.extend(super::encoders::quality_args(e, s.crf, s.width, s.height, fps)),
    }
    let (audio_codec, container) = s.audio_codec_for_layout();
    args.extend(["-c:a".into(), audio_codec.clone()]);
    if s.audio_kbps > 0 && audio_codec == "aac" {
        args.extend(["-b:a".into(), format!("{}k", s.audio_kbps)]);
    }
    if container == "mp4" {
        args.extend(["-movflags".into(), "+faststart".into()]);
    }
    args.extend(["-t".into(), format!("{dur:.4}"), s.output_path().to_string_lossy().to_string()]);
    Ok(args)
}

pub struct ExportJob {
    state: Arc<Mutex<(f32, String)>>,
    done: Arc<AtomicBool>,
}

impl ExportJob {
    pub fn progress(&self) -> (f32, String) {
        self.state.lock().unwrap().clone()
    }

    pub fn finished(&self) -> bool {
        self.done.load(Ordering::Relaxed)
    }
}

pub fn start(project: &Project, s: &ExportSettings) -> Result<ExportJob, String> {
    let args = build_args(project, s)?;
    let ffmpeg = splice_media::ffmpeg::ffmpeg_path().ok_or("FFmpeg not found")?.clone();
    let _ = std::fs::create_dir_all(&s.folder);
    let total = project.timeline.rate.frame_to_secs(project.timeline.duration());
    let out = s.output_path();
    let state = Arc::new(Mutex::new((0.0, "Starting…".to_string())));
    let done = Arc::new(AtomicBool::new(false));
    let (st, dn) = (state.clone(), done.clone());
    std::thread::spawn(move || {
        let child = std::process::Command::new(ffmpeg).args(&args).stdout(std::process::Stdio::piped()).stderr(std::process::Stdio::piped()).spawn();
        let mut child = match child {
            Ok(c) => c,
            Err(e) => {
                *st.lock().unwrap() = (0.0, format!("Failed: {e}"));
                dn.store(true, Ordering::Relaxed);
                return;
            }
        };
        for line in BufReader::new(child.stdout.take().unwrap()).lines().map_while(Result::ok) {
            if let Some(us) = line.strip_prefix("out_time_us=").and_then(|v| v.parse::<f64>().ok()) {
                let p = (us / 1e6 / total).clamp(0.0, 1.0) as f32;
                *st.lock().unwrap() = (p, format!("Rendering… {:.0} %", p * 100.0));
            }
        }
        let mut err = String::new();
        if let Some(mut e) = child.stderr.take() {
            let _ = std::io::Read::read_to_string(&mut e, &mut err);
        }
        let ok = child.wait().map(|s| s.success()).unwrap_or(false);
        *st.lock().unwrap() = if ok {
            (1.0, format!("Done: {}", out.display()))
        } else {
            (0.0, format!("Render failed: {}", err.lines().last().unwrap_or("unknown error")))
        };
        dn.store(true, Ordering::Relaxed);
    });
    Ok(ExportJob { state, done })
}
